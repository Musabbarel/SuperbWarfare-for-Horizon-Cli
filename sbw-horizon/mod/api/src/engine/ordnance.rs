//! Roketler, bombalar, gudumlu fuzeler ve el bombalari icin saf Rust simulasyon motoru.
//!
//! Horizon'a bagimli degildir; `BallisticWorld` uzerinden calisir (`super::` kullanir).
use super::ballistics::{first_solid_block, Aabb, BallisticWorld, Vec3};
use super::data::GunData;
use super::gun::Shot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OrdnanceKind {
    RocketTbg = 0,
    RocketStandard = 1,
    Grenade40mm = 2,
    IglaMissile = 3,
    JavelinMissile = 4,
    SuperStar = 5,
    HandGrenade = 6,
    RgoGrenade = 7,
    SmokeGrenade = 8,
}

impl OrdnanceKind {
    pub fn from_projectile_id(id: &str) -> Option<Self> {
        let stripped = id
            .strip_prefix("superbwarfare:")
            .or_else(|| id.strip_prefix("sbw:"))
            .unwrap_or(id);
        Some(match stripped {
            "rpg_rocket_tbg" => Self::RocketTbg,
            "rpg_rocket_standard" => Self::RocketStandard,
            "gun_grenade" => Self::Grenade40mm,
            "igla_9k38_missile" => Self::IglaMissile,
            "javelin_missile" => Self::JavelinMissile,
            "super_star_projectile" => Self::SuperStar,
            "hand_grenade" => Self::HandGrenade,
            "rgo_grenade" => Self::RgoGrenade,
            "m18_smoke_grenade" => Self::SmokeGrenade,
            _ => return None,
        })
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::RocketTbg,
            1 => Self::RocketStandard,
            2 => Self::Grenade40mm,
            3 => Self::IglaMissile,
            4 => Self::JavelinMissile,
            5 => Self::SuperStar,
            6 => Self::HandGrenade,
            7 => Self::RgoGrenade,
            8 => Self::SmokeGrenade,
            _ => return None,
        })
    }

    pub fn blast_sound_kind(self) -> u8 {
        match self {
            Self::HandGrenade | Self::RgoGrenade | Self::Grenade40mm | Self::SuperStar => 0,
            Self::RocketStandard | Self::IglaMissile => 1,
            Self::RocketTbg | Self::JavelinMissile => 2,
            Self::SmokeGrenade => 3,
        }
    }

    pub fn is_smoke(self) -> bool {
        matches!(self, Self::SmokeGrenade)
    }

    pub fn is_guided(self) -> bool {
        matches!(self, Self::IglaMissile | Self::JavelinMissile)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrdnanceParams {
    pub speed: f64,
    pub max_speed: f64,
    pub accel: f64,
    pub gravity: f64,
    pub drag: f64,
    pub turn_rate: f64,
    pub top_attack: bool,
    pub impact_detonate: bool,
    pub bounces: bool,
    pub fuse_ticks: u32,
    pub smoke_ticks: u32,
    pub max_life: u32,
    pub explosion_damage: f64,
    pub explosion_radius: f64,
    pub direct_damage: f64,
}

impl OrdnanceParams {
    pub fn for_gun(kind: OrdnanceKind, gun: &GunData, shot: &Shot) -> Self {
        let mut base = Self {
            speed: 2.0,
            max_speed: 2.0,
            accel: 0.0,
            gravity: 0.0,
            drag: 0.0,
            turn_rate: 0.0,
            top_attack: false,
            impact_detonate: true,
            bounces: false,
            fuse_ticks: 0,
            smoke_ticks: 0,
            max_life: 200,
            explosion_damage: shot.explosion_damage,
            explosion_radius: if matches!(kind, OrdnanceKind::SuperStar) {
                shot.explosion_radius.max(3.0)
            } else {
                shot.explosion_radius
            },
            direct_damage: shot.damage,
        };
        match kind {
            OrdnanceKind::IglaMissile => {
                base.speed = 1.6;
                base.max_speed = 4.2;
                base.accel = 0.22;
                base.turn_rate = 0.24;
                base.max_life = 200;
            }
            OrdnanceKind::JavelinMissile => {
                base.speed = 1.2;
                base.max_speed = 3.6;
                base.accel = 0.18;
                base.turn_rate = 0.26;
                base.top_attack = true;
                base.max_life = 260;
            }
            OrdnanceKind::RocketTbg | OrdnanceKind::RocketStandard => {
                let v = shot.velocity.max(2.0);
                base.speed = v;
                base.max_speed = v * 1.35;
                base.accel = 0.08;
                base.gravity = shot.gravity;
                base.max_life = gun.projectile_life.max(120);
            }
            OrdnanceKind::Grenade40mm => {
                let v = shot.velocity.max(2.0);
                base.speed = v;
                base.max_speed = v;
                base.gravity = if shot.gravity > 0.0 { shot.gravity } else { 0.05 };
                base.drag = 0.01;
                base.max_life = 240;
            }
            OrdnanceKind::SuperStar => {
                let v = shot.velocity.max(2.5);
                base.speed = v;
                base.max_speed = v;
                base.max_life = 160;
            }
            OrdnanceKind::HandGrenade | OrdnanceKind::RgoGrenade | OrdnanceKind::SmokeGrenade => {
                return Self::for_grenade(kind);
            }
        }
        base
    }

    pub fn for_grenade(kind: OrdnanceKind) -> Self {
        match kind {
            OrdnanceKind::HandGrenade => Self {
                speed: 1.35,
                max_speed: 1.35,
                accel: 0.0,
                gravity: 0.05,
                drag: 0.02,
                turn_rate: 0.0,
                top_attack: false,
                impact_detonate: false,
                bounces: true,
                fuse_ticks: 60,
                smoke_ticks: 0,
                max_life: 100,
                explosion_damage: 85.0,
                explosion_radius: 6.2,
                direct_damage: 5.0,
            },
            OrdnanceKind::RgoGrenade => Self {
                speed: 1.45,
                max_speed: 1.45,
                accel: 0.0,
                gravity: 0.05,
                drag: 0.01,
                turn_rate: 0.0,
                top_attack: false,
                impact_detonate: true,
                bounces: false,
                fuse_ticks: 0,
                smoke_ticks: 0,
                max_life: 120,
                explosion_damage: 74.0,
                explosion_radius: 5.4,
                direct_damage: 5.0,
            },
            OrdnanceKind::SmokeGrenade => Self {
                speed: 1.25,
                max_speed: 1.25,
                accel: 0.0,
                gravity: 0.05,
                drag: 0.02,
                turn_rate: 0.0,
                top_attack: false,
                impact_detonate: false,
                bounces: true,
                fuse_ticks: 35,
                smoke_ticks: 220,
                max_life: 300,
                explosion_damage: 0.0,
                explosion_radius: 0.0,
                direct_damage: 0.0,
            },
            _ => Self {
                speed: 1.35,
                max_speed: 1.35,
                accel: 0.0,
                gravity: 0.05,
                drag: 0.02,
                turn_rate: 0.0,
                top_attack: false,
                impact_detonate: true,
                bounces: false,
                fuse_ticks: 0,
                smoke_ticks: 0,
                max_life: 120,
                explosion_damage: 60.0,
                explosion_radius: 4.5,
                direct_damage: 5.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrdnanceStep {
    Flying,
    EmitSmoke { at: Vec3 },
    Detonate { at: Vec3, direct_entity: Option<u32>, direct_damage: f64 },
    Expired,
}

#[derive(Clone, Debug)]
pub struct OrdnanceEntity {
    pub id: u32,
    pub kind: OrdnanceKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub params: OrdnanceParams,
    pub owner_eid: u64,
    pub age: u32,
    pub locked_target: Option<u32>,
    pub smoke_ticks_left: u32,
}

fn is_solid<W: BallisticWorld>(world: &W, p: Vec3) -> bool {
    world.block_solid(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
}

impl OrdnanceEntity {
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        id: u32,
        kind: OrdnanceKind,
        pos: Vec3,
        dir: Vec3,
        owner_vel: Vec3,
        params: OrdnanceParams,
        owner_eid: u64,
        locked_target: Option<u32>,
    ) -> Self {
        let d = dir.normalize();
        let vel = d * params.speed + owner_vel;
        Self {
            id,
            kind,
            pos,
            vel,
            params,
            owner_eid,
            age: 0,
            locked_target,
            smoke_ticks_left: 0,
        }
    }

    pub fn is_smoking(&self) -> bool {
        self.smoke_ticks_left > 0
    }

    pub fn step<W: BallisticWorld>(&mut self, world: &W, target_pos: Option<Vec3>) -> OrdnanceStep {
        if self.smoke_ticks_left > 0 {
            self.smoke_ticks_left -= 1;
            return OrdnanceStep::EmitSmoke { at: self.pos };
        }
        if self.kind.is_smoke() && self.params.fuse_ticks > 0 && self.age >= self.params.fuse_ticks {
            return OrdnanceStep::Expired;
        }

        self.age += 1;
        if self.age > self.params.max_life {
            return OrdnanceStep::Expired;
        }

        if let Some(tpos) = target_pos {
            if self.params.turn_rate > 0.0 {
                let (aim_pt, turn) = if self.params.top_attack {
                    let horiz = ((tpos.x - self.pos.x).powi(2) + (tpos.z - self.pos.z).powi(2)).sqrt();
                    if self.age <= 10 || horiz > 14.0 {
                        (Vec3::new(tpos.x, tpos.y + 18.0, tpos.z), self.params.turn_rate)
                    } else {
                        (tpos, self.params.turn_rate.max(0.68))
                    }
                } else {
                    (tpos, self.params.turn_rate)
                };
                let spd = self.vel.length().max(self.params.speed * 0.5);
                let des = (aim_pt - self.pos).normalize();
                let cur = self.vel.normalize();
                let new_dir = if des == Vec3::ZERO {
                    cur
                } else if cur == Vec3::ZERO {
                    des
                } else {
                    (cur * (1.0 - turn) + des * turn).normalize()
                };
                let new_spd = (spd + self.params.accel).min(self.params.max_speed);
                self.vel = new_dir * new_spd;
            }
        } else if self.params.accel > 0.0 {
            let spd = self.vel.length();
            if spd > 1e-12 {
                let new_spd = (spd + self.params.accel).min(self.params.max_speed);
                self.vel = self.vel * (new_spd / spd);
            }
        }

        self.vel.y -= self.params.gravity;
        self.vel = self.vel * (1.0 - self.params.drag);

        let dist = self.vel.length();
        let steps = ((dist / 0.4).ceil() as usize).clamp(4, 32);

        if self.params.bounces {
            let mut d = self.vel * (1.0 / steps as f64);
            for _ in 0..steps {
                if self.vel.length() == 0.0 {
                    break;
                }
                let nx = Vec3::new(self.pos.x + d.x, self.pos.y, self.pos.z);
                let hit_x = is_solid(world, nx);
                if !hit_x {
                    self.pos.x = nx.x;
                }

                let ny = Vec3::new(self.pos.x, self.pos.y + d.y, self.pos.z);
                let hit_y = is_solid(world, ny);
                if !hit_y {
                    self.pos.y = ny.y;
                }

                let nz = Vec3::new(self.pos.x, self.pos.y, self.pos.z + d.z);
                let hit_z = is_solid(world, nz);
                if !hit_z {
                    self.pos.z = nz.z;
                }

                if hit_x || hit_y || hit_z {
                    self.vel.x *= if hit_x { -0.42 } else { 0.68 };
                    self.vel.y *= if hit_y { -0.42 } else { 0.68 };
                    self.vel.z *= if hit_z { -0.42 } else { 0.68 };
                    if self.vel.length() < 0.08 {
                        self.vel = Vec3::ZERO;
                        break;
                    }
                    d = self.vel * (1.0 / steps as f64);
                }
            }
        } else {
            let step_delta = self.vel * (1.0 / steps as f64);
            for _ in 0..steps {
                let prev = self.pos;
                let block_hit = first_solid_block(world, prev, step_delta);
                let block_t = block_hit.map(|(t, _, _)| t).unwrap_or(f64::INFINITY);

                if self.params.impact_detonate {
                    let seg_aabb = Aabb::new(prev, prev + step_delta).inflate(0.25);
                    let mut best: Option<(f64, u64)> = None;
                    for (eid, bb) in world.entities_near(&seg_aabb) {
                        if eid == self.owner_eid {
                            continue;
                        }
                        if let Some((t, _)) = bb.segment_hit(prev, step_delta)
                            && t <= block_t
                            && best.is_none_or(|(bt, _)| t < bt)
                        {
                            best = Some((t, eid));
                        }
                    }
                    if let Some((t, eid)) = best {
                        let hit = prev + step_delta * t;
                        self.pos = hit;
                        return OrdnanceStep::Detonate {
                            at: hit,
                            direct_entity: Some(eid as u32),
                            direct_damage: self.params.direct_damage,
                        };
                    }
                    if let Some((t, _, _)) = block_hit {
                        let at = if t > 0.0 { prev + step_delta * (t * 0.99) } else { prev };
                        self.pos = at;
                        return OrdnanceStep::Detonate {
                            at,
                            direct_entity: None,
                            direct_damage: 0.0,
                        };
                    }
                }
                self.pos = prev + step_delta;
            }
        }

        if self.params.fuse_ticks > 0 && self.age >= self.params.fuse_ticks {
            if self.kind.is_smoke() {
                self.smoke_ticks_left = self.params.smoke_ticks;
                self.vel = Vec3::ZERO;
                return OrdnanceStep::EmitSmoke { at: self.pos };
            }
            return OrdnanceStep::Detonate {
                at: self.pos,
                direct_entity: None,
                direct_damage: 0.0,
            };
        }

        OrdnanceStep::Flying
    }
}

pub fn explosion_damage_at(base_damage: f64, radius: f64, dist: f64) -> f64 {
    if radius <= 0.0 || base_damage <= 0.0 || !dist.is_finite() || dist >= radius {
        return 0.0;
    }
    if dist <= 0.75 {
        return base_damage;
    }
    base_damage * (1.0 - (dist / radius).powf(1.35))
}

pub fn block_blast_radius(explosion_radius: f64) -> f32 {
    if explosion_radius <= 0.0 || !explosion_radius.is_finite() {
        return 0.0;
    }
    if explosion_radius <= 20.0 {
        (explosion_radius as f32 * 0.55).clamp(1.5, 6.5)
    } else {
        (6.5 + (explosion_radius as f32 - 20.0) * 0.55).clamp(6.5, 30.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TargetLockState {
    pub target_id: Option<u32>,
    pub target_pos: [f64; 3],
    pub target_half: [f32; 3],
    pub ticks: u32,
    pub state: u8,
    pub progress: u8,
}

impl TargetLockState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(
        &mut self,
        aiming: bool,
        seek_ticks: u32,
        seek_angle_deg: f64,
        seek_range: f64,
        eye: Vec3,
        look: Vec3,
        candidates: &[(u32, Vec3, [f32; 3])],
    ) -> (u8, u8, bool) {
        if !aiming || seek_ticks == 0 || seek_angle_deg <= 0.0 || seek_range <= 0.0 {
            self.reset();
            return (0, 0, false);
        }
        let look_dir = look.normalize();
        if look_dir == Vec3::ZERO {
            self.reset();
            return (0, 0, false);
        }

        let mut best: Option<(f64, u32, Vec3, [f32; 3])> = None;
        for &(id, pos, half) in candidates {
            let diff = pos - eye;
            let dist = diff.length();
            if dist < 2.0 || dist > seek_range {
                continue;
            }
            let dir = diff * (1.0 / dist);
            let cos_a = look_dir.dot(dir).clamp(-1.0, 1.0);
            let angle_deg = cos_a.acos().to_degrees();
            if angle_deg <= seek_angle_deg && best.is_none_or(|(ba, _, _, _)| angle_deg < ba) {
                best = Some((angle_deg, id, pos, half));
            }
        }

        let Some((_, id, pos, half)) = best else {
            self.reset();
            return (0, 0, false);
        };

        if self.target_id == Some(id) {
            self.ticks = (self.ticks + 1).min(seek_ticks);
        } else {
            self.target_id = Some(id);
            self.ticks = 1;
        }
        self.target_pos = [pos.x, pos.y, pos.z];
        self.target_half = half;
        self.progress = ((self.ticks as f64 / seek_ticks as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8;
        self.state = if self.ticks >= seek_ticks { 2 } else { 1 };
        let tone_tick = (self.state == 1 && self.ticks % 5 == 1) || (self.state == 2 && self.ticks % 3 == 0);
        (self.state, self.progress, tone_tick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestWorld {
        entities: Vec<(u64, Aabb)>,
        solid: Vec<(i32, i32, i32)>,
        floor_y: Option<i32>,
    }

    impl BallisticWorld for TestWorld {
        fn entities_near(&self, aabb: &Aabb) -> Vec<(u64, Aabb)> {
            self.entities
                .iter()
                .filter(|(_, b)| {
                    b.min.x <= aabb.max.x
                        && b.max.x >= aabb.min.x
                        && b.min.y <= aabb.max.y
                        && b.max.y >= aabb.min.y
                        && b.min.z <= aabb.max.z
                        && b.max.z >= aabb.min.z
                })
                .copied()
                .collect()
        }

        fn block_solid(&self, x: i32, y: i32, z: i32) -> bool {
            if self.floor_y.is_some_and(|fy| y <= fy) {
                return true;
            }
            self.solid.contains(&(x, y, z))
        }
    }

    fn player_box(x: f64, y: f64, z: f64) -> Aabb {
        Aabb::new(Vec3::new(x - 0.3, y, z - 0.3), Vec3::new(x + 0.3, y + 1.8, z + 0.3))
    }

    #[test]
    fn projectile_ids_and_sound_kinds_map_correctly() {
        let cases = [
            ("superbwarfare:rpg_rocket_tbg", OrdnanceKind::RocketTbg, 2, false, false),
            ("sbw:rpg_rocket_standard", OrdnanceKind::RocketStandard, 1, false, false),
            ("gun_grenade", OrdnanceKind::Grenade40mm, 0, false, false),
            ("superbwarfare:igla_9k38_missile", OrdnanceKind::IglaMissile, 1, false, true),
            ("sbw:javelin_missile", OrdnanceKind::JavelinMissile, 2, false, true),
            ("superbwarfare:super_star_projectile", OrdnanceKind::SuperStar, 0, false, false),
            ("hand_grenade", OrdnanceKind::HandGrenade, 0, false, false),
            ("rgo_grenade", OrdnanceKind::RgoGrenade, 0, false, false),
            ("superbwarfare:m18_smoke_grenade", OrdnanceKind::SmokeGrenade, 3, true, false),
        ];
        for (id, kind, sound, smoke, guided) in cases {
            assert_eq!(OrdnanceKind::from_projectile_id(id), Some(kind), "{id}");
            assert_eq!(OrdnanceKind::from_u8(kind as u8), Some(kind));
            assert_eq!(kind.blast_sound_kind(), sound);
            assert_eq!(kind.is_smoke(), smoke);
            assert_eq!(kind.is_guided(), guided);
        }
        assert_eq!(OrdnanceKind::from_projectile_id("superbwarfare:projectile"), None);
        assert_eq!(OrdnanceKind::from_u8(9), None);
    }

    #[test]
    fn rocket_hits_entity_skips_owner_and_detonates_on_block() {
        let w = TestWorld {
            entities: vec![(1, player_box(0.0, 0.0, 0.0)), (7, player_box(10.0, 0.0, 0.0))],
            solid: vec![(15, 1, 0)],
            floor_y: None,
        };
        let gun = GunData { projectile_life: 100, ..GunData::default() };
        let shot = Shot {
            damage: 300.0,
            spread: 0.0,
            recoil: Default::default(),
            ammo_left: 0,
            pellets: 1,
            velocity: 4.0,
            headshot: 0.0,
            bypasses_armor: 0.0,
            sound_radius: 14.0,
            sound_key_idx: 0,
            explosion_damage: 150.0,
            explosion_radius: 11.0,
            gravity: 0.0,
        };
        let params = OrdnanceParams::for_gun(OrdnanceKind::RocketTbg, &gun, &shot);
        assert_eq!(params.max_life, 120);

        let mut e = OrdnanceEntity::spawn(
            1,
            OrdnanceKind::RocketTbg,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::ZERO,
            params,
            1,
            None,
        );
        let mut hit = None;
        for _ in 0..10 {
            let st = e.step(&w, None);
            if !matches!(st, OrdnanceStep::Flying) {
                hit = Some(st);
                break;
            }
        }
        match hit {
            Some(OrdnanceStep::Detonate { direct_entity: Some(7), direct_damage, .. }) => {
                assert_eq!(direct_damage, 300.0);
            }
            other => panic!("expected entity detonation, got {other:?}"),
        }

        // Solid block impact puts detonation point outside block
        let w_wall = TestWorld { solid: vec![(10, 1, 0)], ..Default::default() };
        let mut e2 = OrdnanceEntity::spawn(
            2,
            OrdnanceKind::RocketTbg,
            Vec3::new(0.0, 1.5, 0.5),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::ZERO,
            params,
            1,
            None,
        );
        let mut wall_hit = None;
        for _ in 0..10 {
            let st = e2.step(&w_wall, None);
            if !matches!(st, OrdnanceStep::Flying) {
                wall_hit = Some(st);
                break;
            }
        }
        match wall_hit {
            Some(OrdnanceStep::Detonate { at, direct_entity: None, direct_damage }) => {
                assert_eq!(direct_damage, 0.0);
                assert!(at.x <= 10.0, "expected detonation outside block: {at:?}");
            }
            other => panic!("expected block detonation, got {other:?}"),
        }
    }

    #[test]
    fn javelin_top_attack_climbs_then_dives_and_igla_steers() {
        let mut shot = Shot {
            damage: 650.0,
            spread: 0.0,
            recoil: Default::default(),
            ammo_left: 0,
            pellets: 1,
            velocity: 0.0,
            headshot: 2.0,
            bypasses_armor: 0.0,
            sound_radius: 14.0,
            sound_key_idx: 0,
            explosion_damage: 120.0,
            explosion_radius: 9.0,
            gravity: 0.0,
        };
        let gun = GunData::default();
        let jav_params = OrdnanceParams::for_gun(OrdnanceKind::JavelinMissile, &gun, &shot);
        assert!(jav_params.top_attack);
        let w = TestWorld { entities: vec![(9, player_box(30.0, 0.0, 0.0))], ..Default::default() };
        let mut jav = OrdnanceEntity::spawn(
            1,
            OrdnanceKind::JavelinMissile,
            Vec3::new(0.0, 1.5, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::ZERO,
            jav_params,
            1,
            Some(9),
        );
        let target = Vec3::new(30.0, 0.9, 0.0);
        let mut max_y = 0.0f64;
        let mut hit = false;
        for _ in 0..60 {
            max_y = max_y.max(jav.pos.y);
            if matches!(jav.step(&w, Some(target)), OrdnanceStep::Detonate { direct_entity: Some(9), .. }) {
                hit = true;
                break;
            }
        }
        assert!(max_y > 8.0, "expected top-attack climb, max_y={max_y}");
        assert!(hit, "expected javelin to dive onto target");

        // Igla steers onto off-axis target within seeker cone
        shot.damage = 260.0;
        let igla_params = OrdnanceParams::for_gun(OrdnanceKind::IglaMissile, &gun, &shot);
        let w2 = TestWorld { entities: vec![(12, player_box(50.0, 10.0, 12.0))], ..Default::default() };
        let mut igla = OrdnanceEntity::spawn(
            2,
            OrdnanceKind::IglaMissile,
            Vec3::new(0.0, 1.5, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::ZERO,
            igla_params,
            1,
            Some(12),
        );
        let t2 = Vec3::new(50.0, 10.9, 12.0);
        let mut hit_igla = false;
        for _ in 0..50 {
            if matches!(igla.step(&w2, Some(t2)), OrdnanceStep::Detonate { direct_entity: Some(12), .. }) {
                hit_igla = true;
                break;
            }
        }
        assert!(hit_igla, "expected igla missile to steer and hit target");
    }

    #[test]
    fn hand_grenade_bounces_and_detonates_on_fuse_and_smoke_emits_then_expires() {
        let w = TestWorld { floor_y: Some(-1), ..Default::default() };
        let mut hg = OrdnanceEntity::spawn(
            1,
            OrdnanceKind::HandGrenade,
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::ZERO,
            OrdnanceParams::for_grenade(OrdnanceKind::HandGrenade),
            1,
            None,
        );
        for t in 1..60 {
            assert_eq!(hg.step(&w, None), OrdnanceStep::Flying, "tick {t}");
            assert!(hg.pos.y >= 0.0, "sank below floor at tick {t}: {:?}", hg.pos);
        }
        assert!(matches!(hg.step(&w, None), OrdnanceStep::Detonate { direct_entity: None, .. }));

        // RGO detonates immediately on hitting floor
        let mut rgo = OrdnanceEntity::spawn(
            2,
            OrdnanceKind::RgoGrenade,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::new(1.0, -0.8, 0.0),
            Vec3::ZERO,
            OrdnanceParams::for_grenade(OrdnanceKind::RgoGrenade),
            1,
            None,
        );
        let mut rgo_det = false;
        for _ in 0..10 {
            if matches!(rgo.step(&w, None), OrdnanceStep::Detonate { .. }) {
                rgo_det = true;
                break;
            }
        }
        assert!(rgo_det);

        // Smoke grenade emits 220 ticks after fuse=35, then expires
        let mut smk = OrdnanceEntity::spawn(
            3,
            OrdnanceKind::SmokeGrenade,
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::ZERO,
            OrdnanceParams::for_grenade(OrdnanceKind::SmokeGrenade),
            1,
            None,
        );
        for _ in 0..34 {
            assert_eq!(smk.step(&w, None), OrdnanceStep::Flying);
        }
        assert!(matches!(smk.step(&w, None), OrdnanceStep::EmitSmoke { .. }));
        assert!(smk.is_smoking());
        for _ in 0..220 {
            assert!(matches!(smk.step(&w, None), OrdnanceStep::EmitSmoke { .. }));
        }
        assert!(!smk.is_smoking());
        assert_eq!(smk.step(&w, None), OrdnanceStep::Expired);
    }

    #[test]
    fn damage_falloff_blast_radius_and_target_lock_work() {
        assert_eq!(explosion_damage_at(100.0, 10.0, 0.5), 100.0);
        assert_eq!(explosion_damage_at(100.0, 10.0, 0.75), 100.0);
        assert_eq!(explosion_damage_at(100.0, 10.0, 10.0), 0.0);
        assert_eq!(explosion_damage_at(100.0, 0.0, 0.0), 0.0);
        let mid = explosion_damage_at(100.0, 10.0, 5.0);
        assert!(mid > 50.0 && mid < 80.0, "mid={mid}");

        assert_eq!(block_blast_radius(0.0), 0.0);
        assert_eq!(block_blast_radius(1.0), 1.5);
        assert_eq!(block_blast_radius(20.0), 6.5);
        assert!((block_blast_radius(6.0) - 3.3).abs() < 1e-6);

        let mut lock = TargetLockState::default();
        let eye = Vec3::ZERO;
        let look = Vec3::new(1.0, 0.0, 0.0);
        let cands = [
            (10, Vec3::new(1.5, 0.0, 0.0), [0.5, 0.5, 0.5]),  // < 2.0 ignored
            (20, Vec3::new(50.0, 2.0, 0.0), [0.5, 1.0, 0.5]), // ~2.29 deg
            (30, Vec3::new(50.0, 0.5, 0.0), [0.5, 1.0, 0.5]), // ~0.57 deg (best)
        ];
        assert_eq!(lock.update(false, 10, 10.0, 200.0, eye, look, &cands), (0, 0, false));
        let (st, pr, tone) = lock.update(true, 10, 10.0, 200.0, eye, look, &cands);
        assert_eq!((st, pr, tone), (1, 10, true));
        assert_eq!(lock.target_id, Some(30));
        for _ in 0..9 {
            lock.update(true, 10, 10.0, 200.0, eye, look, &cands);
        }
        assert_eq!(lock.state, 2);
        assert_eq!(lock.progress, 100);
        assert_eq!(lock.ticks, 10);

        // Switching target resets progress
        let cands2 = [(20, Vec3::new(50.0, 2.0, 0.0), [0.5, 1.0, 0.5])];
        let (st2, pr2, tone2) = lock.update(true, 10, 10.0, 200.0, eye, look, &cands2);
        assert_eq!((st2, pr2, tone2), (1, 10, true));
        assert_eq!(lock.target_id, Some(20));

        // Dropping aim resets
        assert_eq!(lock.update(false, 10, 10.0, 200.0, eye, look, &cands2), (0, 0, false));
        assert_eq!(lock.target_id, None);
    }

    #[test]
    fn six_launchers_json_parse_reload_and_fire() {
        use super::super::gun::GunState;
        use super::super::sbw_json;
        use std::path::Path;

        let guns_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../extracted/data/superbwarfare/sbw/guns");
        let load = |name: &str, fallback: &str| -> GunData {
            let p = guns_dir.join(format!("{name}.json"));
            let txt = std::fs::read_to_string(&p).unwrap_or_else(|_| fallback.to_string());
            sbw_json::load_gun(&txt).unwrap_or_else(|e| panic!("{name}: {e}"))
        };

        // 1. RPG (TBG default + PG-7VM override)
        let rpg = load("rpg", r#"{"Damage":300,"Projectile":"superbwarfare:rpg_rocket_tbg","ExplosionDamage":150,"ExplosionRadius":11,"Velocity":4,"Magazine":1,"EmptyReloadTime":100,"RPM":120,"Gravity":0.03,"ProjectileLife":100,"GunType":"DirectLauncher","AmmoType":["superbwarfare:rpg_rocket_tbg",{"Ammo":"superbwarfare:rpg_rocket_standard","Projectile":"superbwarfare:rpg_rocket_standard","Override":{"Damage":450,"ExplosionDamage":40,"ExplosionRadius":5,"Velocity":6,"Gravity":0.015}}]}"#);
        assert_eq!(rpg.reload_ticks(), 100);
        assert_eq!(rpg.projectile, "superbwarfare:rpg_rocket_tbg");
        let mut g_rpg = GunState::new(rpg);
        assert_eq!(g_rpg.active_params().explosion_damage, 150.0);
        assert_eq!(g_rpg.active_params().explosion_radius, 11.0);
        assert!(g_rpg.cycle_mode());
        assert_eq!(g_rpg.active_params().label, "PG-7VM");
        assert_eq!(g_rpg.active_params().projectile, "superbwarfare:rpg_rocket_standard");
        assert_eq!(g_rpg.active_params().explosion_damage, 40.0);
        assert_eq!(g_rpg.active_params().explosion_radius, 5.0);
        assert_eq!(g_rpg.active_params().gravity, 0.015);
        g_rpg.pull_trigger();
        let s_rpg = g_rpg.tick().shot.expect("rpg fires");
        assert_eq!(s_rpg.damage, 450.0);
        assert_eq!(s_rpg.explosion_damage, 40.0);
        assert_eq!(s_rpg.explosion_radius, 5.0);
        assert_eq!(s_rpg.gravity, 0.015);

        // 2. M79
        let m79 = load("m_79", r#"{"Damage":100,"Projectile":"superbwarfare:gun_grenade","ExplosionDamage":80,"ExplosionRadius":5,"Velocity":3.75,"Magazine":1,"EmptyReloadTime":64,"RPM":180,"GunType":"CurvedLauncher","AmmoType":"superbwarfare:grenade_40mm"}"#);
        assert_eq!(m79.reload_ticks(), 64);
        let mut g_m79 = GunState::new(m79);
        g_m79.pull_trigger();
        let s_m79 = g_m79.tick().shot.expect("m79 fires");
        assert_eq!(s_m79.explosion_damage, 80.0);
        assert_eq!(s_m79.explosion_radius, 5.0);
        let p_m79 = OrdnanceParams::for_gun(OrdnanceKind::Grenade40mm, g_m79.data(), &s_m79);
        assert_eq!(p_m79.explosion_radius, 5.0);

        // 3. Igla 9K38
        let igla = load("igla_9k38", r#"{"DefaultZoom":2.5,"Magazine":1,"EmptyReloadTime":88,"Damage":260,"ExplosionDamage":90,"ExplosionRadius":6,"SeekTime":30,"SeekAngle":20,"SeekRange":384,"GunType":"DirectLauncher","AmmoType":"superbwarfare:medium_anti_air_missile","Projectile":"superbwarfare:igla_9k38_missile","ProjectileLife":300}"#);
        assert_eq!(igla.reload_ticks(), 88);
        assert_eq!((igla.seek_time, igla.seek_angle, igla.seek_range), (30, 20.0, 384.0));

        // 4. Javelin (Dir / Top modes)
        let javelin = load("javelin", r#"{"DefaultZoom":3,"Magazine":1,"EmptyReloadTime":78,"Damage":650,"ExplosionDamage":120,"ExplosionRadius":9,"SeekTime":20,"SeekAngle":10,"SeekRange":256,"GunType":"DirectLauncher","Projectile":"superbwarfare:javelin_missile","ProjectileLife":300,"AvailableFireModes":["Dir","Top"],"AmmoType":"superbwarfare:javelin_missile"}"#);
        assert_eq!(javelin.reload_ticks(), 78);
        assert_eq!((javelin.seek_time, javelin.seek_angle, javelin.seek_range), (20, 10.0, 256.0));
        let mut g_jav = GunState::new(javelin);
        assert!(g_jav.cycle_mode());

        // 5. Super Star Shooter
        let sss = load("super_star_shooter", r#"{"Damage":60,"ExplosionDamage":45,"Projectile":"superbwarfare:super_star_projectile","Velocity":3,"Magazine":300,"EmptyReloadTime":111,"RPM":300,"Gravity":0,"DefaultFireMode":"Auto","AvailableFireModes":"Auto","GunType":"DirectLauncher","AmmoType":"100 minecraft:nether_star"}"#);
        assert_eq!(sss.capacity(), 300);
        assert_eq!(sss.max_energy, 0);
        assert!(!sss.no_magazine);
        assert_eq!(sss.reload_ticks(), 111);
        let mut g_sss = GunState::new(sss);
        g_sss.pull_trigger();
        let s_sss = g_sss.tick().shot.expect("super star fires");
        assert_eq!(g_sss.ammo(), 299);
        assert!(g_sss.start_reload());
        assert_eq!(g_sss.reload_ticks_left(), 111);
        let p_sss = OrdnanceParams::for_gun(OrdnanceKind::SuperStar, g_sss.data(), &s_sss);
        assert_eq!(p_sss.explosion_radius, 3.0);

        // 6. Secondary Cataclysm
        let cat = load("secondary_cataclysm", r#"{"MaxEnergy":24000,"Damage":80,"ExplosionDamage":50,"ExplosionRadius":5,"Velocity":3.75,"Magazine":8,"ReloadTypes":["Iterative"],"PrepareTime":31,"IterativeTime":18,"FinishTime":22,"RPM":300,"Projectile":"superbwarfare:gun_grenade","GunType":"CurvedLauncher","AmmoType":["superbwarfare:grenade_40mm",{"Ammo":"@ShotgunAmmo","AmmoSlot":"Default","Projectile":"superbwarfare:projectile","Override":{"Damage":10,"BypassesArmor":0.2,"ExplosionDamage":0,"ProjectileAmount":6,"Velocity":10}},{"AmmoSlot":"Melee","Override":{"ProjectileAmount":0}}]}"#);
        assert_eq!(cat.capacity(), 8);
        assert_eq!(cat.max_energy, 0);
        assert!(cat.is_iterative_reload());
        let mut g_cat = GunState::new(cat);
        assert_eq!(g_cat.active_params().projectile, "superbwarfare:gun_grenade");
        g_cat.pull_trigger();
        let s_cat = g_cat.tick().shot.expect("cat fires");
        assert_eq!(s_cat.explosion_damage, 50.0);
        g_cat.release_trigger();
        assert!(g_cat.start_reload());
        assert!(g_cat.is_iterative_reloading());
        assert!(g_cat.cycle_mode());
        assert_eq!(g_cat.active_params().label, "SHOTGUN");
        assert_eq!(g_cat.active_params().projectile, "superbwarfare:projectile");
        assert_eq!(g_cat.active_params().pellets, 6);
        assert_eq!(g_cat.active_params().explosion_damage, 0.0);
    }

    #[test]
    fn all_40_guns_in_manifest_parse_without_error() {
        use serde::Deserialize;
        use std::path::Path;
        use super::super::gun::GunState;
        use super::super::sbw_json::SbwGunJson;

        #[derive(Deserialize)]
        struct Entry {
            id: String,
            data: SbwGunJson,
        }

        let manifest_path = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../mod/api/data/guns_manifest.json"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("data/guns_manifest.json"),
        ]
        .into_iter()
        .find(|p| p.exists())
        .expect("guns_manifest.json bulunamali");
        let text = std::fs::read_to_string(&manifest_path).expect("guns_manifest.json okunmali");
        let entries: Vec<Entry> = serde_json::from_str(&text).expect("tum manifest SbwGunJson olarak parse edilmeli");
        assert_eq!(entries.len(), 42); // 40 + bocek, taser (Faz 5)
        for e in entries {
            let g = e.data.to_gun_data();
            assert!(g.capacity() >= 1, "{} capacity", e.id);
            assert!(g.reload_ticks() >= 1, "{} reload_ticks", e.id);
            let state = GunState::new(g);
            assert!(!state.active_params().ammo_type.is_empty() || e.id == "repair_tool", "{}", e.id);
        }
    }
}
