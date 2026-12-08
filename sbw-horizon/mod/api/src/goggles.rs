//! Termal Gözlük (`sbw:thermal_imaging_goggles`) özel giyim slotu, yaya termal/kilit/FOV-radar
//! ve gizli destek saldırı (`Ü` tuşu + fare tekerleği + `N` + boş el sağ tık) sistemi.

use super::*;
use crate::engine::vehicle_weapon::{self as vw, ShellKind, WeaponKind};

pub const CH_GOGGLES: &str = "sbw:goggles";
pub const CH_GOGGLES_WEARERS: &str = "sbw:gwear";

/// Gizli destek bölümünde seçilebilen tüm füze, bomba, topçu ve dron silahları.
pub const SUPPORT_WEAPONS: &[u8] = &[
    vw::W_TOW,
    vw::W_LOCK_AGM65,
    vw::W_LOCK_FIM92,
    vw::W_ROCKET,
    vw::W_MLRS,
    vw::W_BOMB_MK82,
    vw::W_BOMB_MK84,
    vw::W_BOMB_CATASTROPHIC,
    vw::W_MORTAR_SHELL,
    vw::W_SWARM_DRONE,
];

/// İstemci -> Sunucu paket komutları (`CH_GOGGLES`).
pub const CMD_SET_VISION: u8 = 1;
pub const CMD_UNEQUIP: u8 = 2;
pub const CMD_TOGGLE_SECRET: u8 = 3;
pub const CMD_SCROLL_WEAPON: u8 = 4;
pub const CMD_NEXT_AMMO: u8 = 5;
pub const CMD_SET_LOCK: u8 = 6;
pub const CMD_FIRE_SUPPORT: u8 = 7;

/// Survival destek kredisi: 10 dakikada (12000 tick) en çok 3 çağrı.
pub const CREDIT_MAX: u8 = 3;
pub const CREDIT_WINDOW_TICKS: u64 = 12_000;
/// Çağrılan desteğin varış süresi: 15–20 sn (300–400 tick).
pub const STRIKE_DELAY_MIN: u64 = 300;
pub const STRIKE_DELAY_SPAN: u64 = 101;
/// Katastrofik Bomba varış süresi: 30 sn (600 tick).
pub const STRIKE_DELAY_CATASTROPHIC: u64 = 600;
/// Creative modda `credits_left` özel değeri (sınırsız).
pub const CREDITS_UNLIMITED: u8 = 255;

pub struct PendingStrike {
    pub dimension: String,
    pub owner: u128,
    pub owner_eid: u64,
    pub wid: u8,
    pub ammo_idx: usize,
    pub rng_seed: u64,
    pub target: [f64; 3],
    pub target_eid: Option<u32>,
    pub eye: [f64; 3],
    pub look: [f64; 3],
    pub deliver_at: u64,
}

#[derive(Default, Clone)]
pub struct LookedEntityInfo {
    pub name: String,
    pub health: f32,
    pub max_health: f32,
    pub armor: f32,
    pub armor_tier: u8,
}

pub struct GogglesState {
    pub equipped: bool,
    /// 0 = kapalı, 1 = FLIR termal, 2 = NVG gece görüşü.
    pub vision: u8,
    pub secret_open: bool,
    pub weapon_idx: usize,
    pub ammo_idx: usize,
    pub lock_down: bool,
    pub was_lock: bool,
    pub ready_at: u64,
    pub rng: Rng,
    /// Survival kredi kullanım zamanları (son 10 dakika içinde en fazla 3).
    pub credit_used_at: Vec<u64>,
    /// Varış bekleyen (15-20 sn) destek saldırıları.
    pub pending_strikes: Vec<PendingStrike>,
}

impl Default for GogglesState {
    fn default() -> Self {
        Self {
            equipped: false,
            vision: 0,
            secret_open: false,
            weapon_idx: 0,
            ammo_idx: 0,
            lock_down: false,
            was_lock: false,
            ready_at: 0,
            rng: Rng::new(0x6066_1E55),
            credit_used_at: Vec::new(),
            pending_strikes: Vec::new(),
        }
    }
}

#[derive(Default, Clone)]
pub struct ClientGoggles {
    pub equipped: bool,
    pub secret_open: bool,
    pub weapon_idx: u8,
    pub ammo_idx: u8,
    pub cooldown_pct: u8,
    pub credits_left: u8,
    pub next_credit_secs: u16,
    pub incoming_wid: u8,
    pub incoming_tenths: u16,
    pub incoming_count: u8,
    pub lock: Option<ManualLockState>,
    pub looked: Option<LookedEntityInfo>,
}

pub fn encode_goggles_state(
    gs: &GogglesState,
    now: u64,
    lock: Option<ManualLockState>,
    unlimited: bool,
    looked: Option<&LookedEntityInfo>,
) -> Vec<u8> {
    let cd_pct = if gs.ready_at > now {
        let rem = (gs.ready_at - now).min(100);
        ((rem * 100) / 100).min(100) as u8
    } else {
        0
    };
    let (credits_left, next_credit_secs) = if unlimited {
        (CREDITS_UNLIMITED, 0u16)
    } else {
        let active: Vec<u64> = gs
            .credit_used_at
            .iter()
            .copied()
            .filter(|&t| now.saturating_sub(t) < CREDIT_WINDOW_TICKS)
            .collect();
        let left = CREDIT_MAX.saturating_sub(active.len() as u8);
        let next_secs = active
            .iter()
            .copied()
            .min()
            .map_or(0, |oldest| ((oldest + CREDIT_WINDOW_TICKS).saturating_sub(now) + 19) / 20)
            .min(u64::from(u16::MAX)) as u16;
        (left, next_secs)
    };
    let (incoming_wid, incoming_tenths, incoming_count) = gs
        .pending_strikes
        .iter()
        .min_by_key(|s| s.deliver_at)
        .map_or((0u8, 0u16, 0u8), |s| {
            let rem_ticks = s.deliver_at.saturating_sub(now);
            let tenths = ((rem_ticks + 1) / 2).min(u64::from(u16::MAX)) as u16;
            (s.wid, tenths, gs.pending_strikes.len().min(255) as u8)
        });
    let mut out = Vec::with_capacity(16 + if lock.is_some() { 52 } else { 0 } + if looked.is_some() { 40 } else { 0 });
    out.push(u8::from(gs.equipped));
    out.push(u8::from(gs.secret_open));
    out.push(gs.weapon_idx as u8);
    out.push(gs.ammo_idx as u8);
    out.push(cd_pct);
    out.push(credits_left);
    out.extend_from_slice(&next_credit_secs.to_le_bytes());
    out.push(incoming_wid);
    out.extend_from_slice(&incoming_tenths.to_le_bytes());
    out.push(incoming_count);
    match lock {
        Some(l) => {
            out.push(1);
            out.extend_from_slice(&l.entity_id.to_le_bytes());
            for v in [l.pos, l.vel, l.min, l.max] {
                for c in v {
                    out.extend_from_slice(&(c as f32).to_le_bytes());
                }
            }
        }
        None => out.push(0),
    }
    match looked {
        Some(t) => {
            out.push(1);
            let nb = t.name.as_bytes();
            let nlen = nb.len().min(64);
            out.push(nlen as u8);
            out.extend_from_slice(&nb[..nlen]);
            out.extend_from_slice(&t.health.to_le_bytes());
            out.extend_from_slice(&t.max_health.to_le_bytes());
            out.extend_from_slice(&t.armor.to_le_bytes());
            out.push(t.armor_tier);
        }
        None => out.push(0),
    }
    out
}

pub fn decode_goggles_state(d: &[u8]) -> Option<ClientGoggles> {
    if d.len() < 13 {
        return None;
    }
    let credits_left = d[5];
    let next_credit_secs = u16::from_le_bytes([d[6], d[7]]);
    let incoming_wid = d[8];
    let incoming_tenths = u16::from_le_bytes([d[9], d[10]]);
    let incoming_count = d[11];
    let mut o = 12;
    let has_lock = *d.get(o)?;
    o += 1;
    let lock = if has_lock == 1 {
        if d.len() < o + 4 + 12 * 4 {
            return None;
        }
        let eid = u32::from_le_bytes(d[o..o + 4].try_into().ok()?);
        o += 4;
        let mut f3 = || -> Option<[f64; 3]> {
            let a = f32::from_le_bytes(d[o..o + 4].try_into().ok()?) as f64;
            let b = f32::from_le_bytes(d[o + 4..o + 8].try_into().ok()?) as f64;
            let c = f32::from_le_bytes(d[o + 8..o + 12].try_into().ok()?) as f64;
            o += 12;
            Some([a, b, c])
        };
        Some(ManualLockState { entity_id: eid, pos: f3()?, vel: f3()?, min: f3()?, max: f3()? })
    } else {
        None
    };
    let looked = if d.get(o).copied() == Some(1) {
        o += 1;
        let nlen = usize::from(*d.get(o)?);
        o += 1;
        if d.len() < o + nlen + 13 {
            return None;
        }
        let name = String::from_utf8_lossy(&d[o..o + nlen]).into_owned();
        o += nlen;
        let health = f32::from_le_bytes(d[o..o + 4].try_into().ok()?);
        o += 4;
        let max_health = f32::from_le_bytes(d[o..o + 4].try_into().ok()?);
        o += 4;
        let armor = f32::from_le_bytes(d[o..o + 4].try_into().ok()?);
        o += 4;
        let armor_tier = d[o];
        Some(LookedEntityInfo { name, health, max_health, armor, armor_tier })
    } else {
        None
    };
    Some(ClientGoggles {
        equipped: d[0] != 0,
        secret_open: d[1] != 0,
        weapon_idx: d[2],
        ammo_idx: d[3],
        cooldown_pct: d[4],
        credits_left,
        next_credit_secs,
        incoming_wid,
        incoming_tenths,
        incoming_count,
        lock,
        looked,
    })
}

pub fn encode_wearers(list: &[([f64; 3], f32, f32)]) -> Vec<u8> {
    let n = list.len().min(64);
    let mut out = Vec::with_capacity(1 + n * 20);
    out.push(n as u8);
    for &(eye, yaw, pitch) in &list[..n] {
        for c in eye {
            out.extend_from_slice(&(c as f32).to_le_bytes());
        }
        out.extend_from_slice(&yaw.to_le_bytes());
        out.extend_from_slice(&pitch.to_le_bytes());
    }
    out
}

pub fn decode_wearers(d: &[u8]) -> Option<Vec<([f64; 3], f32, f32)>> {
    let n = usize::from(*d.first()?);
    if d.len() < 1 + n * 20 {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    let mut o = 1;
    for _ in 0..n {
        let x = f32::from_le_bytes(d[o..o + 4].try_into().ok()?) as f64;
        let y = f32::from_le_bytes(d[o + 4..o + 8].try_into().ok()?) as f64;
        let z = f32::from_le_bytes(d[o + 8..o + 12].try_into().ok()?) as f64;
        let yaw = f32::from_le_bytes(d[o + 12..o + 16].try_into().ok()?);
        let pitch = f32::from_le_bytes(d[o + 16..o + 20].try_into().ok()?);
        o += 20;
        out.push(([x, y, z], yaw, pitch));
    }
    Some(out)
}

fn pretty_entity_name(e: &wb::EntityInfo) -> String {
    if !e.display_name.is_empty() {
        return e.display_name.clone();
    }
    let raw = e.kind.split_once(':').map_or(e.kind.as_str(), |(_, n)| n);
    raw.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut cs = w.chars();
            match cs.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), cs.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn look_vec(yaw_deg: f32, pitch_deg: f32) -> Vec3 {
    let yr = f64::from(yaw_deg).to_radians();
    let pr = f64::from(pitch_deg).to_radians();
    Vec3::new(-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos())
}

impl Mod {
    /// Elde `sbw:thermal_imaging_goggles` varken sağ tık: özel gözlük yuvasına takar (kask yuvasını kaplamaz).
    pub(super) fn handle_goggles_use(&self, host: &mut dyn Host) -> bool {
        let Some(player) = host.acting_player() else { return false };
        let uuid = player.uuid;
        let already = self.goggles.lock().unwrap().get(&uuid).is_some_and(|g| g.equipped);
        if already {
            let _ = host.action_bar(uuid, Text::literal("[sbw] Termal gözlük zaten takılı (Shift+K ile çıkar)"));
            return true;
        }
        if player.game_mode != 1 && host.take_items("sbw:thermal_imaging_goggles", 1) == 0 {
            return false;
        }
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let unlimited = player.game_mode == 1;
        let pkt = {
            let mut map = self.goggles.lock().unwrap();
            let gs = map.entry(uuid).or_default();
            gs.equipped = true;
            encode_goggles_state(gs, now, None, unlimited, None)
        };
        let _ = host.net_send_to_player(uuid, CH_GOGGLES, &pkt);
        let _ = host.play_sound("minecraft:item.armor.equip_iron", player.position, 7, 1.0, 1.2);
        let _ = host.action_bar(uuid, Text::literal("[sbw] Termal Gözlük takıldı (K: Görüş, X: Kilit, Ü: Gizli Destek, Shift+K: Çıkar)"));
        true
    }

    /// İstemciden gelen `CH_GOGGLES` komutlarını işler.
    pub(super) fn handle_goggles_packet(&self, host: &mut dyn Host, sender: u128, data: &[u8]) {
        let Some(&cmd) = data.first() else { return };
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let mut fire_now = false;
        let mut unequip_now = false;
        let mut notice: Option<String> = None;
        let unlimited = host
            .server_players()
            .into_iter()
            .find(|p| p.uuid == sender)
            .is_some_and(|p| p.game_mode == 1);
        let pkt = {
            let mut map = self.goggles.lock().unwrap();
            let gs = map.entry(sender).or_default();
            if !gs.equipped {
                return;
            }
            match cmd {
                CMD_SET_VISION if data.len() >= 2 => {
                    gs.vision = data[1].min(2);
                    if gs.vision == 0 {
                        gs.secret_open = false;
                    }
                }
                CMD_UNEQUIP => {
                    gs.equipped = false;
                    gs.vision = 0;
                    gs.secret_open = false;
                    gs.lock_down = false;
                    unequip_now = true;
                }
                CMD_TOGGLE_SECRET => {
                    if gs.vision > 0 {
                        gs.secret_open = !gs.secret_open;
                        let wname = vw::weapon(SUPPORT_WEAPONS[gs.weapon_idx % SUPPORT_WEAPONS.len()])
                            .map_or("", |w| w.name);
                        notice = Some(if gs.secret_open {
                            format!("[sbw] GİZLİ DESTEK AÇIK: {wname} (Tekerlek: Silah, N: Tür, Boş El Sağ Tık: Ateş)")
                        } else {
                            "[sbw] Gizli Destek kapatıldı".to_owned()
                        });
                    }
                }
                CMD_SCROLL_WEAPON if data.len() >= 2 && gs.secret_open => {
                    let step = data[1] as i8;
                    let n = SUPPORT_WEAPONS.len() as isize;
                    gs.weapon_idx = ((gs.weapon_idx as isize + isize::from(step)).rem_euclid(n)) as usize;
                    gs.ammo_idx = 0;
                }
                CMD_NEXT_AMMO if gs.secret_open => {
                    if let Some(wd) = vw::weapon(SUPPORT_WEAPONS[gs.weapon_idx % SUPPORT_WEAPONS.len()]) {
                        gs.ammo_idx = vw::next_ammo(wd, gs.ammo_idx);
                    }
                }
                CMD_SET_LOCK if data.len() >= 2 => {
                    gs.lock_down = data[1] != 0;
                }
                CMD_FIRE_SUPPORT if gs.secret_open && gs.vision > 0 => {
                    fire_now = true;
                }
                _ => {}
            }
            let lock = self.manual_lock.lock().unwrap().get(&sender).copied();
            encode_goggles_state(gs, now, lock, unlimited, None)
        };
        if unequip_now {
            self.manual_lock.lock().unwrap().remove(&sender);
            // Gözlüğü oyuncuya geri ver (yaratıcı modda değilse).
            if let Some(p) = host.server_players().into_iter().find(|p| p.uuid == sender) {
                if p.game_mode != 1 {
                    host.give_items("sbw:thermal_imaging_goggles", 1);
                }
                let _ = host.play_sound("minecraft:item.armor.equip_iron", p.position, 7, 1.0, 0.85);
            }
            let _ = host.action_bar(sender, Text::literal("[sbw] Termal Gözlük çıkarıldı"));
        }
        if let Some(msg) = notice {
            let _ = host.action_bar(sender, Text::literal(msg));
        }
        let _ = host.net_send_to_player(sender, CH_GOGGLES, &pkt);
        if fire_now {
            self.fire_goggles_support(host, sender);
        }
    }

    /// Gizli destek saldırısı çağrısı: 15–20 sn varış süresiyle kuyruğa alır.
    /// Survival'da 10 dakikada en çok 3 kredi (1 çağrı = 1 kredi); Creative'de sınırsız.
    fn fire_goggles_support(&self, host: &mut dyn Host, uuid: u128) {
        let Some(player) = host.server_players().into_iter().find(|p| p.uuid == uuid) else { return };
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let unlimited = player.game_mode == 1;
        let eye = Vec3::new(player.position[0], player.position[1] + 1.62, player.position[2]);
        let (yaw, pitch) = self
            .client_looks
            .lock()
            .unwrap()
            .get(&uuid)
            .copied()
            .unwrap_or((player.yaw, player.pitch));
        let look = look_vec(yaw, pitch);
        let owner_eid = player.entity_id as u64;

        // Hedef nokta: X kilitli hedef varsa onun konumu, yoksa bakılan ilk katı blok (300 blok).
        let ml = self.manual_lock.lock().unwrap().get(&uuid).copied();
        let target_eid = ml.map(|m| m.entity_id);
        let target = if let Some(m) = ml {
            v3(m.pos)
        } else {
            let shooters = self.shooters.lock().unwrap().clone();
            let by_eid: HashMap<u64, [f64; 3]> = shooters.values().map(|s| (s.entity_id, s.feet)).collect();
            let world = ServerWorld {
                host: &*host,
                dimension: &player.dimension,
                owner_player: uuid,
                shooters: &by_eid,
                eyes: Default::default(),
            };
            let reach = look * 300.0;
            first_solid_block(&world, eye, reach).map_or(eye + reach, |(t, _, _)| eye + reach * t)
        };

        let (wid, delay_ticks, credits_left, pkt) = {
            let mut map = self.goggles.lock().unwrap();
            let Some(gs) = map.get_mut(&uuid) else { return };
            if !gs.equipped || !gs.secret_open || gs.vision == 0 || now < gs.ready_at {
                return;
            }
            gs.credit_used_at.retain(|&t| now.saturating_sub(t) < CREDIT_WINDOW_TICKS);
            if !unlimited && gs.credit_used_at.len() >= usize::from(CREDIT_MAX) {
                let wait_secs = gs
                    .credit_used_at
                    .iter()
                    .copied()
                    .min()
                    .map_or(0, |oldest| ((oldest + CREDIT_WINDOW_TICKS).saturating_sub(now) + 19) / 20);
                let _ = host.play_sound(SND_DRY, arr(eye), 8, 1.0, 0.9);
                let _ = host.action_bar(
                    uuid,
                    Text::literal(format!(
                        "[sbw] Destek kredisi tükendi (0/{CREDIT_MAX}) — Yenilenme: {} dk {} sn",
                        wait_secs / 60,
                        wait_secs % 60
                    )),
                );
                return;
            }
            let wid = SUPPORT_WEAPONS[gs.weapon_idx % SUPPORT_WEAPONS.len()];
            let cd = match wid {
                vw::W_BOMB_CATASTROPHIC => 100,
                vw::W_BOMB_MK84 => 60,
                vw::W_BOMB_MK82 | vw::W_MLRS => 45,
                vw::W_SWARM_DRONE => 40,
                _ => 25,
            };
            gs.ready_at = now + cd;
            if !unlimited {
                gs.credit_used_at.push(now);
            }
            let delay = if wid == vw::W_BOMB_CATASTROPHIC {
                STRIKE_DELAY_CATASTROPHIC
            } else {
                STRIKE_DELAY_MIN + (gs.rng.next_u64() % STRIKE_DELAY_SPAN)
            };
            let rng_seed = gs.rng.next_u64();
            gs.pending_strikes.push(PendingStrike {
                dimension: player.dimension.clone(),
                owner: uuid,
                owner_eid,
                wid,
                ammo_idx: gs.ammo_idx,
                rng_seed,
                target: arr(target),
                target_eid,
                eye: arr(eye),
                look: arr(look),
                deliver_at: now + delay,
            });
            let left = if unlimited {
                CREDITS_UNLIMITED
            } else {
                CREDIT_MAX.saturating_sub(gs.credit_used_at.len() as u8)
            };
            let pkt = encode_goggles_state(gs, now, ml, unlimited, None);
            (wid, delay, left, pkt)
        };
        let _ = host.net_send_to_player(uuid, CH_GOGGLES, &pkt);
        let wname = vw::weapon(wid).map_or("Destek", |w| w.name);
        let secs = delay_ticks as f32 / 20.0;
        let _ = host.play_sound("minecraft:block.note_block.pling", arr(eye), 7, 1.2, 1.4);
        let credit_note = if credits_left == CREDITS_UNLIMITED {
            "Sınırsız".to_owned()
        } else {
            format!("Kredi: {credits_left}/{CREDIT_MAX}")
        };
        let _ = host.action_bar(
            uuid,
            Text::literal(format!("[sbw] DESTEK ÇAĞRILDI: {wname} — Varış: {secs:.1} sn ({credit_note})")),
        );
    }

    /// Bekleme süresi (15–20 sn) dolan gizli destek saldırısını hedefe indirir.
    fn execute_goggles_strike(&self, host: &mut dyn Host, s: PendingStrike) {
        let Some(wdef) = vw::weapon(s.wid) else { return };
        let mut rng = Rng::new(s.rng_seed);
        let uuid = s.owner;
        let owner_eid = s.owner_eid;
        let owner_key = s.owner_eid as u32;
        let eye = v3(s.eye);
        let look = v3(s.look);
        let target_eid = s.target_eid;
        let target = target_eid
            .and_then(|tid| {
                wb::snapshot(&s.dimension).and_then(|snap| {
                    snap.entities.iter().find(|e| e.entity_id == tid).map(sensors::center)
                })
            })
            .unwrap_or_else(|| v3(s.target));

        // Gökyüzünden hedef üstüne iniş noktası (+65 blok).
        let sky = Vec3::new(target.x, target.y + 65.0, target.z);
        let down = Vec3::new(0.0, -1.0, 0.0);

        match wdef.kind {
            WeaponKind::SwarmDrone => {
                let kind = s.ammo_idx.min(wdef.ammo.len().saturating_sub(1));
                let ammo = &wdef.ammo[kind];
                if kind != sensors::DRONE_SWARM {
                    let mut sens = self.sensors.lock().unwrap();
                    let speed = f64::from(ammo.velocity).max(1.0);
                    match kind {
                        sensors::DRONE_SCOUT | sensors::DRONE_RADAR360 | sensors::DRONE_JAMMER => {
                            sens.launch_line(kind, &s.dimension, owner_key, eye + Vec3::new(0.0, 3.0, 0.0), look, speed);
                        }
                        sensors::DRONE_LIGHT => {
                            sens.launch_lights(&*host, &s.dimension, owner_key, sky, target, look, speed);
                        }
                        _ => {}
                    }
                    let _ = host.play_sound(wdef.fire_sound, arr(eye), 7, 2.5, 1.2);
                    let _ = host.action_bar(uuid, Text::literal(format!("[sbw] DESTEK: {} ulaştı!", ammo.name)));
                    return;
                }
                let params = OrdnanceParams {
                    speed: f64::from(ammo.velocity), max_speed: 2.0, accel: 0.06, gravity: 0.0, drag: 0.0,
                    turn_rate: 0.45, top_attack: false, impact_detonate: true, bounces: false, fuse_ticks: 0,
                    smoke_ticks: 0, max_life: ammo.life, explosion_damage: f64::from(ammo.explosion_damage),
                    explosion_radius: f64::from(ammo.explosion_radius), direct_damage: f64::from(ammo.damage),
                };
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                for i in 0..6 {
                    let a = (i as f64 / 6.0) * std::f64::consts::TAU;
                    let off = Vec3::new(a.cos() * 3.0, 0.0, a.sin() * 3.0);
                    let d = (target - (sky + off)).normalize();
                    self.spawn_ordnance_payload(&s.dimension, uuid, OrdnanceKind::JavelinMissile, sky + off, d, params, owner_eid, false, target_eid, PAYLOAD_SWARM_DRONE, pen);
                }
            }
            WeaponKind::WireMissile => {
                let params = OrdnanceParams {
                    speed: 3.0, max_speed: 3.2, accel: 0.05, gravity: 0.0, drag: 0.0, turn_rate: 0.30,
                    top_attack: false, impact_detonate: true, bounces: false, fuse_ticks: 0, smoke_ticks: 0,
                    max_life: 300, explosion_damage: 60.0, explosion_radius: 8.0, direct_damage: 600.0,
                };
                let pen = vw::vehicle_weapon_penetration(wdef.id, ShellKind::He, "") as u8;
                self.spawn_turret_ordnance(&s.dimension, uuid, OrdnanceKind::JavelinMissile, sky, down, params, owner_eid, false, target_eid, pen);
            }
            WeaponKind::LockMissile { air, .. } => {
                let ammo = &wdef.ammo[0];
                let kind = if air { OrdnanceKind::IglaMissile } else { OrdnanceKind::JavelinMissile };
                let params = OrdnanceParams {
                    speed: f64::from(ammo.velocity), max_speed: f64::from(ammo.velocity) * 1.4, accel: 0.08,
                    gravity: 0.0, drag: 0.0, turn_rate: 0.40, top_attack: false, impact_detonate: true, bounces: false,
                    fuse_ticks: 0, smoke_ticks: 0, max_life: ammo.life,
                    explosion_damage: f64::from(ammo.explosion_damage), explosion_radius: f64::from(ammo.explosion_radius),
                    direct_damage: f64::from(ammo.damage),
                };
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.spawn_turret_ordnance(&s.dimension, uuid, kind, sky, down, params, owner_eid, false, target_eid, pen);
            }
            WeaponKind::Rocket => {
                let ammo = &wdef.ammo[s.ammo_idx.min(wdef.ammo.len().saturating_sub(1))];
                let count = if s.wid == vw::W_MLRS { 8 } else { 5 };
                let payload = rocket_payload(ammo.item);
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                let params = OrdnanceParams {
                    speed: 3.0, max_speed: 3.5, accel: 0.05, gravity: f64::from(ammo.gravity),
                    drag: 0.0, turn_rate: 0.0, top_attack: false, impact_detonate: true, bounces: false,
                    fuse_ticks: 0, smoke_ticks: 0, max_life: ammo.life,
                    explosion_damage: f64::from(ammo.explosion_damage), explosion_radius: f64::from(ammo.explosion_radius),
                    direct_damage: f64::from(ammo.damage),
                };
                for i in 0..count {
                    let a = (i as f64 / count as f64) * std::f64::consts::TAU + rng.next_f64() * 0.4;
                    let r = 1.5 + rng.next_f64() * 4.5;
                    let sp = Vec3::new(sky.x + a.cos() * r, sky.y + (i as f64) * 3.0, sky.z + a.sin() * r);
                    self.spawn_ordnance_payload(&s.dimension, uuid, OrdnanceKind::RocketStandard, sp, down, params, owner_eid, false, None, payload, pen);
                }
            }
            WeaponKind::Bomb | WeaponKind::Mortar => {
                let ammo = &wdef.ammo[s.ammo_idx.min(wdef.ammo.len().saturating_sub(1))];
                let is_smoke = ammo.explosion_radius <= 0.0;
                let kind = if is_smoke { OrdnanceKind::SmokeGrenade } else { OrdnanceKind::RocketTbg };
                let params = OrdnanceParams {
                    speed: 1.8, max_speed: 3.8, accel: 0.02, gravity: f64::from(ammo.gravity).max(0.05),
                    drag: 0.005, turn_rate: 0.0, top_attack: false, impact_detonate: !is_smoke, bounces: false,
                    fuse_ticks: if is_smoke { 40 } else { 0 }, smoke_ticks: if is_smoke { 240 } else { 0 },
                    max_life: ammo.life.max(200),
                    explosion_damage: f64::from(ammo.explosion_damage), explosion_radius: f64::from(ammo.explosion_radius),
                    direct_damage: f64::from(ammo.damage),
                };
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.spawn_turret_ordnance(&s.dimension, uuid, kind, sky, down, params, owner_eid, false, None, pen);
            }
            _ => return,
        }
        let _ = host.play_sound(wdef.fire_sound, arr(eye), 7, 2.5, 1.0);
        let _ = host.play_sound("sbw:missile_start", arr(sky), 7, 5.0, 1.0);
        let _ = host.action_bar(uuid, Text::literal(format!("[sbw] HAVA DESTEĞİ: {} iniyor!", wdef.name)));
    }

    /// Sunucu: gözlük takılı yaya oyuncuların manuel kilidini (`X`), 3B gözlük konumlarını ve istemci durumunu günceller.
    pub(super) fn step_goggles_server(&self, host: &mut dyn Host, dimension: &str) {
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let players = host.server_players();
        let mut wearers: Vec<([f64; 3], f32, f32)> = Vec::new();
        let mut sync_packets: Vec<(u128, Vec<u8>)> = Vec::new();
        let mut warn_list: Vec<(u32, [f64; 3])> = Vec::new();
        let mut due_strikes: Vec<PendingStrike> = Vec::new();

        {
            let mut gmap = self.goggles.lock().unwrap();
            let looks = self.client_looks.lock().unwrap();
            let sens = self.sensors.lock().unwrap();
            let mut mlocks = self.manual_lock.lock().unwrap();

            // Süresi dolan destek saldırılarını çıkar (oyuncu araçta veya başka konumda olsa da iner).
            for gs in gmap.values_mut() {
                gs.credit_used_at.retain(|&t| now.saturating_sub(t) < CREDIT_WINDOW_TICKS);
                let mut i = 0;
                while i < gs.pending_strikes.len() {
                    if gs.pending_strikes[i].dimension == dimension && now >= gs.pending_strikes[i].deliver_at {
                        due_strikes.push(gs.pending_strikes.remove(i));
                    } else {
                        i += 1;
                    }
                }
            }

            for p in &players {
                if p.dimension != dimension {
                    continue;
                }
                let Some(gs) = gmap.get_mut(&p.uuid) else { continue };
                if !gs.equipped {
                    continue;
                }
                let (yaw, pitch) = looks.get(&p.uuid).copied().unwrap_or((p.yaw, p.pitch));
                let eye = [p.position[0], p.position[1] + 1.62, p.position[2]];
                wearers.push((eye, yaw, pitch));

                // Araçtaysa kilit araç sistemi tarafından yönetilir; yalnız yayayken gözlük kilidi çalışır.
                if wb::feed_for(p.uuid).is_some() {
                    continue;
                }
                let owner_key = p.entity_id as u32;
                let eye_v = v3(eye);
                let dir = look_vec(yaw, pitch);
                let mut ml = mlocks.get(&p.uuid).copied();
                let lock_edge = gs.lock_down && !gs.was_lock;
                gs.was_lock = gs.lock_down;

                if lock_edge {
                    ml = None;
                }
                if let Some(prev) = ml {
                    if let Some(snap) = wb::snapshot(dimension)
                        && let Some(e) = snap.entities.iter().find(|e| e.entity_id == prev.entity_id)
                        && (sens.lockable(&*host, owner_key, eye_v, e, now) || wb::is_radar_discovered(p.uuid, e.entity_id))
                    {
                        let pos = [(e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5];
                        let vel = [pos[0] - prev.pos[0], pos[1] - prev.pos[1], pos[2] - prev.pos[2]];
                        ml = Some(ManualLockState { entity_id: e.entity_id, pos, vel, min: e.min, max: e.max });
                    } else {
                        ml = None;
                    }
                }
                if gs.lock_down && ml.is_none()
                    && let Some(snap) = wb::snapshot(dimension)
                {
                    let d_norm = dir.normalize();
                    ml = snap.entities.iter()
                        .filter(|e| e.entity_id != p.entity_id as u32 && e.player != Some(p.uuid))
                        .filter_map(|e| {
                            let c = Vec3::new((e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5);
                            let rel = c - eye_v;
                            let dist = rel.length();
                            if dist < 3.0 || dist > 260.0 {
                                return None;
                            }
                            let cos_a = rel.dot(d_norm) / dist;
                            if cos_a < 0.92 || !(sens.lockable(&*host, owner_key, eye_v, e, now) || wb::is_radar_discovered(p.uuid, e.entity_id)) {
                                return None;
                            }
                            Some((e, (1.0 - cos_a) * 100.0 + dist * 0.04))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(e, _)| {
                            let pos = [(e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5];
                            ManualLockState { entity_id: e.entity_id, pos, vel: [0.0; 3], min: e.min, max: e.max }
                        });
                }
                match ml {
                    Some(m) => {
                        mlocks.insert(p.uuid, m);
                        warn_list.push((m.entity_id, m.pos));
                    }
                    None => {
                        mlocks.remove(&p.uuid);
                    }
                }
                if now.is_multiple_of(2) {
                    let d_norm = dir.normalize();
                    let looked = wb::snapshot(dimension).and_then(|snap| {
                        snap.entities
                            .iter()
                            .filter(|e| e.entity_id != p.entity_id as u32 && e.player != Some(p.uuid))
                            .filter_map(|e| {
                                let c = sensors::center(e);
                                let rel = c - eye_v;
                                let dist = rel.length();
                                if !(0.8..=96.0).contains(&dist) {
                                    return None;
                                }
                                let cos_a = rel.dot(d_norm) / dist;
                                if cos_a < 0.96 || !sensors::visible(&*host, eye_v, e) {
                                    return None;
                                }
                                Some((e, (1.0 - cos_a) * 100.0 + dist * 0.02))
                            })
                            .min_by(|a, b| a.1.total_cmp(&b.1))
                            .map(|(e, _)| LookedEntityInfo {
                                name: pretty_entity_name(e),
                                health: e.health,
                                max_health: e.max_health.max(e.health),
                                armor: e.armor,
                                armor_tier: e.armor_tier,
                            })
                    });
                    let unlimited = p.game_mode == 1;
                    sync_packets.push((p.uuid, encode_goggles_state(gs, now, ml, unlimited, looked.as_ref())));
                }
            }
        }

        for s in due_strikes {
            self.execute_goggles_strike(host, s);
        }

        for (tid, pos) in warn_list {
            self.warn_locked_target(host, tid, pos, "sbw:warning_locked", 12);
        }
        for (uuid, pkt) in sync_packets {
            let _ = host.net_send_to_player(uuid, CH_GOGGLES, &pkt);
        }
        if now.is_multiple_of(2) {
            let wpkt = encode_wearers(&wearers);
            for p in &players {
                if p.dimension == dimension {
                    let _ = host.net_send_to_player(p.uuid, CH_GOGGLES_WEARERS, &wpkt);
                }
            }
        }
    }
}
