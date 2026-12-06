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
            let blast = if e.break_blocks {
                super::native_explosions::NativeBlast::Tnt
            } else {
                super::native_explosions::NativeBlast::Keep
            };
            let _ = self.native_explode(dimension, e.center, e.radius, e.fire, blast);
        }

        // 3) Topla (hasardan SONRA: olen hedef listeye girmez).
        let entities = if queries.is_empty() { Vec::new() } else { self.sbw_collect(&queries, dimension) };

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
        let amount = r.amount;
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
        let hurt = self
            .guest_hit_by(&mut host, conn, |g| {
                // DOGRULANDI game/game_mode.rs:32 `pub(super) fn spectator(&self) -> bool`.
                if g.spectator() {
                    return false;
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
                g.combat.refuse_player_hit = false;
                g.combat.projectile_attacker = None;
                hurt
            })
            .unwrap_or(false);
        // DOGRULANMADI: as_guest donusunde konugun `health/dead` alanlarinin ayni tick'te guncellenip
        // guncellenmedigi okunmadi; olum tespiti bir tick gecikebilir.
        let killed = host.hub.guest(conn).is_some_and(|g| g.dead || g.health <= 0.0);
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
    /// 0 yok, 1 HMG, 2 TOW, 3 roket.
    pub weapon: u8,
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
}

const EMPTY_FEED: VehicleFeed = VehicleFeed {
    stamp_ms: 0, uuid: 0, vehicle: 0, weapon: 0, armed_seat: false, seat: 0, seat_count: 0, armed_mask: 0,
    muzzle: [0.0; 3], dir: [0.0; 3], eye: [0.0; 3], look: [0.0; 3],
};

static FEED: Mutex<VehicleFeed> = Mutex::new(EMPTY_FEED);
static FEED_VEHICLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static FIRE_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PLAYER_NAME: Mutex<String> = Mutex::new(String::new());

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn set_feed(mut feed: VehicleFeed, name: Option<&str>) {
    feed.stamp_ms = now_ms();
    FEED_VEHICLE.store(feed.vehicle, Ordering::Relaxed);
    if let Ok(mut f) = FEED.lock() {
        *f = feed;
    }
    if let (Some(name), Ok(mut n)) = (name, PLAYER_NAME.lock()) {
        *n = name.to_owned();
    }
}

/// Binis bitti: besleme etkin degil (arac kimligi `feed_vehicle` icin kalir).
pub fn clear_feed() {
    if let Ok(mut f) = FEED.lock() {
        f.stamp_ms = 0;
    }
    FIRE_HELD.store(false, Ordering::Relaxed);
}

/// Etkin (taze) besleme; yoksa None.
pub fn feed() -> Option<VehicleFeed> {
    let f = *FEED.lock().ok()?;
    (f.stamp_ms != 0 && now_ms().saturating_sub(f.stamp_ms) <= FEED_TTL_MS).then_some(f)
}

/// Son binilen aracin mob kimligi (mermi/fuze kendi aracini vurmasin diye).
pub fn feed_vehicle() -> u32 {
    FEED_VEHICLE.load(Ordering::Relaxed)
}

pub fn player_name() -> String {
    PLAYER_NAME.lock().map(|n| n.clone()).unwrap_or_default()
}

pub fn set_fire(held: bool) {
    FIRE_HELD.store(held, Ordering::Relaxed);
}

pub fn fire_held() -> bool {
    FIRE_HELD.load(Ordering::Relaxed)
}

/// Binilen aracın görsel durumu [taret yaw, namlu pitch, tekerlek açısı, direksiyon, hız].
/// Sürüş sunucu tarafı araç kopyasına yazar; istemci kopyası bu alanları almaz, çizim buradan okur.
static VIEW: Mutex<[f32; 5]> = Mutex::new([0.0; 5]);
pub fn set_vehicle_view(view: [f32; 5]) {
    *VIEW.lock().unwrap() = view;
}
pub fn vehicle_view() -> [f32; 5] {
    *VIEW.lock().unwrap()
}

static AIM_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Nişancı sağ tık (zoom) basılı mı; istemci yazar.
pub fn set_aim(held: bool) {
    AIM_HELD.store(held, Ordering::Relaxed);
}
pub fn aim_held() -> bool {
    AIM_HELD.load(Ordering::Relaxed)
}

static TURRET_SHOT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// Araç silahı ateşlendi (namlu tepmesi için); API yazar, çizim okur.
pub fn mark_turret_shot() {
    *TURRET_SHOT.lock().unwrap() = Some(std::time::Instant::now());
}
/// Son araç silahı atışından beri geçen saniye.
pub fn turret_shot_age() -> f32 {
    TURRET_SHOT.lock().unwrap().map_or(f32::MAX, |t| t.elapsed().as_secs_f32())
}
