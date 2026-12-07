//! Araç sensörleri (sunucu, kayıt 36): harici keşif, karıştırma (jammer), sensör dronları
//! (kaşif, 360 radar, jammer, ışık), görüş çizgisi ve yer altı testleri.
//! Keşif ve karıştırma araç id anahtarlı: keşif yalnız dronu atan aracın binicileri için geçerli.

use std::collections::{HashMap, HashSet};

use horizon_client::mod_api::Host;

use crate::engine::ballistics::{Aabb, BallisticWorld, Vec3, first_solid_block};
use crate::engine::ordnance::OrdnanceKind;
use crate::engine::proto::OrdnanceSnap;
use crate::world_bridge::{self as wb, EntityInfo};

/// Sürü dron silahının dron türleri (`SWARM_DRONE_SHELLS` sırası).
pub const DRONE_SWARM: usize = 0;
pub const DRONE_SCOUT: usize = 1;
pub const DRONE_RADAR360: usize = 2;
pub const DRONE_JAMMER: usize = 3;
pub const DRONE_LIGHT: usize = 4;
pub const DRONE_CAMERA: usize = 5;

/// Keşif süresi: 15 sn.
pub const DISCOVER_TICKS: u64 = 300;
/// Karıştırma süresi: 1 dk.
pub const JAM_TICKS: u64 = 1200;
/// Işık dronları kalıcılığı: 2,5 dk.
pub const LIGHT_TICKS: u64 = 3000;
/// Kaşif / jammer: uçuş menzili ve tarama yarı genişliği (300 blok şerit).
pub const DRONE_RANGE: f64 = 1000.0;
pub const SCAN_HALF_WIDTH: f64 = 150.0;
/// Sensör dronlarının uçuş irtifası (atış noktasının üstü).
const CRUISE_ALT: f64 = 40.0;
/// Sensör dronu görsel bayrağı (OrdnanceSnap.flags üst 4 bit).
pub const SENSOR_PAYLOAD: u8 = 6;
const QUERY_BASE: u64 = 0x5345_4E53_0000_0000;

enum Job {
    Scout,
    Jammer,
    /// Hedef havada durma noktası; varınca 4 ışık bloğu (4x ışık kümesi) yakılır.
    Light { dest: Vec3, lit: Option<[[i32; 3]; 4]>, until: u64 },
}

struct SensorDrone {
    id: u32,
    dimension: String,
    vehicle: u32,
    pos: Vec3,
    dir: Vec3,
    speed: f64,
    cruise_y: f64,
    traveled: f64,
    job: Job,
}

#[derive(Default)]
pub struct Sensors {
    /// Araç id -> (keşfedilen varlık id -> bitiş tick'i).
    discovered: HashMap<u32, HashMap<u32, u64>>,
    /// Araç (varlık) id -> karıştırma bitiş tick'i.
    jammed: HashMap<u32, u64>,
    drones: Vec<SensorDrone>,
    next_id: u32,
    /// Son yayında dronu olan boyutlar (boşalınca bir kez boş liste gider).
    active_dims: HashSet<String>,
}

impl Sensors {
    pub fn is_jammed(&self, vehicle: u32, now: u64) -> bool {
        self.jammed.get(&vehicle).is_some_and(|&t| t > now)
    }

    pub fn is_discovered(&self, vehicle: u32, entity: u32, now: u64) -> bool {
        self.discovered.get(&vehicle).and_then(|m| m.get(&entity)).is_some_and(|&t| t > now)
    }

    /// Kilitlenebilir mi: araç karıştırılmıyor ve hedef ya görüş çizgisinde ya da harici keşfedilmiş.
    pub fn lockable(&self, host: &dyn Host, vehicle: u32, eye: Vec3, e: &EntityInfo, now: u64) -> bool {
        !self.is_jammed(vehicle, now) && (self.is_discovered(vehicle, e.entity_id, now) || visible(host, eye, e))
    }

    fn spawn(&mut self, dimension: &str, vehicle: u32, from: Vec3, dir: Vec3, speed: f64, job: Job) {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        if self.drones.len() >= 128 {
            return;
        }
        self.drones.push(SensorDrone {
            id: 0x5E00_0000 | (self.next_id & 0x00FF_FFFF),
            dimension: dimension.to_owned(),
            vehicle,
            pos: from,
            dir,
            speed,
            cruise_y: from.y + CRUISE_ALT,
            traveled: 0.0,
            job,
        });
    }

    /// Kaşif (1 yön), 360 radar (8 yön) veya jammer dronu atar. `look` bakış yönü (yatay bileşeni kullanılır).
    pub fn launch_line(&mut self, kind: usize, dimension: &str, vehicle: u32, from: Vec3, look: Vec3, speed: f64) {
        let yaw = look.z.atan2(look.x);
        let dirs: Vec<f64> = if kind == DRONE_RADAR360 { (0..8).map(|i| yaw + f64::from(i) * std::f64::consts::FRAC_PI_4).collect() } else { vec![yaw] };
        for a in dirs {
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let job = if kind == DRONE_JAMMER { Job::Jammer } else { Job::Scout };
            self.spawn(dimension, vehicle, from, dir, speed, job);
        }
    }

    /// Işık dronları: 20 dron hedefin çevresine (4x5 ızgara, 8 blok aralık) gider; zeminden 6 blok yukarıda durur.
    pub fn launch_lights(&mut self, host: &dyn Host, dimension: &str, vehicle: u32, from: Vec3, target: Vec3, look: Vec3, speed: f64) {
        let (fx, fz) = {
            let l = (look.x * look.x + look.z * look.z).sqrt().max(1e-6);
            (look.x / l, look.z / l)
        };
        let (rx, rz) = (-fz, fx);
        for b in [-12.0, -4.0, 4.0, 12.0] {
            for a in [-16.0, -8.0, 0.0, 8.0, 16.0] {
                let (x, z) = (target.x + rx * a + fx * b, target.z + rz * a + fz * b);
                let ground = ground_y(host, x, target.y + 12.0, z).unwrap_or(target.y);
                let dest = Vec3::new(x, ground + 6.0, z);
                let to = dest - from;
                let dir = if to.length() > 1e-6 { to.normalize() } else { Vec3::new(0.0, 1.0, 0.0) };
                self.spawn(dimension, vehicle, from, dir, speed, Job::Light { dest, lit: None, until: 0 });
            }
        }
    }

    /// Bir tick: dronları ilerletir, 5 tickte bir tarar/karıştırır, ışıkları yönetir. Görseller döner.
    pub fn step(&mut self, host: &dyn Host, dimension: &str, now: u64) -> Vec<OrdnanceSnap> {
        if now.is_multiple_of(20) {
            self.jammed.retain(|_, &mut t| t > now);
            self.discovered.retain(|_, m| {
                m.retain(|_, &mut t| t > now);
                !m.is_empty()
            });
        }
        let scan = now.is_multiple_of(5);
        let snap = if scan && self.drones.iter().any(|d| d.dimension == dimension) { wb::snapshot(dimension) } else { None };
        let mut out = Vec::new();
        let mut finds: Vec<(u32, u32)> = Vec::new();
        let mut jams: Vec<u32> = Vec::new();
        self.drones.retain_mut(|d| {
            if d.dimension != dimension {
                return true;
            }
            let query = QUERY_BASE | u64::from(d.id);
            let alive = match &mut d.job {
                Job::Scout | Job::Jammer => {
                    let step = d.dir * d.speed;
                    d.pos = d.pos + step;
                    d.pos.y = (d.pos.y + 1.5).min(d.cruise_y);
                    d.traveled += d.speed;
                    wb::set_query_around(query, dimension, [d.pos.x, d.pos.y, d.pos.z], SCAN_HALF_WIDTH);
                    if let Some(snap) = snap.as_ref() {
                        for e in &snap.entities {
                            let c = center(e);
                            let (dx, dz) = (c.x - d.pos.x, c.z - d.pos.z);
                            if dx * dx + dz * dz > SCAN_HALF_WIDTH * SCAN_HALF_WIDTH || e.entity_id == d.vehicle {
                                continue;
                            }
                            if matches!(d.job, Job::Jammer) {
                                jams.push(e.entity_id);
                            } else if !covered(host, c.x, e.max[1], c.z) {
                                finds.push((d.vehicle, e.entity_id));
                            }
                        }
                    }
                    d.traveled < DRONE_RANGE
                }
                Job::Light { dest, lit, until } => {
                    if lit.is_none() {
                        let to = *dest - d.pos;
                        if to.length() <= d.speed {
                            d.pos = *dest;
                            let (cx, cy, cz) = (dest.x.floor() as i32, dest.y.floor() as i32, dest.z.floor() as i32);
                            let cells = [
                                [cx + 3, cy - 2, cz],
                                [cx - 3, cy - 2, cz],
                                [cx, cy - 2, cz + 3],
                                [cx, cy - 2, cz - 3],
                            ];
                            for cell in cells {
                                wb::queue_light(dimension, cell, true);
                            }
                            *lit = Some(cells);
                            *until = now + LIGHT_TICKS;
                        } else {
                            d.pos = d.pos + to.normalize() * d.speed;
                        }
                        true
                    } else if now >= *until {
                        if let Some(cells) = lit {
                            for cell in *cells {
                                wb::queue_light(dimension, cell, false);
                            }
                        }
                        false
                    } else {
                        true
                    }
                }
            };
            if !alive {
                wb::remove_query(query);
                return false;
            }
            let vel = if matches!(d.job, Job::Light { lit: Some(_), .. }) { Vec3::new(d.dir.x, 0.0, d.dir.z) * 0.01 } else { d.dir * d.speed };
            out.push(OrdnanceSnap {
                id: d.id,
                kind: OrdnanceKind::JavelinMissile as u8,
                flags: SENSOR_PAYLOAD << 4,
                pos: [d.pos.x, d.pos.y, d.pos.z],
                vel: [vel.x as f32, vel.y as f32, vel.z as f32],
            });
            true
        });
        for (vehicle, entity) in finds {
            self.discovered.entry(vehicle).or_default().insert(entity, now + DISCOVER_TICKS);
        }
        for id in jams {
            self.jammed.insert(id, now + JAM_TICKS);
        }
        out
    }

    /// Boyutun dron listesi yollanmalı mı (dolu, ya da az önce boşaldı).
    pub fn should_send(&mut self, dimension: &str, nonempty: bool) -> bool {
        if nonempty {
            self.active_dims.insert(dimension.to_owned());
            true
        } else {
            self.active_dims.remove(dimension)
        }
    }
}

pub fn center(e: &EntityInfo) -> Vec3 {
    Vec3::new((e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5)
}

/// Görüş testi dünyası: cam/cam panel görüşü kesmez; varlıklar yok sayılır.
struct SightWorld<'a> {
    host: &'a dyn Host,
}

impl BallisticWorld for SightWorld<'_> {
    fn entities_near(&self, _aabb: &Aabb) -> Vec<(u64, Aabb)> {
        Vec::new()
    }
    fn block_solid(&self, x: i32, y: i32, z: i32) -> bool {
        if self.host.block_collision([x, y, z]).is_empty() {
            return false;
        }
        let name = self.host.block([x, y, z]);
        !(name.contains("glass") || name.contains("pane"))
    }
}

/// `from`'dan `to`'ya görüş açık mı (cam hariç katı blok yok).
pub fn line_clear(host: &dyn Host, from: Vec3, to: Vec3) -> bool {
    let delta = to - from;
    first_solid_block(&SightWorld { host }, from, delta).is_none_or(|(t, _, _)| t >= 0.999)
}

/// Varlık gözden görünür mü (merkez ya da baş hizası).
pub fn visible(host: &dyn Host, eye: Vec3, e: &EntityInfo) -> bool {
    let c = center(e);
    line_clear(host, eye, c) || line_clear(host, eye, Vec3::new(c.x, e.eye_y, c.z))
}

/// Bakış ışınının ilk katı bloğu (yoksa ışının ucu).
pub fn first_block(host: &dyn Host, eye: Vec3, reach: Vec3) -> Vec3 {
    first_solid_block(&SightWorld { host }, eye, reach).map_or(eye + reach, |(t, _, _)| eye + reach * t)
}

/// Yer altında mı: tepesinde (48 blok içinde) en az 2 doğal arazi bloğu (taş, toprak, kum, cevher...) var.
/// Bina çatısı (tahta, tuğla, cilalı/kesme taş, basamak, cam) ve ağaç yaprağı yer altı saymaz.
pub fn covered(host: &dyn Host, x: f64, top_y: f64, z: f64) -> bool {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let y0 = top_y.floor() as i32 + 1;
    (y0..y0 + 48)
        .filter(|&y| !host.block_collision([bx, y, bz]).is_empty() && natural_terrain(&host.block([bx, y, bz])))
        .nth(1)
        .is_some()
}

/// Doğal arazi bloğu mu (yapı bloklarını dışarıda bırakır).
pub fn natural_terrain(name: &str) -> bool {
    const NATURAL: [&str; 20] = [
        "stone", "dirt", "deepslate", "gravel", "sand", "_ore", "grass_block", "tuff", "granite", "diorite",
        "andesite", "clay", "netherrack", "basalt", "blackstone", "calcite", "mud", "terracotta", "podzol", "mycelium",
    ];
    const BUILT: [&str; 8] = ["brick", "slab", "stairs", "wall", "polished", "smooth", "cut_", "chiseled"];
    NATURAL.iter().any(|n| name.contains(n)) && !BUILT.iter().any(|b| name.contains(b))
}

/// Yerden yüksekte mi: ayağının altındaki 4 blok boş (sıvı değil).
pub fn airborne(host: &dyn Host, x: f64, feet_y: f64, z: f64) -> bool {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let y0 = (feet_y - 0.01).floor() as i32;
    (0..4).all(|d| {
        let cell = [bx, y0 - d, bz];
        host.block_collision(cell).is_empty() && {
            let name = host.block(cell);
            !(name.contains("water") || name.contains("lava"))
        }
    })
}

/// `from_y`'den aşağı 48 blok içinde ilk katı bloğun üst yüzü.
fn ground_y(host: &dyn Host, x: f64, from_y: f64, z: f64) -> Option<f64> {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let y0 = from_y.floor() as i32;
    (0..48).map(|d| y0 - d).find(|&y| !host.block_collision([bx, y, bz]).is_empty()).map(|y| f64::from(y + 1))
}
