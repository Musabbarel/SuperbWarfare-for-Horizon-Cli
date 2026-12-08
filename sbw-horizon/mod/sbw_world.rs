// Superb Warfare (sbw) -- dunya koprusu, mixin modulu.
//
// horizon-mixin.toml [[module]] id="world": file = crates/horizon-client/src/game.rs,
// name = "sbw_world", visibility = "pub"  =>  `pub mod sbw_world { .. }` game.rs'in sonuna
// (stage'de veinminer/official_minimap ayni bicimde, `pub(crate) mod veinminer {` olarak goruldu).
// Yol: crate::game::sbw_world (oyun icinden) == horizon_client::game::sbw_world ([api] crate'inden;
// lib.rs:8 `pub mod game;`, launcher/src/native_mods/api.rs:193 api crate'i stage'deki
// mixin uygulanmis crates/horizon-client'e path ile baglar).
//
// Akis (yalniz sunucu iş parcacigi / dedicated):
//   api crate  -> world_bridge::set_query / queue_damage          (BRIDGE'e yazar)
//   mixin HEAD -> Game::native_level_tick_post(dimension)         (levels.rs:505, her seviye tick'inden sonra)
//                 1) o boyuttaki hasar isteklerini uygular (Mob::damage_with[_player_uuid] / hurt_player_from)
//                 2) sorgu kutularina degen canli mob + oyunculari toplar, SNAPSHOT'a yazar
//   api crate  -> level_tick_post hook'u (ayni cagri, mixin'den SONRA) / herhangi bir hook: world_bridge::entities_in
//
// Kilit kurali: BRIDGE kilidi oyun kodu (hasar, hook dispatch) calisirken ASLA tutulmaz; hasar
// `native_living_incoming_damage` hook'unu tetikler ve api crate'i orada world_bridge'i cagirabilir.
//
// Kural: bu dosyadaki her oyun API'si 66f3981f522b24c250b21523a70080965b940424 icin okundu.
// `// DOGRULANDI dosya:satir` = imza o satirda okundu (yol: crates/horizon-client/src/ altinda).

use super::Game;
use horizon_client::mobs::{Damage, DamageKind, MobEvent, Who};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::sync::{Mutex, MutexGuard};

/// Bir istegin kuyrukta bekleyebilecegi en cok seviye-gecisi (her boyut tick'i = 1 gecis).
/// Yuklu olmayan bir boyuta yazilan istek bundan sonra sonuc `found=false` ile duser.
pub const REQUEST_TTL_PASSES: u64 = 40;
/// Sonuc listesinin ust siniri (api okumazsa bellek buyumesin).
pub const MAX_RESULTS: usize = 1024;
/// Kuyruk ust siniri: fazlasi reddedilir.
pub const MAX_REQUESTS: usize = 4096;
/// Sorgu kutusu ust siniri.
pub const MAX_QUERIES: usize = 256;
/// Patlama kuyrugu ust siniri.
pub const MAX_EXPLOSIONS: usize = 64;

/// api crate'inin "bu kutudaki varliklari topla" istegi. Kutular kalicidir; `id` ile degistirilir/silinir.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryBox {
    /// api'nin kendi anahtari (or. oyuncu uuid'sinin alt 64 biti). Ayni id yeniden yazilir.
    pub id: u64,
    /// `minecraft:overworld` gibi.
    pub dimension: String,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// Toplanan bir canli varlik.
#[derive(Clone, Debug, PartialEq)]
pub struct EntityInfo {
    /// Ag varlik kimligi. Mob: `Mob::id` (mobs.rs:1323), oyuncu: `Guest::entity_id as u32`
    /// (lan/guest.rs:111; ayni id uzayi: game/lan_pvp.rs:224 `g.entity_id as u32 == id`).
    pub entity_id: u32,
    /// `minecraft:zombie`, oyuncu icin `minecraft:player`.
    pub kind: String,
    pub can_fly: bool,
    /// Oyuncuysa uuid'si.
    pub player: Option<u128>,
    /// Eksene hizali kutu (dunya koordinati).
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// Ayaktan goz yuksekligi (blok).
    pub eye_height: f64,
    /// Mutlak goz Y'si (= min[1] + eye_height).
    pub eye_y: f64,
    pub health: f32,
    pub max_health: f32,
    /// Doğal + giyilen zırh puanı (0 = yok).
    pub armor: f32,
    /// Araç zırh kademesi: 0 = araç değil, 1 = Düşük, 2 = Orta, 3 = Yüksek.
    pub armor_tier: u8,
    /// Özel isim veya oyuncu adı (boşsa `kind` kullanılır).
    pub display_name: String,
}

fn armor_item_points(item: &str) -> f32 {
    match item {
        "minecraft:leather_helmet" | "minecraft:leather_boots" | "minecraft:chainmail_boots"
        | "minecraft:golden_boots" => 1.0,
        "minecraft:leather_leggings" | "minecraft:chainmail_helmet" | "minecraft:iron_helmet"
        | "minecraft:iron_boots" | "minecraft:golden_helmet" | "minecraft:turtle_helmet" => 2.0,
        "minecraft:leather_chestplate" | "minecraft:golden_leggings" | "minecraft:diamond_helmet"
        | "minecraft:diamond_boots" | "minecraft:netherite_helmet" | "minecraft:netherite_boots" => 3.0,
        "minecraft:chainmail_leggings" => 4.0,
        "minecraft:chainmail_chestplate" | "minecraft:iron_leggings" | "minecraft:golden_chestplate" => 5.0,
        "minecraft:iron_chestplate" | "minecraft:diamond_leggings" | "minecraft:netherite_leggings" => 6.0,
        "minecraft:diamond_chestplate" | "minecraft:netherite_chestplate" => 8.0,
        s if s.starts_with("sbw:") && s.contains("helmet") => 3.0,
        s if s.starts_with("sbw:") && s.contains("chestplate") => 8.0,
        s if s.starts_with("sbw:") && s.contains("leggings") => 6.0,
        s if s.starts_with("sbw:") && s.contains("boots") => 3.0,
        _ => 0.0,
    }
}

fn armor_slots_points(slots: &[Option<horizon_client::items::ItemStack>; 4]) -> f32 {
    slots.iter().flatten().map(|s| armor_item_points(&s.item)).sum()
}

/// Bir boyutun son toplanan listesi.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub dimension: String,
    /// Toplandigi gecis (`PASS`).
    pub pass: u64,
    pub entities: Vec<EntityInfo>,
}

/// Hasarin turu: Horizon'un `DamageKind`'ina ve oyuncu hasar tipine eslenir.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HitKind {
    /// Mermi: mob'a `DamageKind::Arrow`, oyuncuya `minecraft:arrow` (projectile tag'i: kalkan, Projectile Protection).
    #[default]
    Bullet,
    Shock,
    /// Yakin dovus: `DamageKind::PlayerAttack` / `minecraft:player_attack`.
    Melee,
    /// Patlama: `DamageKind::Explosion` / `minecraft:player_explosion`.
    Explosion,
    /// Merminin zirhi yok sayan kismi (SBW `gunfire_absolute`, `BypassesArmor` orani; ProjectileEntity.kt:966-1003):
    /// mob'a `DamageKind::Generic` (DOGRULANDI mobs.rs:890-904 `bypasses_armor` listesinde), oyuncuya `minecraft:generic`
    /// (vanilla `bypasses_armor` etiketinde). DOGRULANMADI: Horizon oyuncu tarafinda `minecraft:generic`'in zirhi atladigi.
    BulletAbsolute,
}

impl HitKind {
    /// Mermi isabeti mi (SBW: `invulnerableTime = 0` ile `forceHurt`; ardisik mermiler hasar kalkanina takilmasin).
    pub fn is_bullet(self) -> bool {
        matches!(self, HitKind::Bullet | HitKind::BulletAbsolute | HitKind::Shock)
    }
}

/// api crate'inin kuyruga koydugu hasar istegi.
#[derive(Clone, Debug, PartialEq)]
pub struct DamageRequest {
    pub dimension: String,
    pub entity_id: u32,
    /// Son miktar (headshot carpani api tarafinda uygulanmis olmali).
    pub amount: f32,
    /// Saldiran oyuncunun uuid'si; None = sahipsiz hasar.
    pub attacker: Option<u128>,
    /// Yalniz sonuca tasinir (isabet isareti / ses icin); miktari degistirmez.
    pub headshot: bool,
    pub kind: HitKind,
    /// Geri tepme yonu icin kaynak konumu. None + attacker varsa saldiranin goz konumu kullanilir.
    pub from: Option<[f64; 3]>,
    /// Muhimmat delis sinifi (`PenetrationClass as u8`). Arac zirh seviyesiyle karsilastirilir.
    pub penetration: u8,
}

/// Uygulanan istegin sonucu.
#[derive(Clone, Debug, PartialEq)]
pub struct DamageResult {
    pub request: DamageRequest,
    /// Hedef bulundu (o boyutta canli mob ya da yerlesmis oyuncu).
    pub found: bool,
    /// Oyun hasari kabul etti (`Mob::damage_*` / `hurt_player_from` true dondu).
    pub hurt: bool,
    /// Hasardan sonra hedef olu.
    pub killed: bool,
    /// Uygulandigi gecis.
    pub pass: u64,
}

/// api crate'inin kuyruga koydugu sunucu patlama istegi (`Game::native_explode`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExplosionRequest {
    pub dimension: String,
    pub center: [f64; 3],
    pub radius: f32,
    pub fire: bool,
    pub break_blocks: bool,
}

pub struct Bridge {
    pub queries: Vec<QueryBox>,
    pub snapshots: Vec<Snapshot>,
    /// (eklendigi gecis, istek)
    pub requests: Vec<(u64, DamageRequest)>,
    pub results: Vec<DamageResult>,
    /// (eklendigi gecis, patlama istegi)
    pub explosions: Vec<(u64, ExplosionRequest)>,
}

pub static BRIDGE: Mutex<Bridge> = Mutex::new(Bridge {
    queries: Vec::new(),
    snapshots: Vec::new(),
    requests: Vec::new(),
    results: Vec::new(),
    explosions: Vec::new(),
});

/// Sunucu seviye-gecisi sayaci (her `native_level_tick_post` +1).
pub static PASS: AtomicU64 = AtomicU64::new(0);

/// Istemci (pencere): api crate'inin biriktirdigi kamera tepmesi, derece: (yaw'a eklenecek, yukari kalkis).
/// `native_frame` HEAD helper'i (sbw_frame.rs) her karede bosaltip `turn_player` ile uygular.
pub static CAMERA_KICK: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

/// api crate'i: bir karenin tepmesini ekler (`engine::recoil::CameraKick`; `yaw` -> yRot'a eklenir,
/// `pitch_up` > 0 -> kamera yukari, yani xRot azalir).
pub fn add_camera_kick(yaw: f64, pitch_up: f64) {
    if !yaw.is_finite() || !pitch_up.is_finite() {
        return;
    }
    let mut k = CAMERA_KICK.lock().unwrap_or_else(|e| e.into_inner());
    // Pencere bir sure kare cizmezse birikme sinirli kalsin.
    k.0 = (k.0 + yaw).clamp(-45.0, 45.0);
    k.1 = (k.1 + pitch_up).clamp(-45.0, 45.0);
}

fn take_camera_kick() -> (f64, f64) {
    std::mem::take(&mut *CAMERA_KICK.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Zehirlenmis kilidi de acar (bir hook panic'i koprüyü kalici kilitlemesin).
pub fn lock() -> MutexGuard<'static, Bridge> {
    BRIDGE.lock().unwrap_or_else(|e| e.into_inner())
}

fn overlaps(q: &QueryBox, min: [f64; 3], max: [f64; 3]) -> bool {
    (0..3).all(|i| min[i] <= q.max[i] && max[i] >= q.min[i])
}

fn finite3(v: [f64; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

// ---------------------------------------------------------------- api crate'inin cagirdigi saf fonksiyonlar
// (Game gerektirmez; her iş parcaciginda guvenli.)

/// Sorgu kutusu ekler ya da ayni `id`'liyi degistirir. Gecersiz kutu ya da sinir asimi: false.
pub fn set_query(q: QueryBox) -> bool {
    if !finite3(q.min) || !finite3(q.max) || (0..3).any(|i| q.min[i] > q.max[i]) {
        return false;
    }
    let mut b = lock();
    if let Some(old) = b.queries.iter_mut().find(|o| o.id == q.id) {
        *old = q;
        return true;
    }
    if b.queries.len() >= MAX_QUERIES {
        return false;
    }
    b.queries.push(q);
    true
}

pub fn remove_query(id: u64) {
    lock().queries.retain(|q| q.id != id);
}

pub fn clear_queries() {
    lock().queries.clear();
}

/// O boyutun son listesi (kopya).
pub fn snapshot(dimension: &str) -> Option<Snapshot> {
    lock().snapshots.iter().find(|s| s.dimension == dimension).cloned()
}

/// Son listeden `min..max` kutusuna degen varliklar.
pub fn entities_in(dimension: &str, min: [f64; 3], max: [f64; 3]) -> Vec<EntityInfo> {
    let probe = QueryBox { id: 0, dimension: String::new(), min, max };
    lock()
        .snapshots
        .iter()
        .find(|s| s.dimension == dimension)
        .map(|s| s.entities.iter().filter(|e| overlaps(&probe, e.min, e.max)).cloned().collect())
        .unwrap_or_default()
}

/// Hasar istegini kuyruga koyar. Gecersiz miktar ya da dolu kuyruk: false.
pub fn queue_damage(r: DamageRequest) -> bool {
    if !r.amount.is_finite() || r.amount < 0.0 || r.from.is_some_and(|f| !finite3(f)) {
        return false;
    }
    let pass = PASS.load(Ordering::Relaxed);
    let mut b = lock();
    if b.requests.len() >= MAX_REQUESTS {
        return false;
    }
    b.requests.push((pass, r));
    true
}

/// Patlama istegini kuyruga koyar. Gecersiz merkez/yaricap ya da dolu kuyruk: false.
pub fn queue_explosion(req: ExplosionRequest) -> bool {
    if !finite3(req.center) || !(req.radius.is_finite() && req.radius > 0.0 && req.radius <= 32.0) {
        return false;
    }
    let pass = PASS.load(Ordering::Relaxed);
    let mut b = lock();
    if b.explosions.len() >= MAX_EXPLOSIONS {
        return false;
    }
    b.explosions.push((pass, req));
    true
}

/// Roket yük alanı: 1 yakıcı, 2 zehir, 3 duman (yalnız görsel), 4 körlük/parlama.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectZone {
    pub center: [f64; 3],
    pub radius: f64,
    pub kind: u8,
    /// Bu geçişten sonra alan kalkar.
    pub until_pass: u64,
    /// Alandakilere her uygulamada verilen efekt süresi (tick).
    pub effect_ticks: i32,
}

static ZONES: Mutex<Vec<(String, EffectZone)>> = Mutex::new(Vec::new());

/// `life_ticks` boyunca duran bir efekt alanı ekler (en çok 64 alan; en eskisi düşer).
pub fn add_effect_zone(dimension: &str, center: [f64; 3], radius: f64, kind: u8, life_ticks: u64, effect_ticks: i32) {
    if !finite3(center) || !radius.is_finite() || radius <= 0.0 {
        return;
    }
    let until_pass = PASS.load(Ordering::Relaxed) + life_ticks;
    let mut z = ZONES.lock().unwrap_or_else(|e| e.into_inner());
    if z.len() >= 64 {
        z.remove(0);
    }
    z.push((dimension.to_owned(), EffectZone { center, radius, kind, until_pass, effect_ticks }));
}

/// Bu boyuttaki etkin alanlar (istemci partikülleri için).
pub fn effect_zones(dimension: &str) -> Vec<EffectZone> {
    let pass = PASS.load(Ordering::Relaxed);
    ZONES.lock().unwrap_or_else(|e| e.into_inner()).iter()
        .filter(|(d, z)| d == dimension && z.until_pass > pass)
        .map(|(_, z)| *z)
        .collect()
}

/// Birikmis sonuclari alir (listeyi bosaltir).
pub fn take_results() -> Vec<DamageResult> {
    std::mem::take(&mut lock().results)
}

pub fn current_pass() -> u64 {
    PASS.load(Ordering::Relaxed)
}

// ---------------------------------------------------------------- oyun tarafi (yalniz crate::game icinden)

impl Game<'_> {
    /// `native_frame` HEAD'inden (sbw_frame.rs): biriken kamera tepmesini oyuncunun bakisina uygular.
    /// DOGRULANDI game/perspective.rs:562 `pub(super) fn turn_player(&mut self, xo: f64, yo: f64)` (fare donusu,
    /// `Entity.turn`); horizon-client-input/src/mouse.rs:110-118 `yRot += xo*0.15`, `xRot += yo*0.15`, xRot [-90,90].
    /// DOGRULANDI game/native_hooks.rs:8883 `native_window()`: yalniz pencerenin Game'i (sunucu Game'i kuyrugu bosaltmasin).
    pub(super) fn sbw_camera_frame(&mut self) {
        if !self.native_window() || self.player.is_none() {
            return;
        }
        let (yaw, pitch_up) = take_camera_kick();
        if yaw == 0.0 && pitch_up == 0.0 {
            return;
        }
        self.turn_player(yaw / 0.15, -pitch_up / 0.15);
    }

    /// Blok delme tablosu (AP/APFSDS): her blok adi icin sertlik ve ses turu, bir kez doldurulur.
    /// DOGRULANDI horizon-items/src/blocks.rs:48-75 `StateFacts { name, hardness, can_occlude, sounds.break_sound }`,
    /// `BlockFacts.states` pub; game.rs:2036 `Resources::facts()`.
    fn sbw_init_pierce(&self) {
        let mut table: std::collections::HashMap<String, (f32, bool, bool, bool)> = std::collections::HashMap::new();
        for state in &self.res.facts().states {
            let sound = &*state.sounds.break_sound;
            let metal = sound.contains(".metal.") || sound.contains(".copper.") || sound.contains(".netherite_block.");
            table.entry(state.name.to_string()).or_insert((
                state.hardness,
                state.can_occlude || sound.contains(".glass."),
                sound.contains(".stone."),
                metal,
            ));
        }
        let _ = PIERCE.set(table);
    }

    /// `native_level_tick_post` HEAD'inden (bkz. level_tick.rs). Sunucunun o anki seviyesi `dimension`.
    pub(super) fn sbw_world_level_tick(&mut self, dimension: &str) {
        // DOGRULANDI game/native_mobs.rs:153-156: `self.remote.is_none() && dimension == self.dim.id()`
        // simule eden seviyenin olcutu. levels.rs:470+505: enter_level(dim) sonrasi cagrilir.
        if self.remote.is_some() || dimension != self.dim.id() {
            return;
        }
        // Bir oyuncunun turu icindeyken (as_guest) cagrilmaz; yine de korun: diger oyuncular host'ta degil.
        if self.lan_acting.is_some() {
            return;
        }
        let pass = PASS.fetch_add(1, Ordering::Relaxed) + 1;
        if PIERCE.get().is_none() {
            self.sbw_init_pierce();
        }

        // 0) LAN konuklarından gelen araç envanteri açma istekleri (`sbw:vmenu`).
        let menu_uuids: Vec<(u128, u64)> = {
            let mut reqs = MENU_REQUESTS.lock().unwrap();
            let mut keep = Vec::new();
            let mut mine = Vec::new();
            for (uuid, at) in reqs.drain(..) {
                if pass.saturating_sub(at) > 4 {
                    continue;
                }
                let in_dim = self.lan.as_ref().is_some_and(|h| {
                    h.hub.guests.iter().any(|g| g.placed && g.loaded && g.uuid == uuid && g.dimension == dimension)
                });
                if in_dim {
                    mine.push((uuid, at));
                } else {
                    keep.push((uuid, at));
                }
            }
            *reqs = keep;
            mine
        };
        for (uuid, _) in menu_uuids {
            let _ = super::sbw_car_inventory::open_menu_for_guest(self, uuid);
        }

        // 1) Bu boyutun isteklerini al (kilit kisa).
        let (mine, expired, queries, mine_exp) = {
            let mut b = lock();
            let mut mine = Vec::new();
            let mut expired = Vec::new();
            b.requests.retain(|(at, r)| {
                if r.dimension == dimension {
                    mine.push(r.clone());
                    false
                } else if pass.saturating_sub(*at) > REQUEST_TTL_PASSES {
                    expired.push(r.clone());
                    false
                } else {
                    true
                }
            });
            let mut mine_exp = Vec::new();
            b.explosions.retain(|(at, e)| {
                if pass.saturating_sub(*at) > REQUEST_TTL_PASSES {
                    false
                } else if e.dimension == dimension {
                    mine_exp.push(e.clone());
                    false
                } else {
                    true
                }
            });
            let queries: Vec<QueryBox> =
                b.queries.iter().filter(|q| q.dimension == dimension).cloned().collect();
            (mine, expired, queries, mine_exp)
        };

        // 2) Uygula (kilit YOK).
        let mut results: Vec<DamageResult> = Vec::with_capacity(mine.len() + expired.len());
        for r in mine {
            let (found, hurt, killed) = self.sbw_apply(&r, dimension);
            results.push(DamageResult { request: r, found, hurt, killed, pass });
        }
        for r in expired {
            results.push(DamageResult { request: r, found: false, hurt: false, killed: false, pass });
        }
        // DOGRULANDI game.rs:220 `mod native_explosions;` ve native_explosions.rs:48 `pub(super) fn native_explode`.
        for e in mine_exp {
            let blast = if e.break_blocks && break_blocks() {
                super::native_explosions::NativeBlast::Tnt
            } else {
                super::native_explosions::NativeBlast::Keep
            };
            let _ = self.native_explode(dimension, e.center, e.radius, e.fire, blast);
        }

        // 2b) Arac tamir / enkaz kurtarma / levye istekleri.
        for req in take_repairs(dimension) {
            let mut best: Option<(usize, f64)> = None;
            for (i, m) in self.mobs.iter().enumerate() {
                if m.removed || !m.alive() || crate::mobs::sbw_vehicle_defs::vehicle(&m.kind.id).is_none() {
                    continue;
                }
                let dx = m.position.x - req.center[0];
                let dy = (m.position.y + 1.0) - req.center[1];
                let dz = m.position.z - req.center[2];
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 <= req.radius * req.radius && best.is_none_or(|(_, bd)| d2 < bd) {
                    best = Some((i, d2));
                }
            }
            if let Some((i, _)) = best {
                let m = &mut self.mobs[i];
                if req.crowbar {
                    // Levye: enkazı veya aracı hızlıca sök/sıfırla.
                    if is_broken(m.id) {
                        set_broken(m.id, false);
                        m.health = 0.0;
                    } else {
                        m.velocity = horizon_core::geometry::Vec3::ZERO;
                    }
                } else {
                    let max_hp = m.attrs.max_health.max(1.0);
                    m.health = (m.health + req.amount).min(max_hp);
                    if is_broken(m.id) && m.health >= max_hp * 0.25 {
                        set_broken(m.id, false);
                    }
                }
            }
        }
        // 2b2) Roket yük alanları (yangın / zehir / körlük), 10 tickte bir.
        if pass.is_multiple_of(10) {
            self.sbw_apply_zones(dimension, pass);
        }
        // 2b2b) Işık dronları: hava bloğuna ışık koy / yalnız ışık bloğunu kaldır.
        let lights: Vec<([i32; 3], bool)> = {
            let mut g = LIGHT_REQUESTS.lock().unwrap();
            let mut out = Vec::new();
            g.retain(|(d, p, on)| {
                if d == dimension {
                    out.push((*p, *on));
                    false
                } else {
                    true
                }
            });
            out
        };
        for (pos, on) in lights {
            let (from, to) = if on { ("minecraft:air", "minecraft:light") } else { ("minecraft:light", "minecraft:air") };
            if self.native_block(pos).as_str() == from
                && let Some(state) = self.pack.assets.registry.default_state(to)
                && self.native_set_block(dimension, pos, state, 3)
            {
                let mut lit = LIT.lock().unwrap();
                if on {
                    lit.push((dimension.to_owned(), pos));
                } else {
                    lit.retain(|(d, p)| !(d == dimension && *p == pos));
                }
            }
        }
        // 2b3) Sürülmeyen araçlar havada asılı kalmasın (askı kilitli helikopter hariç).
        super::sbw_car_drive::idle_fall(self);
        // 2c) Oyuncu can yenileme istekleri (medical_kit).
        for (uuid, heal) in take_heals() {
            if let Some(host) = self.lan.as_mut() {
                if let Some(g) = host.hub.guests.iter_mut().find(|g| g.placed && !g.dead && g.uuid == uuid) {
                    g.health = (g.health + heal).min(20.0);
                }
            }
        }

        // 2d) Araç envanterinden mühimmat tüketimi (vehicle_fire.rs -> sbw_car_inventory).
        for (vid, item, count) in take_vehicle_consumes() {
            super::sbw_car_inventory::take_item(self, vid, &item, count);
        }

        // 2e) İşlevsel blok aksiyonları (mancınık, konteyner) ve zıplama pedi / dikenli tel.
        for act in take_block_actions(dimension) {
            match act {
                BlockAction::Catapult(pos) => {
                    let _ = super::sbw_machines::trigger_catapult(self, pos);
                }
                BlockAction::OpenContainer(pos, spawn_vehicle) => {
                    super::sbw_machines::open_container(self, dimension, pos, spawn_vehicle);
                }
            }
        }
        super::sbw_machines::tick_world_blocks(self, dimension);
        self.sbw_step_radars(dimension);

        // 3) Topla (hasardan SONRA: olen hedef listeye girmez).
        let entities = if queries.is_empty() { Vec::new() } else { self.sbw_collect(&queries, dimension) };
        let broken_pos: Vec<[f64; 3]> = self.mobs.iter()
            .filter(|m| !m.removed && m.alive() && is_broken(m.id))
            .map(|m| [m.position.x, m.position.y + 1.5, m.position.z])
            .collect();
        update_broken_positions(dimension, broken_pos);
        // Araç görsel durumları: sürülenler her tick, hepsi 20 tickte bir (yeni gelen oyuncular için).
        let states = super::sbw_car_drive::vehicle_states(self, pass.is_multiple_of(20));
        publish_vstates(dimension, states);

        // 4) Yaz.
        let mut b = lock();
        b.results.extend(results);
        let over = b.results.len().saturating_sub(MAX_RESULTS);
        if over > 0 {
            b.results.drain(..over);
        }
        let snap = Snapshot { dimension: dimension.to_owned(), pass, entities };
        match b.snapshots.iter_mut().find(|s| s.dimension == dimension) {
            Some(s) => *s = snap,
            None => b.snapshots.push(snap),
        }
    }

    /// DOGRULANDI mobs.rs:3899 `Mob::add_effect(&'static str, ticks, amp)`, mobs.rs:2452 `Mob::ignite_for_ticks`,
    /// game/creatures.rs:3826 `give_player_effect`, lightning.rs:698 `Player::ignite_for_ticks(i32) -> Result`.
    fn sbw_apply_zones(&mut self, dimension: &str, pass: u64) {
        let zones: Vec<EffectZone> = {
            let mut z = ZONES.lock().unwrap_or_else(|e| e.into_inner());
            z.retain(|(_, e)| e.until_pass > pass);
            z.iter().filter(|(d, e)| d == dimension && e.kind != 3).map(|(_, e)| *e).collect()
        };
        let inside = |z: &EffectZone, p: [f64; 3]| {
            let d2: f64 = (0..3).map(|i| (p[i] - z.center[i]).powi(2)).sum();
            d2 <= z.radius * z.radius
        };
        for z in &zones {
            let t = z.effect_ticks;
            for m in self.mobs.iter_mut() {
                if m.removed || !m.alive() || crate::mobs::sbw_vehicle_defs::vehicle(&m.kind.id).is_some() {
                    continue;
                }
                if !inside(z, [m.position.x, m.position.y + 0.5, m.position.z]) {
                    continue;
                }
                match z.kind {
                    1 => m.ignite_for_ticks(t),
                    2 => m.add_effect("minecraft:poison", t, 1),
                    4 => {
                        m.add_effect("minecraft:blindness", t, 0);
                        m.add_effect("minecraft:nausea", t, 0);
                        m.add_effect("minecraft:glowing", t, 0);
                    }
                    _ => {}
                }
            }
        }
        // Oyuncular: sunucu iş parçacığında hepsi hub konuğu (tek oyunculuda pencere de); etkiyi konuğun turunda ver.
        let Some(mut host) = self.lan.take() else { return };
        let hits: Vec<(u32, u8, i32)> = host
            .hub
            .guests
            .iter()
            .filter(|g| g.placed && g.loaded && !g.dead && !g.spectator() && g.dimension == dimension)
            .flat_map(|g| {
                let p = [g.position[0], g.position[1] + 0.9, g.position[2]];
                zones.iter().filter(move |z| inside(z, p)).map(move |z| (g.conn, z.kind, z.effect_ticks))
            })
            .collect();
        for (conn, kind, t) in hits {
            let _ = self.as_guest(&mut host, conn, |g| match kind {
                1 => {
                    if let Some(pl) = g.player.as_mut() {
                        let _ = pl.ignite_for_ticks(t);
                    }
                }
                2 => g.give_player_effect("minecraft:poison", t, 1),
                4 => {
                    g.give_player_effect("minecraft:blindness", t, 0);
                    g.give_player_effect("minecraft:nausea", t, 0);
                    g.give_player_effect("minecraft:glowing", t, 0);
                }
                _ => {}
            });
        }
        self.lan = Some(host);
    }

    fn sbw_collect(&self, queries: &[QueryBox], dimension: &str) -> Vec<EntityInfo> {
        let hit = |min: [f64; 3], max: [f64; 3]| queries.iter().any(|q| overlaps(q, min, max));
        let mut out = Vec::new();
        // DOGRULANDI game/native_mobs.rs:223-226 `self.mobs.iter().filter(|m| !m.removed && m.alive())`.
        for m in self.mobs.iter() {
            if m.removed || !m.alive() {
                continue;
            }
            // DOGRULANDI mobs.rs:3125 `pub fn bounds(&self) -> Aabb`;
            // horizon-core/src/geometry/mod.rs:353,357 `min_position()/max_position() -> Vec3` (pub x,y,z :100).
            let b = m.bounds();
            let (lo, hi) = (b.min_position(), b.max_position());
            let (min, max) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
            if !hit(min, max) {
                continue;
            }
            // DOGRULANDI mobs/living.rs:558 `pub fn eye_height(&self) -> f64` (dims().2; bebek/olcek dahil).
            let eye = m.eye_height();
            out.push(EntityInfo {
                entity_id: m.id,
                kind: m.kind.id.clone(), // DOGRULANDI mobs.rs:1324 `kind: Arc<MobType>`, :364 `pub id: String`
                can_fly: m.kind.flags.flying
                    || m.kind.flags.omnidirectional
                    || matches!(
                        m.kind.id.as_str(),
                        "minecraft:allay" | "minecraft:bat" | "minecraft:blaze"
                            | "minecraft:ender_dragon" | "minecraft:vex" | "minecraft:wither"
                    ),
                player: None,
                min,
                max,
                eye_height: eye,
                eye_y: m.position.y + eye,
                health: m.health, // DOGRULANDI mobs.rs:1348
                max_health: m.attrs.max_health,
                armor: m.kind.armor + armor_slots_points(&m.extra.armor),
                armor_tier: if crate::mobs::sbw_vehicle_defs::vehicle(&m.kind.id).is_some() {
                    match crate::mobs::sbw_vehicle_defs::vehicle_armor_tier(&m.kind.id) {
                        crate::mobs::sbw_vehicle_weapon::ArmorTier::Low => 1,
                        crate::mobs::sbw_vehicle_weapon::ArmorTier::Medium => 2,
                        crate::mobs::sbw_vehicle_weapon::ArmorTier::High => 3,
                    }
                } else {
                    0
                },
                display_name: m.custom_name.clone().unwrap_or_default(),
            });
        }
        // Oyuncular: sunucu iş parcaciginda hepsi hub konugu (tek oyunculuda pencere de).
        // DOGRULANDI game/lan_actions.rs:313-323 ayni filtre (placed && loaded && !dead && !spectator, g.bounds()).
        if let Some(host) = self.lan.as_ref() {
            for g in host.hub.guests.iter() {
                if !g.placed || !g.loaded || g.dead || g.spectator() || g.dimension != dimension {
                    continue;
                }
                // DOGRULANDI lan/guest.rs:747 `pub fn bounds(&self) -> Aabb`, :756 `pub fn eye_height(&self) -> f64`
                // (eğilme vb. `dimensions()` icinde).
                let b = g.bounds();
                let (lo, hi) = (b.min_position(), b.max_position());
                let (min, max) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
                if !hit(min, max) {
                    continue;
                }
                let eye = g.eye_height();
                out.push(EntityInfo {
                    entity_id: g.entity_id as u32,
                    kind: "minecraft:player".to_owned(),
                    can_fly: g.flying || g.fall_flying,
                    player: Some(g.uuid),
                    min,
                    max,
                    eye_height: eye,
                    eye_y: g.position[1] + eye,
                    health: g.health,
                    max_health: 20.0,
                    armor: armor_slots_points(&g.armor),
                    armor_tier: 0,
                    display_name: g.name.clone(),
                });
            }
        }
        out
    }

    /// (found, hurt, killed)
    fn sbw_apply(&mut self, r: &DamageRequest, dimension: &str) -> (bool, bool, bool) {
        let victim_guest = self.lan.as_ref().and_then(|host| {
            host.hub
                .guests
                .iter()
                .find(|g| g.placed && !g.dead && g.entity_id as u32 == r.entity_id && g.dimension == dimension)
                .map(|g| g.conn)
        });
        if let Some(conn) = victim_guest {
            return self.sbw_hurt_guest(conn, r);
        }
        if self.mobs.iter().any(|m| m.id == r.entity_id && !m.removed && m.alive()) {
            let (hurt, killed) = self.sbw_hurt_mob(r);
            return (true, hurt, killed);
        }
        (false, false, false)
    }

    /// Saldiran oyuncunun baglantisi ve goz konumu (yerlesmis, olu olmayan).
    fn sbw_attacker(&self, uuid: Option<u128>) -> Option<(u32, [f64; 3])> {
        let uuid = uuid?;
        let host = self.lan.as_ref()?;
        let g = host.hub.guests.iter().find(|g| g.placed && !g.dead && g.uuid == uuid)?;
        Some((g.conn, [g.position[0], g.position[1] + g.eye_height(), g.position[2]]))
    }

    /// Mob'a oyuncu kaynakli hasar. `/damage <mob> .. by <oyuncu>` yolunun kopyasi:
    /// DOGRULANDI game/commands/world_cmds.rs:220-262 (cmd_damage Target::Mob kolu) ve :382-410 (command_damage_mob).
    fn sbw_hurt_mob(&mut self, r: &DamageRequest) -> (bool, bool) {
        let attacker = self.sbw_attacker(r.attacker);
        let kind = match r.kind {
            HitKind::Bullet | HitKind::Shock => DamageKind::Arrow,
            HitKind::Melee => DamageKind::PlayerAttack,
            HitKind::Explosion => DamageKind::Explosion,
            HitKind::BulletAbsolute => DamageKind::Generic,
        };
        // DOGRULANDI mobs.rs:781-786 `pub struct Damage { kind, attacker: Option<Who>, from: Option<[f64;3]>, attacker_species }`.
        let damage = Damage {
            kind,
            attacker: attacker.map(|_| Who::Player),
            from: r.from.or(attacker.map(|a| a.1)),
            attacker_species: None,
        };
        let id = r.entity_id;
        let mut amount = r.amount;
        if let Some(m) = self.mobs.iter().find(|m| m.id == id && !m.removed && m.alive()) {
            if let Some(def) = crate::mobs::sbw_vehicle_defs::vehicle(&m.kind.id) {
                let armor_tier = crate::mobs::sbw_vehicle_defs::vehicle_armor_tier(&m.kind.id);
                let pen_class = crate::mobs::sbw_vehicle_weapon::PenetrationClass::from_u8(r.penetration);
                let pen_mult = crate::mobs::sbw_vehicle_weapon::evaluate_penetration(armor_tier, pen_class);
                if pen_mult <= 0.0 {
                    return (false, false);
                }
                amount *= pen_mult;
                if let Some(hit_pt) = damage.from {
                    let hit = crate::mobs::sbw_vehicle_weapon::evaluate_armor_hit(
                        [m.position.x, m.position.y, m.position.z],
                        m.yaw,
                        def.half_width,
                        def.half_length,
                        def.height,
                        hit_pt,
                    );
                    amount = (amount * hit.multiplier).max(1.0);
                } else {
                    amount = amount.max(1.0);
                }
            }
        }
        if r.kind.is_bullet() || r.kind == HitKind::Explosion {
            // SBW ProjectileEntity.kt:966-1003: her mermi vurusu `invulnerableTime = 0` ile (forceHurt);
            // direkt roket/patlama cift hasari da i-frame'e takilmasin.
            // DOGRULANDI mobs.rs:1350 `pub invulnerable: i32`, :3407-3423 `invulnerable > 10` iken yalniz fark islenir.
            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                m.invulnerable = 0;
            }
        }
        let hurt = match attacker {
            // Baska bir konugun hasari: onun durumu takilarak (world_cmds.rs:246-257 ile ayni).
            // DOGRULANDI game/lan_actions.rs:330 `pub(super) fn as_guest<R>(&mut self, host: &mut LanHost, conn: u32, f) -> Option<R>`.
            Some((conn, _)) if self.lan_acting != Some(conn) => match self.lan.take() {
                Some(mut host) => {
                    let hurt = self
                        .as_guest(&mut host, conn, |g| g.sbw_damage_mob(id, amount, damage))
                        .unwrap_or(false);
                    if hurt {
                        // DOGRULANDI game/lan.rs:241 `pub mob_players: FxHashMap<u32, u32>`.
                        host.mob_players.insert(id, conn);
                    }
                    self.lan = Some(host);
                    hurt
                }
                None => false,
            },
            _ => self.sbw_damage_mob(id, amount, damage),
        };
        let killed = !self.mobs.iter().any(|m| m.id == id && !m.removed && m.alive());
        if hurt && !killed && r.kind == HitKind::Shock
            && let Some(mob) = self.mobs.iter_mut().find(|m| m.id == id)
        {
            mob.add_effect("minecraft:slowness", 100, 3);
        }
        (hurt, killed)
    }

    /// `command_damage_mob`'un (world_cmds.rs:382, ozel fn: buradan cagrilamaz) birebir kopyasi.
    pub(super) fn sbw_damage_mob_cactus(&mut self, id: u32, amount: f32) -> bool {
        let damage = Damage::of(DamageKind::Generic);
        self.sbw_damage_mob(id, amount, damage)
    }

    fn sbw_damage_mob(&mut self, id: u32, amount: f32, damage: Damage) -> bool {
        // DOGRULANDI game/mace.rs:184 `pub(super) fn owner_damage_uuid(&self) -> Option<[i32; 4]>`.
        let player_uuid = (damage.attacker == Some(Who::Player))
            .then(|| self.owner_damage_uuid())
            .flatten();
        let mut reinforcements: Vec<(u32, Who)> = Vec::new();
        let hurt = self.mobs.iter_mut().find(|m| m.id == id).is_some_and(|m| {
            let queued = m.outbox.len(); // DOGRULANDI mobs.rs:1433 `pub outbox: Vec<MobEvent>`
            // DOGRULANDI mobs.rs:3249 `pub fn damage_with(&mut self, amount: f32, source: Damage,
            //   armor_effectiveness: Option<&mut dyn FnMut(f32) -> f32>) -> bool`
            // DOGRULANDI mobs.rs:3259 `pub fn damage_with_player_uuid(&mut self, amount, source, uuid: [i32; 4], armor_effectiveness) -> bool`
            let hurt = match player_uuid {
                Some(uuid) => m.damage_with_player_uuid(amount, damage, uuid, None),
                None => m.damage_with(amount, damage, None),
            };
            // Araç canı ilk kez bittiğinde ölmeden önce Broken (enkaz) durumuna geçer (%10 enkaz canı).
            if hurt
                && m.health <= 0.0
                && crate::mobs::sbw_vehicle_defs::vehicle(&m.kind.id).is_some()
                && !is_broken(m.id)
            {
                set_broken(m.id, true);
                m.health = (m.attrs.max_health * 0.10).max(1.0);
                m.death_time = 0;
                m.removed = false;
                m.extra.scratch[3] = 0;
                m.velocity = horizon_core::geometry::Vec3::ZERO;
                m.needs_sync = true;
            }
            if hurt {
                // world_cmds.rs:17 take_new_reinforcements (ozel) kopyasi.
                let mut index = 0;
                m.outbox.retain(|event| {
                    let new = index >= queued;
                    index += 1;
                    if new && let MobEvent::Reinforcements { mob, target } = event {
                        reinforcements.push((*mob, *target));
                        false
                    } else {
                        true
                    }
                });
            }
            hurt
        });
        if hurt {
            // DOGRULANDI game/creatures.rs:1803 `pub(super) fn resolve_player_responsible(&mut self, victim: u32, source: Damage)`.
            self.resolve_player_responsible(id, damage);
            if damage.attacker == Some(Who::Player) {
                // DOGRULANDI game.rs:2704 `last_hurt_by_player: HashMap<u32, Option<u32>>`.
                self.last_hurt_by_player.insert(id, self.lan_acting);
                if let Some(host) = self.lan.as_mut() {
                    match self.lan_acting {
                        Some(conn) => {
                            host.mob_players.insert(id, conn);
                        }
                        None => {
                            host.mob_players.remove(&id);
                        }
                    }
                }
            }
        }
        for (mob, target) in reinforcements {
            // DOGRULANDI game/zombie_reinforcements.rs:32 `pub(super) fn call_reinforcements(&mut self, caller: u32, target: Who)`.
            self.call_reinforcements(mob, target);
        }
        hurt
    }

    /// Oyuncuya (konuk) oyuncu kaynakli hasar: oyuncu mermisinin oyuncuya isabet yolu.
    /// DOGRULANDI game/lan_pvp.rs:235-274 (projectile_hits_player: pvp kurali + takimlar, guest_hit_by,
    /// combat.refuse_player_hit / projectile_attacker).
    fn sbw_hurt_guest(&mut self, conn: u32, r: &DamageRequest) -> (bool, bool, bool) {
        let attacker = self.sbw_attacker(r.attacker);
        if attacker.is_some_and(|(a, _)| a == conn) {
            // Kendine ates: sayma.
            return (true, false, false);
        }
        let Some(mut host) = self.lan.take() else {
            return (false, false, false);
        };
        let attacker_conn = attacker.map(|a| a.0);
        // DOGRULANDI horizon-client-core/src/scoreboard.rs:1006 `players_team(&self, &str) -> Option<&Team>`,
        // :570 `teams_allow_damage(Option<&Team>, Option<&Team>) -> bool`; game/scoreboard.rs:63 `pub board`.
        let team_of = |game: &Self, name: &str| game.score.board.players_team(name).cloned();
        let attacker_team = attacker_conn.and_then(|c| host.hub.guest(c)).and_then(|g| team_of(self, &g.name));
        let target_team = host.hub.guest(conn).and_then(|g| team_of(self, &g.name));
        let refused = attacker_conn.is_some()
            && !(self.ui.rules.bool("pvp")
                && horizon_client::scoreboard::teams_allow_damage(target_team.as_ref(), attacker_team.as_ref()));
        // DOGRULANDI game/lan_pvp.rs:276 `pub(super) fn player_attacker(&self, host: &LanHost, conn: Option<u32>) -> Option<(u32, Text)>`.
        let shooter = self.player_attacker(&host, attacker_conn);
        let damage_type = match r.kind {
            HitKind::Bullet | HitKind::Shock => "minecraft:arrow",
            HitKind::Melee => "minecraft:player_attack",
            HitKind::Explosion => "minecraft:player_explosion",
            HitKind::BulletAbsolute => "minecraft:generic",
        };
        let from = r.from.or(attacker.map(|a| a.1));
        let amount = r.amount;
        // DOGRULANDI game/lan_mobs.rs:327 `pub(super) fn guest_hit_by<R>(&mut self, host: &mut LanHost, conn: u32, f) -> Option<R>`.
        let (hurt, killed_now) = self
            .guest_hit_by(&mut host, conn, |g| {
                // DOGRULANDI game/game_mode.rs:32 `pub(super) fn spectator(&self) -> bool`.
                if g.spectator() {
                    return (false, false);
                }
                // DOGRULANDI game/combat.rs:103,106 `pub(super) projectile_attacker / refuse_player_hit`.
                g.combat.refuse_player_hit = refused;
                g.combat.projectile_attacker = shooter;
                // DOGRULANDI game/creatures.rs:3637 `pub(super) fn hurt_player_from(&mut self, amount: f32,
                //   from: Option<[f64; 3]>, damage_type: &str, known: Option<Option<u32>>) -> bool`.
                // known = Some(None): "mob saldiran yok" (en yakin mob'u tahmin etmesin; world_cmds.rs:207-210 gibi).
                let hurt = g.hurt_player_from(amount, from, damage_type, Some(None));
                if hurt && r.kind == HitKind::Shock {
                    g.give_player_effect("minecraft:slowness", 100, 3);
                }
                // DOGRULANDI creatures.rs:322,3589 `p.health.dead_or_dying()` ayni tick'te kesin olum verir (S7).
                let dead = hurt && g.player.as_ref().is_some_and(|p| p.health.dead_or_dying());
                g.combat.refuse_player_hit = false;
                g.combat.projectile_attacker = None;
                (hurt, dead)
            })
            .unwrap_or((false, false));
        let killed = killed_now || host.hub.guest(conn).is_some_and(|g| g.dead || g.health <= 0.0);
        self.lan = Some(host);
        (true, hurt, killed)
    }
}

// ---------------------------------------------------------------------------
// Arac / taret ortak durumu (tek oyunculu): oyun iş parcacigindaki mixin (sbw_car_drive.rs) yazar,
// api crate'inin sunucu hook'lari (player_tick, level_tick_post) ve HUD okur. Iki taraf ayni surecte
// (tek oyunculu "Server thread" + pencere); veri statik Mutex/atomic'te. Cok oyunculu DOGRULANMADI/desteksiz.

/// `VehicleFeed` bundan eskiyse (ms) etkin sayilmaz (surucu indi / oyun durdu).
pub const FEED_TTL_MS: u64 = 400;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleFeed {
    /// Son yazim (unix ms).
    pub stamp_ms: u64,
    pub uuid: u128,
    /// Binilen aracin mob kimligi.
    pub vehicle: u32,
    /// Seçili silah kimliği (`sbw_vehicle_weapon::W_*`); 0 = koltukta silah yok.
    pub weapon: u8,
    /// Koltuğun silah listesindeki sırası ve uzunluğu (fare tekerleği ile geçiş).
    pub weapon_idx: u8,
    pub weapon_count: u8,
    /// Seçili silahın mermi türü sırası (N tuşu).
    pub ammo_idx: u8,
    /// Silahı taşıyan taret (`VehicleDef.turrets` sırası).
    pub turret_idx: u8,
    /// V duman yelpazesinin dünya çıkış noktası ve gövde yaw'ı (derece).
    pub smoke_origin: [f64; 3],
    pub hull_yaw: f32,
    /// Oyuncu taret koltugunda (silahi o kullaniyor).
    pub armed_seat: bool,
    pub seat: u8,
    pub seat_count: u8,
    /// Bit i: koltuk i silahli.
    pub armed_mask: u16,
    pub muzzle: [f64; 3],
    /// Taretin namlu yonu (birim).
    pub dir: [f64; 3],
    pub eye: [f64; 3],
    /// Oyuncunun bakis yonu (birim).
    pub look: [f64; 3],
    /// Binilen aracin can, azami can, broken (enkaz) durumu ve dunya konumu.
    pub health: f32,
    pub max_health: f32,
    pub broken: bool,
    pub vehicle_pos: [f64; 3],
    pub is_aircraft: bool,
    pub altitude: f32,
    pub fuel_ratio: f32,
    pub is_drone: bool,
    /// Helikopter askı kilidi (H) açık.
    pub hover_locked: bool,
    /// Silahsız kamera dronu (sağ tık / Shift: araca dön).
    pub camera_drone: bool,
    /// Araç envanterinde creative ammo box var (yalnız sunucu).
    pub vehicle_creative_box: bool,
    /// Seçili silahın mermisinden araç envanterindeki adet (yalnız sunucu).
    pub vehicle_ammo_count: u16,
    /// Gece görüşü / termal ve radar aviyonikleri kapalı (JU-87).
    pub no_avionics: bool,
}

const EMPTY_FEED: VehicleFeed = VehicleFeed {
    stamp_ms: 0, uuid: 0, vehicle: 0, weapon: 0, weapon_idx: 0, weapon_count: 0, ammo_idx: 0, turret_idx: 0,
    smoke_origin: [0.0; 3], hull_yaw: 0.0, armed_seat: false, seat: 0, seat_count: 0, armed_mask: 0,
    muzzle: [0.0; 3], dir: [0.0; 3], eye: [0.0; 3], look: [0.0; 3],
    health: 0.0, max_health: 0.0, broken: false, vehicle_pos: [0.0; 3],
    is_aircraft: false, altitude: 0.0, fuel_ratio: 1.0, is_drone: false, hover_locked: false, camera_drone: false,
    vehicle_creative_box: false, vehicle_ammo_count: 0, no_avionics: false,
};

type Map<K, V> = Mutex<Option<std::collections::HashMap<K, V>>>;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn fresh(f: &VehicleFeed, now: u64) -> bool {
    f.stamp_ms != 0 && now.saturating_sub(f.stamp_ms) <= FEED_TTL_MS
}

// --- Sunucu: oyuncu (UUID) başına araç beslemesi. Sürüş tick'i yazar, API okur ve binicisine `sbw:vfeed` yollar.
// İnince kayıt kalır (stamp 0): `last_vehicle` mermi/füze kendi aracını vurmasın diye son aracı verir.
static FEEDS: Map<u128, VehicleFeed> = Mutex::new(None);

pub fn set_feed(mut feed: VehicleFeed) {
    feed.stamp_ms = now_ms();
    FEEDS.lock().unwrap().get_or_insert_with(Default::default).insert(feed.uuid, feed);
}

/// Biniş bitti: besleme etkin değil (araç kimliği `last_vehicle` için kalır).
pub fn clear_feed(uuid: u128) {
    if let Some(f) = FEEDS.lock().unwrap().as_mut().and_then(|m| m.get_mut(&uuid)) {
        f.stamp_ms = 0;
    }
}

/// Oyuncunun etkin (taze) beslemesi; yoksa None. Yalnız sunucu.
pub fn feed_for(uuid: u128) -> Option<VehicleFeed> {
    let now = now_ms();
    FEEDS.lock().unwrap().as_ref()?.get(&uuid).copied().filter(|f| fresh(f, now))
}

/// Tüm etkin beslemeler (sunucu).
pub fn feeds() -> Vec<VehicleFeed> {
    let now = now_ms();
    FEEDS.lock().unwrap().as_ref().map_or_else(Vec::new, |m| m.values().copied().filter(|f| fresh(f, now)).collect())
}

/// Oyuncunun son bindiği aracın mob kimliği (0 = yok). Yalnız sunucu.
pub fn last_vehicle(uuid: u128) -> u32 {
    FEEDS.lock().unwrap().as_ref().and_then(|m| m.get(&uuid)).map_or(0, |f| f.vehicle)
}

// --- İstemci (pencere): sunucudan gelen kendi beslemesi + oyuncu adı.
static CLIENT_FEED: Mutex<VehicleFeed> = Mutex::new(EMPTY_FEED);
static CLIENT_NAME: Mutex<String> = Mutex::new(String::new());

pub fn set_client_feed(mut feed: VehicleFeed) {
    feed.stamp_ms = now_ms();
    *CLIENT_FEED.lock().unwrap() = feed;
}

/// İstemcinin etkin (taze) beslemesi; yoksa None. Yalnız pencere.
pub fn feed() -> Option<VehicleFeed> {
    let f = *CLIENT_FEED.lock().unwrap();
    fresh(&f, now_ms()).then_some(f)
}

/// İstemcinin son bindiği aracın kimliği.
pub fn feed_vehicle() -> u32 {
    CLIENT_FEED.lock().unwrap().vehicle
}

pub fn set_player_name(name: &str) {
    let mut n = CLIENT_NAME.lock().unwrap();
    if *n != name {
        name.clone_into(&mut n);
    }
}

pub fn player_name() -> String {
    CLIENT_NAME.lock().unwrap().clone()
}

/// Araç girdisi (`sbw:vinput`). Duman/askı kilidi kenar olayları sayaçla.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VehicleInput {
    pub fire: bool,
    pub aim: bool,
    pub lock: bool,
    pub seat: u8,
    pub weapon: u8,
    pub ammo: [u8; 8],
    pub vision: u8,
    pub smoke_n: u8,
    pub hover_n: u8,
}

impl VehicleInput {
    pub fn ammo_for(&self, weapon_index: usize) -> usize {
        self.ammo.get(weapon_index).map_or(0, |&a| usize::from(a))
    }
}

// --- İstemci: tuşların yerel durumu (mixin `on_key`/`on_wheel` yazar, API her tick sunucuya yollar).
static CLIENT_INPUT: Mutex<VehicleInput> = Mutex::new(VehicleInput {
    fire: false, aim: false, lock: false, seat: 0, weapon: 0, ammo: [0; 8], vision: 0, smoke_n: 0, hover_n: 0,
});

pub fn client_input() -> VehicleInput {
    *CLIENT_INPUT.lock().unwrap()
}

pub fn with_client_input(f: impl FnOnce(&mut VehicleInput)) {
    f(&mut CLIENT_INPUT.lock().unwrap());
}

/// Yeni biniş: koltuk 0, seçimler sıfır (sayaçlar korunur).
pub fn reset_client_selection() {
    with_client_input(|i| {
        i.seat = 0;
        i.weapon = 0;
        i.ammo = [0; 8];
    });
}

// --- Sunucu: oyuncu başına son girdi + işlenmiş kenar sayaçları (duman, askı).
static INPUTS: Map<u128, (VehicleInput, u8, u8)> = Mutex::new(None);

pub fn set_input(uuid: u128, input: VehicleInput) {
    let mut g = INPUTS.lock().unwrap();
    let e = g.get_or_insert_with(Default::default).entry(uuid).or_insert((input, input.smoke_n, input.hover_n));
    e.0 = input;
}

/// Oyuncunun son girdisi (sunucu); paket gelmediyse boş.
pub fn input(uuid: u128) -> VehicleInput {
    INPUTS.lock().unwrap().as_ref().and_then(|m| m.get(&uuid)).map_or_else(VehicleInput::default, |e| e.0)
}

/// Sunucu: biniş/inişte koltuk ve ateş sıfırlanır (istemcinin sıradaki paketi de sıfırdır).
pub fn reset_input(uuid: u128) {
    if let Some(e) = INPUTS.lock().unwrap().as_mut().and_then(|m| m.get_mut(&uuid)) {
        e.0 = VehicleInput { smoke_n: e.0.smoke_n, hover_n: e.0.hover_n, vision: e.0.vision, ..VehicleInput::default() };
    }
}

fn take_edge(uuid: u128, pick: fn(&mut (VehicleInput, u8, u8)) -> (u8, &mut u8)) -> bool {
    let mut g = INPUTS.lock().unwrap();
    let Some(e) = g.as_mut().and_then(|m| m.get_mut(&uuid)) else { return false };
    let (now, seen) = pick(e);
    let fired = now != *seen;
    *seen = now;
    fired
}

/// V: duman isteği (tek seferlik).
pub fn take_smoke(uuid: u128) -> bool {
    take_edge(uuid, |e| (e.0.smoke_n, &mut e.1))
}

/// H: helikopter askı kilidi değiştir isteği (tek seferlik).
pub fn take_hover(uuid: u128) -> bool {
    take_edge(uuid, |e| (e.0.hover_n, &mut e.2))
}

// --- Sunucu: kamera dronu istekleri (API ateşte yazar, sürüş tick'i okur).
static CAMERA_REQUESTS: Map<u128, ()> = Mutex::new(None);
static MENU_REQUESTS: Mutex<Vec<(u128, u64)>> = Mutex::new(Vec::new());

/// Sunucu: oyuncu `G` tuşuyla araç envanteri istedi (`sbw:vmenu`).
pub fn queue_vehicle_menu(uuid: u128) {
    let mut g = MENU_REQUESTS.lock().unwrap();
    if g.len() < 32 && !g.iter().any(|(u, _)| *u == uuid) {
        g.push((uuid, PASS.load(Ordering::Relaxed)));
    }
}

pub fn queue_camera_drone(uuid: u128) {
    CAMERA_REQUESTS.lock().unwrap().get_or_insert_with(Default::default).insert(uuid, ());
}

pub fn take_camera_drone(uuid: u128) -> bool {
    CAMERA_REQUESTS.lock().unwrap().as_mut().is_some_and(|m| m.remove(&uuid).is_some())
}

// --- İstemci: kamera dronundan dönünce önceki koltuk (araç id, koltuk, zaman).
static CLIENT_LAST_SEAT: Mutex<Option<(u32, u8, std::time::Instant)>> = Mutex::new(None);

pub fn remember_client_seat(vehicle: u32, seat: u8) {
    *CLIENT_LAST_SEAT.lock().unwrap() = Some((vehicle, seat, std::time::Instant::now()));
}

/// Aynı araca 60 sn içinde yeniden binildiyse son koltuk.
pub fn restore_client_seat(vehicle: u32) -> Option<u8> {
    CLIENT_LAST_SEAT
        .lock()
        .unwrap()
        .filter(|&(v, _, at)| v == vehicle && at.elapsed().as_secs() < 60)
        .map(|(_, s, _)| s)
}

// --- Sunucu: ışık dronu blokları (boyut, konum, yak/söndür); mixin seviye tick'i uygular.
static LIGHT_REQUESTS: Mutex<Vec<(String, [i32; 3], bool)>> = Mutex::new(Vec::new());

/// Yanan ışık blokları (boyut, konum): kapanışta söndürülür (`sbw_lights_off`).
static LIT: Mutex<Vec<(String, [i32; 3])>> = Mutex::new(Vec::new());

impl Game<'_> {
    /// Sunucu kapanırken: bu boyuttaki yanan ışık bloklarını söndür (diğer boyutlar o an yüklü değilse kalır).
    pub(super) fn sbw_lights_off(&mut self) {
        let dim = self.dim.id().to_owned();
        let cells: Vec<[i32; 3]> = {
            let mut g = LIT.lock().unwrap();
            let mine = g.iter().filter(|(d, _)| *d == dim).map(|(_, p)| *p).collect();
            g.retain(|(d, _)| *d != dim);
            mine
        };
        let Some(air) = self.pack.assets.registry.default_state("minecraft:air") else { return };
        for pos in cells {
            if self.native_block(pos).as_str() == "minecraft:light" {
                let _ = self.native_set_block(&dim, pos, air, 3);
            }
        }
    }
}

pub fn queue_light(dimension: &str, pos: [i32; 3], on: bool) {
    let mut g = LIGHT_REQUESTS.lock().unwrap();
    if g.len() < 1024 {
        g.push((dimension.to_owned(), pos, on));
    }
}

/// Modun ayarlanabilir tuşları (Ayarlar > Modlar > sbw): ad, etiket, varsayılan. Kod varsayılan adlarla yazılır;
/// basılan tuş `canonical_key` ile varsayılana çevrilir.
pub const MOD_KEYS: [(&str, &str, &str); 13] = [
    ("vehicle_inventory", "Arac envanteri", "key.keyboard.g"),
    ("hover_lock", "Helikopter aski kilidi", "key.keyboard.h"),
    ("vision", "Termal / gece gorusu", "key.keyboard.k"),
    ("secret_support", "Termal gozluk: gizli destek", "key.keyboard.right.bracket"),
    ("next_ammo", "Sonraki mermi / dron turu", "key.keyboard.n"),
    ("smoke", "Arac dumani / flare", "key.keyboard.v"),
    ("manual_lock", "Manuel kilit (basili tut)", "key.keyboard.x"),
    ("reload", "Silah: sarjor degistir", "key.keyboard.r"),
    ("fire_mode", "Silah: atis modu", "key.keyboard.v"),
    ("attachments", "Silah: taki menusu", "key.keyboard.b"),
    ("attachment_prev", "Taki menusu: onceki", "key.keyboard.z"),
    ("attachment_apply", "Taki menusu: degistir", "key.keyboard.c"),
    ("underbarrel", "Silah alti eklenti", "key.mouse.middle"),
];

impl Game<'_> {
    /// İstemci: basılan tuşun kanonik (varsayılan) adı; bkz. api `canonical_key`.
    pub(super) fn sbw_canonical_key(&self, key: &str) -> String {
        for &(name, _, default) in MOD_KEYS.iter() {
            if self.native_mod_key("sbw", name, default) == key {
                return default.to_owned();
            }
        }
        if MOD_KEYS.iter().any(|&(_, _, d)| d == key) {
            return String::new();
        }
        key.to_owned()
    }
}

/// Oyuncu çıktı: girdisi, beslemesi, kamera dronu ve dron bağı unutulur.
pub fn forget_player(uuid: u128) {
    if let Some(m) = INPUTS.lock().unwrap().as_mut() {
        m.remove(&uuid);
    }
    if let Some(m) = FEEDS.lock().unwrap().as_mut() {
        m.remove(&uuid);
    }
    if let Some(m) = LINKED_DRONE.lock().unwrap().as_mut() {
        m.remove(&uuid);
    }
    if let Some(m) = CAMERA_REQUESTS.lock().unwrap().as_mut() {
        m.remove(&uuid);
    }
    super::sbw_car_drive::forget_player(uuid);
}

/// Taret sayısı üst sınırı (`VehicleView`).
pub const MAX_TURRETS: usize = 4;

/// Binilen aracın görsel durumu. Sürüş sunucu tarafı araç kopyasına yazar; istemci kopyası `scratch`
/// alanlarını almaz, çizim buradan okur.
#[derive(Clone, Copy, Debug, Default)]
pub struct VehicleView {
    /// Taret başına [yaw (ebeveyne göre), pitch] (derece).
    pub turrets: [[f32; 2]; MAX_TURRETS],
    /// Tekerlek açısı (derece), direksiyon (-1..1), hız (blok/tick).
    pub wheel: f32,
    pub steer: f32,
    pub speed: f32,
    /// Sol/sağ palet katetme açısı (derece).
    pub tracks: [f32; 2],
    /// Tekne/helikopter dönüş yatışı, eğimi ve pervane/rotor açıları (derece).
    pub roll_deg: f32,
    pub pitch_deg: f32,
    pub prop_deg: f32,
    pub main_rotor_deg: f32,
    pub tail_rotor_deg: f32,
}

// --- Sunucu: araç id -> son sürüş görseli (+ yazım zamanı, atış sayacı, atan taret).
static SERVER_VIEWS: Map<u32, (VehicleView, u64, u8, u8)> = Mutex::new(None);

/// Sunucu: aracın son görsel durumu (sürüş tick'i okur: pervane/palet açısı birikir).
pub fn server_view(id: u32) -> VehicleView {
    SERVER_VIEWS.lock().unwrap().as_ref().and_then(|m| m.get(&id)).map_or_else(VehicleView::default, |e| e.0)
}

pub fn set_server_view(id: u32, view: VehicleView) {
    let mut g = SERVER_VIEWS.lock().unwrap();
    let e = g.get_or_insert_with(Default::default).entry(id).or_insert((view, 0, 0, 0));
    e.0 = view;
    e.1 = now_ms();
}

/// Sunucu: araç silahı ateşlendi (istemcide namlu tepmesi; `sbw:vstate` sayacı).
pub fn mark_turret_shot(id: u32, turret: u8) {
    let mut g = SERVER_VIEWS.lock().unwrap();
    let e = g.get_or_insert_with(Default::default).entry(id).or_insert((VehicleView::default(), 0, 0, 0));
    e.2 = e.2.wrapping_add(1);
    e.3 = turret;
}

/// Bir aracın yayınlanacak görsel durumu.
#[derive(Clone, Copy, Debug, Default)]
pub struct VehicleState {
    pub id: u32,
    pub pos: [f64; 3],
    pub view: VehicleView,
    pub broken: bool,
    pub shots: u8,
    pub shot_turret: u8,
}

/// Sunucu: `id` için yayın durumu. `turrets` = mob verisindeki taret açıları (sürülmeyen araç).
/// Görsel 300 ms'den eskiyse araç durmuş sayılır (hız/direksiyon 0). `fresh_only`: yalnız son 300 ms'de sürülenler.
pub fn vehicle_state(id: u32, pos: [f64; 3], turrets: [[f32; 2]; MAX_TURRETS], fresh_only: bool) -> Option<VehicleState> {
    let e = SERVER_VIEWS.lock().unwrap().as_ref().and_then(|m| m.get(&id)).copied();
    let fresh = e.is_some_and(|e| now_ms().saturating_sub(e.1) <= 300);
    if fresh_only && !fresh {
        return None;
    }
    let (mut view, shots, shot_turret) = e.map_or((VehicleView::default(), 0, 0), |e| (e.0, e.2, e.3));
    if !fresh {
        view.speed = 0.0;
        view.steer = 0.0;
    }
    view.turrets = turrets;
    Some(VehicleState { id, pos, view, broken: is_broken(id), shots, shot_turret })
}

static VSTATES: Mutex<Vec<(String, Vec<VehicleState>)>> = Mutex::new(Vec::new());

/// Sunucu (mixin seviye tick'i): bu boyutun yayın listesi; API aynı tick'in `level_tick_post`'unda alır.
pub fn publish_vstates(dimension: &str, states: Vec<VehicleState>) {
    let mut g = VSTATES.lock().unwrap();
    g.retain(|(d, _)| d != dimension);
    if !states.is_empty() {
        g.push((dimension.to_owned(), states));
    }
}

pub fn take_vstates(dimension: &str) -> Vec<VehicleState> {
    let mut g = VSTATES.lock().unwrap();
    g.iter().position(|(d, _)| d == dimension).map_or_else(Vec::new, |i| g.swap_remove(i).1)
}

static FORGOTTEN_VEHICLES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Sunucu: yok olan araçların kimliklerini API tarafına bildirir (heat/warn/sensor temizliği).
pub fn take_forgotten_vehicles() -> Vec<u32> {
    std::mem::take(&mut *FORGOTTEN_VEHICLES.lock().unwrap())
}

/// İstemci: dünyadan çıkışta veya boyut değişiminde araç görsel/besleme önbelleklerini sıfırlar (G8).
pub fn clear_client_state() {
    *CLIENT_FEED.lock().unwrap() = EMPTY_FEED;
    *CLIENT_INPUT.lock().unwrap() = VehicleInput {
        fire: false, aim: false, lock: false, seat: u8::MAX, weapon: 0, ammo: [0; 8], vision: 0, smoke_n: 0, hover_n: 0,
    };
    *CLIENT_LAST_SEAT.lock().unwrap() = None;
    if let Some(m) = CLIENT_VIEWS.lock().unwrap().as_mut() {
        m.clear();
    }
}

/// Sunucu: araç yok oldu.
pub fn forget_vehicle(id: u32) {
    if let Some(m) = SERVER_VIEWS.lock().unwrap().as_mut() {
        m.remove(&id);
    }
    if let Some(s) = BROKEN_VEHICLES.lock().unwrap().as_mut() {
        s.remove(&id);
    }
    super::sbw_car_drive::forget_vehicle(id);
    FORGOTTEN_VEHICLES.lock().unwrap().push(id);
}

// --- İstemci: sunucudan gelen araç görselleri (önceki, şimdiki, varış), ara değerlenir.
struct ClientView {
    prev: VehicleView,
    cur: VehicleView,
    at: std::time::Instant,
    broken: bool,
    shots: u8,
    shot_at: Option<std::time::Instant>,
    shot_turret: u8,
}

static CLIENT_VIEWS: Map<u32, ClientView> = Mutex::new(None);
/// Ara değerleme süresi (s): durum her tick (50 ms) gelir.
const VIEW_LERP_S: f32 = 0.05;

pub fn apply_client_vstates(states: &[VehicleState]) {
    let now = std::time::Instant::now();
    let mut g = CLIENT_VIEWS.lock().unwrap();
    let m = g.get_or_insert_with(Default::default);
    if m.len() > 4096 {
        m.clear();
    }
    for s in states {
        match m.get_mut(&s.id) {
            Some(c) => {
                c.prev = lerp_view(&c.prev, &c.cur, (c.at.elapsed().as_secs_f32() / VIEW_LERP_S).min(1.0));
                c.cur = s.view;
                c.at = now;
                c.broken = s.broken;
                if c.shots != s.shots {
                    c.shots = s.shots;
                    c.shot_at = Some(now);
                    c.shot_turret = s.shot_turret;
                }
            }
            None => {
                m.insert(s.id, ClientView {
                    prev: s.view, cur: s.view, at: now, broken: s.broken, shots: s.shots, shot_at: None, shot_turret: s.shot_turret,
                });
            }
        }
    }
}

fn wrap_lerp(a: f32, b: f32, t: f32) -> f32 {
    a + ((b - a + 540.0).rem_euclid(360.0) - 180.0) * t
}

fn lerp_view(a: &VehicleView, b: &VehicleView, t: f32) -> VehicleView {
    let lin = |x: f32, y: f32| x + (y - x) * t;
    let mut turrets = b.turrets;
    for (o, (x, y)) in turrets.iter_mut().zip(a.turrets.iter().zip(b.turrets.iter())) {
        *o = [wrap_lerp(x[0], y[0], t), lin(x[1], y[1])];
    }
    VehicleView {
        turrets,
        wheel: wrap_lerp(a.wheel, b.wheel, t),
        steer: lin(a.steer, b.steer),
        speed: lin(a.speed, b.speed),
        tracks: [wrap_lerp(a.tracks[0], b.tracks[0], t), wrap_lerp(a.tracks[1], b.tracks[1], t)],
        roll_deg: lin(a.roll_deg, b.roll_deg),
        pitch_deg: lin(a.pitch_deg, b.pitch_deg),
        prop_deg: wrap_lerp(a.prop_deg, b.prop_deg, t),
        main_rotor_deg: wrap_lerp(a.main_rotor_deg, b.main_rotor_deg, t),
        tail_rotor_deg: wrap_lerp(a.tail_rotor_deg, b.tail_rotor_deg, t),
    }
}

/// İstemci: aracın çizim durumu (ara değerlenmiş); bilinmiyorsa varsayılan.
pub fn client_view(id: u32) -> VehicleView {
    CLIENT_VIEWS.lock().unwrap().as_ref().and_then(|m| m.get(&id)).map_or_else(VehicleView::default, |c| {
        lerp_view(&c.prev, &c.cur, (c.at.elapsed().as_secs_f32() / VIEW_LERP_S).min(1.0))
    })
}

/// İstemci: araç enkaz (broken) mu.
pub fn client_broken(id: u32) -> bool {
    CLIENT_VIEWS.lock().unwrap().as_ref().and_then(|m| m.get(&id)).is_some_and(|c| c.broken)
}

/// İstemci: son taret atışından beri geçen saniye ve atan taret.
pub fn client_shot(id: u32) -> Option<(f32, usize)> {
    let g = CLIENT_VIEWS.lock().unwrap();
    let c = g.as_ref()?.get(&id)?;
    Some((c.shot_at?.elapsed().as_secs_f32(), usize::from(c.shot_turret)))
}

/// Blok adı -> (sertlik, oklude/cam, taş sesi, metal/bakır/netherit sesi); `sbw_init_pierce` doldurur.
static PIERCE: OnceLock<std::collections::HashMap<String, (f32, bool, bool, bool)>> = OnceLock::new();
/// AP/APFSDS delme bilgisi. `None`: tablo henüz yok ya da blok bilinmiyor.
pub fn block_pierce(name: &str) -> Option<(f32, bool, bool, bool)> {
    PIERCE.get()?.get(name).copied()
}

// Broken (enkaz) araç durumu: ana canı bitince önce broken state'e geçer (%10 enkaz canı);
// hareket edemez, ateş edemez, duman/alev çıkarır; enkaz canı da bitince küçük patlama + dumanla yok olur.
static BROKEN_VEHICLES: Mutex<Option<std::collections::HashSet<u32>>> = Mutex::new(None);
static BROKEN_POSITIONS: Mutex<Vec<(String, [f64; 3])>> = Mutex::new(Vec::new());
static WRECK_BLASTS: Mutex<Vec<(String, [f64; 3])>> = Mutex::new(Vec::new());

pub fn is_broken(id: u32) -> bool {
    BROKEN_VEHICLES.lock().unwrap().as_ref().is_some_and(|s| s.contains(&id))
}

pub fn set_broken(id: u32, broken: bool) {
    let mut g = BROKEN_VEHICLES.lock().unwrap();
    let set = g.get_or_insert_with(std::collections::HashSet::new);
    if broken {
        set.insert(id);
    } else {
        set.remove(&id);
    }
}

pub fn update_broken_positions(dimension: &str, positions: Vec<[f64; 3]>) {
    let mut g = BROKEN_POSITIONS.lock().unwrap();
    g.retain(|(d, _)| d != dimension);
    for p in positions {
        g.push((dimension.to_owned(), p));
    }
}

pub fn broken_positions(dimension: &str) -> Vec<[f64; 3]> {
    BROKEN_POSITIONS
        .lock()
        .unwrap()
        .iter()
        .filter(|(d, _)| d == dimension)
        .map(|(_, p)| *p)
        .collect()
}

pub fn push_wreck_blast(dimension: &str, pos: [f64; 3]) {
    WRECK_BLASTS.lock().unwrap().push((dimension.to_owned(), pos));
}

pub fn take_wreck_blasts(dimension: &str) -> Vec<[f64; 3]> {
    let mut g = WRECK_BLASTS.lock().unwrap();
    let mut out = Vec::new();
    let mut i = 0;
    while i < g.len() {
        if g[i].0 == dimension {
            out.push(g.remove(i).1);
        } else {
            i += 1;
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct RepairRequest {
    pub dimension: String,
    pub center: [f64; 3],
    pub radius: f64,
    pub amount: f32,
    pub crowbar: bool,
}

static REPAIR_REQUESTS: Mutex<Vec<RepairRequest>> = Mutex::new(Vec::new());
static HEAL_REQUESTS: Mutex<Vec<(u128, f32)>> = Mutex::new(Vec::new());
static VEHICLE_CONSUME: Mutex<Vec<(u32, String, u32)>> = Mutex::new(Vec::new());

pub fn queue_vehicle_consume(vehicle_id: u32, item: &str, count: u32) {
    if count == 0 || item.is_empty() {
        return;
    }
    let mut g = VEHICLE_CONSUME.lock().unwrap();
    if g.len() < 128 {
        g.push((vehicle_id, item.to_owned(), count));
    }
}

fn take_vehicle_consumes() -> Vec<(u32, String, u32)> {
    std::mem::take(&mut *VEHICLE_CONSUME.lock().unwrap())
}

pub fn queue_repair(dimension: &str, center: [f64; 3], radius: f64, amount: f32, crowbar: bool) {
    let mut g = REPAIR_REQUESTS.lock().unwrap();
    if g.len() < 64 {
        g.push(RepairRequest { dimension: dimension.to_owned(), center, radius, amount, crowbar });
    }
}

fn take_repairs(dimension: &str) -> Vec<RepairRequest> {
    let mut g = REPAIR_REQUESTS.lock().unwrap();
    let mut out = Vec::new();
    let mut i = 0;
    while i < g.len() {
        if g[i].dimension == dimension {
            out.push(g.remove(i));
        } else {
            i += 1;
        }
    }
    out
}

pub fn queue_heal_player(uuid: u128, amount: f32) {
    let mut g = HEAL_REQUESTS.lock().unwrap();
    if g.len() < 64 {
        g.push((uuid, amount));
    }
}

fn take_heals() -> Vec<(u128, f32)> {
    std::mem::take(&mut *HEAL_REQUESTS.lock().unwrap())
}

// FPV Dron kumanda bağlantısı (sunucu): oyuncu -> eşlenen dron ID + uzaktan geçiş isteği.
static LINKED_DRONE: Map<u128, (u32, bool)> = Mutex::new(None);

pub fn linked_drone(uuid: u128) -> u32 {
    LINKED_DRONE.lock().unwrap().as_ref().and_then(|m| m.get(&uuid)).map_or(0, |e| e.0)
}

pub fn set_linked_drone(uuid: u128, id: u32) {
    LINKED_DRONE.lock().unwrap().get_or_insert_with(Default::default).entry(uuid).or_default().0 = id;
}

pub fn request_drone_toggle(uuid: u128) {
    if let Some(e) = LINKED_DRONE.lock().unwrap().as_mut().and_then(|m| m.get_mut(&uuid)) {
        e.1 = true;
    }
}

pub fn take_drone_toggle(uuid: u128) -> bool {
    LINKED_DRONE.lock().unwrap().as_mut().and_then(|m| m.get_mut(&uuid)).is_some_and(|e| std::mem::take(&mut e.1))
}

/// API'den sunucuya iletilen tek seferlik blok aksiyonları (mancınık fırlatma, konteyner açma).
#[derive(Clone, Copy, Debug)]
pub enum BlockAction {
    Catapult([i32; 3]),
    OpenContainer([i32; 3], bool),
}

static BLOCK_ACTIONS: Mutex<Vec<(String, BlockAction)>> = Mutex::new(Vec::new());

pub fn queue_block_action(dimension: &str, action: BlockAction) {
    let mut g = BLOCK_ACTIONS.lock().unwrap();
    if g.len() < 64 {
        g.push((dimension.to_owned(), action));
    }
}

fn take_block_actions(dimension: &str) -> Vec<BlockAction> {
    let mut g = BLOCK_ACTIONS.lock().unwrap();
    let mut mine = Vec::new();
    let mut keep = Vec::new();
    for (d, a) in g.drain(..) {
        if d == dimension {
            mine.push(a);
        } else {
            keep.push((d, a));
        }
    }
    *g = keep;
    mine
}

// ============================================================================
// 3 Modlu Radar İstasyonu (`sbw:radar`): sunucu tarama ve Kaska Bağlan durumu.
// ============================================================================
pub const RADAR_MODE_RANGE: u8 = 0;   // 1000 blok, 3 sn (60 tick), tüm yüzey/uçan canlılar
pub const RADAR_MODE_SPEED: u8 = 1;   // 500 blok, anlık (1 tick), tüm yüzey/uçan canlılar
pub const RADAR_MODE_TRIGGER: u8 = 2; // 3000 blok, 10 tick, yalnız sbw:* araç ve dronlar

#[derive(Clone, Debug)]
pub struct RadarTarget {
    pub entity_id: u32,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub player: Option<u128>,
    pub is_vehicle: bool,
    pub airborne: bool,
}

#[derive(Clone, Debug)]
pub struct RadarLink {
    pub dimension: String,
    pub pos: [i32; 3],
    pub mode: u8,
    pub last_scan: u64,
    pub targets: Vec<RadarTarget>,
}

static RADAR_MODES: Map<(String, [i32; 3]), u8> = Mutex::new(None);
static RADAR_LINKS: Map<u128, RadarLink> = Mutex::new(None);
static RADAR_BLOCKS: Map<(String, [i32; 3]), std::time::Instant> = Mutex::new(None);

pub fn touch_radar_block(dimension: &str, pos: [i32; 3]) {
    let now = std::time::Instant::now();
    let mut g = RADAR_BLOCKS.lock().unwrap();
    let map = g.get_or_insert_with(Default::default);
    map.insert((dimension.to_owned(), pos), now);
    if map.len() > 256 {
        map.retain(|_, t| now.duration_since(*t).as_secs() < 3);
    }
}

/// İstemci 3B çizici: bu boyuttaki canlı `sbw:radar` bloklarını ve aktif (kaska bağlı) olup olmadıklarını döner.
pub fn radar_render_list(dimension: &str) -> Vec<([i32; 3], bool)> {
    let now = std::time::Instant::now();
    let mut set: std::collections::HashSet<[i32; 3]> = {
        let mut g = RADAR_BLOCKS.lock().unwrap();
        if let Some(map) = g.as_mut() {
            map.retain(|_, t| now.duration_since(*t).as_secs() < 15);
            map.keys().filter(|(d, _)| d == dimension).map(|(_, p)| *p).collect()
        } else {
            std::collections::HashSet::new()
        }
    };
    let links = RADAR_LINKS.lock().unwrap();
    if let Some(m) = links.as_ref() {
        for l in m.values() {
            if l.dimension == dimension {
                set.insert(l.pos);
            }
        }
    }
    set.into_iter()
        .map(|pos| {
            let active = links
                .as_ref()
                .is_some_and(|m| m.values().any(|l| l.dimension == dimension && l.pos == pos));
            (pos, active)
        })
        .collect()
}

pub fn radar_block_mode(dimension: &str, pos: [i32; 3]) -> u8 {
    RADAR_MODES
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|m| m.get(&(dimension.to_owned(), pos)).copied())
        .unwrap_or(RADAR_MODE_RANGE)
}

pub fn set_radar_block_mode(dimension: &str, pos: [i32; 3], mode: u8) {
    let m = mode.min(RADAR_MODE_TRIGGER);
    RADAR_MODES
        .lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .insert((dimension.to_owned(), pos), m);
    if let Some(links) = RADAR_LINKS.lock().unwrap().as_mut() {
        for link in links.values_mut() {
            if link.dimension == dimension && link.pos == pos {
                link.mode = m;
                link.last_scan = 0;
            }
        }
    }
}

pub fn link_radar(uuid: u128, dimension: &str, pos: [i32; 3]) {
    let mode = radar_block_mode(dimension, pos);
    RADAR_LINKS
        .lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .insert(
            uuid,
            RadarLink {
                dimension: dimension.to_owned(),
                pos,
                mode,
                last_scan: 0,
                targets: Vec::new(),
            },
        );
}

pub fn unlink_radar(uuid: u128) {
    if let Some(links) = RADAR_LINKS.lock().unwrap().as_mut() {
        links.remove(&uuid);
    }
}

pub fn radar_link_info(uuid: u128) -> Option<RadarLink> {
    RADAR_LINKS.lock().unwrap().as_ref()?.get(&uuid).cloned()
}

static BREAK_BLOCKS_CFG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn break_blocks() -> bool {
    BREAK_BLOCKS_CFG.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_break_blocks(enabled: bool) {
    BREAK_BLOCKS_CFG.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

pub fn is_radar_discovered(uuid: u128, entity_id: u32) -> bool {
    RADAR_LINKS
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|m| m.get(&uuid))
        .is_some_and(|l| l.targets.iter().any(|t| t.entity_id == entity_id))
}

fn is_natural_terrain(name: &str) -> bool {
    const NATURAL: [&str; 20] = [
        "stone", "dirt", "deepslate", "gravel", "sand", "_ore", "grass_block", "tuff", "granite", "diorite",
        "andesite", "clay", "netherrack", "basalt", "blackstone", "calcite", "mud", "terracotta", "podzol", "mycelium",
    ];
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    NATURAL.iter().any(|&k| short == k || short.ends_with(k))
}

impl Game<'_> {
    fn sbw_underground(&self, x: f64, top_y: f64, z: f64) -> bool {
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        let y0 = top_y.floor() as i32 + 1;
        let mut solid = 0u8;
        for y in y0..(y0 + 48).min(320) {
            let blk = self.native_block([bx, y, bz]);
            if is_natural_terrain(&blk) {
                solid += 1;
                if solid >= 2 {
                    return true;
                }
            }
        }
        false
    }

    fn sbw_step_radars(&mut self, dimension: &str) {
        let now = self.world.game_time as u64;
        // Bu boyuttaki bağlı radarları topla; kırılan blokları veya boyut değiştiren oyuncuları temizle.
        let active: Vec<(u128, [i32; 3], u8, u64)> = {
            let mut guard = RADAR_LINKS.lock().unwrap();
            let Some(links) = guard.as_mut() else { return };
            // Boyut değiştiren oyuncuları kontrol et.
            let player_dims: std::collections::HashMap<u128, String> = self
                .lan
                .as_ref()
                .map(|h| {
                    h.hub
                        .guests
                        .iter()
                        .filter(|g| g.placed && g.loaded)
                        .map(|g| (g.uuid, g.dimension.clone()))
                        .collect()
                })
                .unwrap_or_default();
            links.retain(|uuid, link| {
                if let Some(pdim) = player_dims.get(uuid) {
                    if pdim != &link.dimension {
                        return false;
                    }
                }
                true
            });
            links
                .iter()
                .filter(|(_, l)| l.dimension == dimension)
                .map(|(&u, l)| (u, l.pos, l.mode, l.last_scan))
                .collect()
        };
        if active.is_empty() {
            return;
        }
        let mut dead_links: Vec<u128> = Vec::new();
        let mut updates: Vec<(u128, u8, u64, Vec<RadarTarget>)> = Vec::new();
        for (uuid, pos, mode, last_scan) in active {
            if self.native_block(pos) != "sbw:radar" {
                dead_links.push(uuid);
                continue;
            }
            let interval = match mode {
                RADAR_MODE_RANGE => 60,   // 3 sn
                RADAR_MODE_SPEED => 1,    // Anlık
                _ => 10,                  // Tetik: 0.5 sn
            };
            if last_scan != 0 && now.saturating_sub(last_scan) < interval {
                continue;
            }
            let range = match mode {
                RADAR_MODE_RANGE => 1000.0_f64,
                RADAR_MODE_SPEED => 500.0_f64,
                _ => 3000.0_f64,
            };
            let r2 = range * range;
            let cx = pos[0] as f64 + 0.5;
            let cy = pos[1] as f64 + 0.5;
            let cz = pos[2] as f64 + 0.5;
            let mut found = Vec::new();
            for m in &self.mobs {
                if m.removed || !m.alive() {
                    continue;
                }
                let is_vehicle = m.kind.id.starts_with("sbw:");
                if mode == RADAR_MODE_TRIGGER && !is_vehicle {
                    continue;
                }
                let dx = m.position.x - cx;
                let dy = m.position.y - cy;
                let dz = m.position.z - cz;
                if dx * dx + dy * dy + dz * dz > r2 {
                    continue;
                }
                let b = m.bounds();
                let min = b.min_position();
                let max = b.max_position();
                if self.sbw_underground(m.position.x, max.y, m.position.z) {
                    continue;
                }
                let airborne = self.native_block([m.position.x.floor() as i32, (min.y - 1.5).floor() as i32, m.position.z.floor() as i32]) == "minecraft:air";
                found.push(RadarTarget {
                    entity_id: m.id,
                    min: [min.x, min.y, min.z],
                    max: [max.x, max.y, max.z],
                    player: None,
                    is_vehicle,
                    airborne,
                });
                if found.len() >= 192 {
                    break;
                }
            }
            if mode != RADAR_MODE_TRIGGER {
                if let Some(host) = self.lan.as_ref() {
                    for g in &host.hub.guests {
                        if !g.placed || !g.loaded || g.dead || g.spectator() || g.dimension != dimension || g.uuid == uuid {
                            continue;
                        }
                        let dx = g.position[0] - cx;
                        let dy = g.position[1] - cy;
                        let dz = g.position[2] - cz;
                        if dx * dx + dy * dy + dz * dz > r2 {
                            continue;
                        }
                        if self.sbw_underground(g.position[0], g.position[1] + 1.8, g.position[2]) {
                            continue;
                        }
                        let airborne = self.native_block([g.position[0].floor() as i32, (g.position[1] - 1.5).floor() as i32, g.position[2].floor() as i32]) == "minecraft:air";
                        found.push(RadarTarget {
                            entity_id: g.entity_id as u32,
                            min: [g.position[0] - 0.3, g.position[1], g.position[2] - 0.3],
                            max: [g.position[0] + 0.3, g.position[1] + 1.8, g.position[2] + 0.3],
                            player: Some(g.uuid),
                            is_vehicle: false,
                            airborne,
                        });
                    }
                }
            }
            updates.push((uuid, mode, now.max(1), found));
        }
        let mut guard = RADAR_LINKS.lock().unwrap();
        if let Some(links) = guard.as_mut() {
            for u in dead_links {
                links.remove(&u);
            }
            for (u, mode, ts, targets) in updates {
                if let Some(l) = links.get_mut(&u) {
                    l.mode = mode;
                    l.last_scan = ts;
                    l.targets = targets;
                }
            }
        }
    }

    /// T3 Cevher Üretimi: Overworld'de yeni üretilen chunk'lara orijinal SBW Y aralığı, damar boyutu
    /// ve chunk başına damar sayısı ile 6 cevheri (galena, silver, scheelite + deepslate) yerleştirir.
    pub(super) fn sbw_generate_ores(&mut self, dimension: &str, chunk: [i32; 2], new: bool) {
        if !new || self.remote.is_some() || dimension != "minecraft:overworld" {
            return;
        }
        static DONE_CHUNKS: Mutex<Option<std::collections::HashSet<(i32, i32)>>> = Mutex::new(None);
        {
            let mut g = DONE_CHUNKS.lock().unwrap();
            let set = g.get_or_insert_with(Default::default);
            if set.len() > 32_768 {
                set.clear();
            }
            if !set.insert((chunk[0], chunk[1])) {
                return;
            }
        }
        struct OreSpec {
            id: &'static str,
            size: u32,
            count: u32,
            min_y: i32,
            max_y: i32,
            deepslate: bool,
        }
        const ORES: &[OreSpec] = &[
            OreSpec { id: "sbw:galena_ore", size: 6, count: 6, min_y: 1, max_y: 36, deepslate: false },
            OreSpec { id: "sbw:scheelite_ore", size: 4, count: 6, min_y: 1, max_y: 48, deepslate: false },
            OreSpec { id: "sbw:silver_ore", size: 3, count: 3, min_y: 1, max_y: 48, deepslate: false },
            OreSpec { id: "sbw:deepslate_galena_ore", size: 8, count: 8, min_y: -64, max_y: 0, deepslate: true },
            OreSpec { id: "sbw:deepslate_scheelite_ore", size: 8, count: 7, min_y: -64, max_y: 0, deepslate: true },
            OreSpec { id: "sbw:deepslate_silver_ore", size: 6, count: 6, min_y: -64, max_y: 0, deepslate: true },
        ];
        let mut rng: u64 = ((chunk[0] as i64 as u64).wrapping_mul(341873128712))
            ^ ((chunk[1] as i64 as u64).wrapping_mul(132897987541))
            ^ 0x5B4F_5245_2026_0001;
        let mut next = || -> u64 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let base_x = chunk[0] * 16;
        let base_z = chunk[1] * 16;
        for ore in ORES {
            let Some(ore_state) = self.pack.assets.registry.default_state(ore.id) else { continue };
            let span_y = (ore.max_y - ore.min_y + 1).max(1) as u64;
            for _ in 0..ore.count {
                let mut x = base_x + (next() % 16) as i32;
                let mut y = ore.min_y + (next() % span_y) as i32;
                let mut z = base_z + (next() % 16) as i32;
                for _ in 0..ore.size {
                    if x >= base_x && x < base_x + 16 && z >= base_z && z < base_z + 16 && y >= ore.min_y && y <= ore.max_y {
                        let cur = self.native_block([x, y, z]);
                        let replaceable = if ore.deepslate {
                            matches!(cur.as_str(), "minecraft:deepslate" | "minecraft:tuff")
                        } else {
                            matches!(cur.as_str(), "minecraft:stone" | "minecraft:granite" | "minecraft:diorite" | "minecraft:andesite")
                        };
                        if replaceable {
                            let _ = self.native_set_block(dimension, [x, y, z], ore_state, 2);
                        }
                    }
                    match next() % 6 {
                        0 => x += 1,
                        1 => x -= 1,
                        2 => y += 1,
                        3 => y -= 1,
                        4 => z += 1,
                        _ => z -= 1,
                    }
                }
            }
        }
    }
}
