//! Mermi balistigi: hitscan DEGIL, her tick `vel` kadar ilerleyen hizli mermi.
//!
//! Saf Rust, Horizon'a bagimli degil. Dunya `BallisticWorld` trait'i ile soyutlanir.
//! Dosyalar arasi `super::` kullanilir (bkz. lib.rs notu).
//!
//! Orijinale gore (SBW b98dc7e, kayitlar/13-sbw-balistik-dogrulama.md):
//!  - `Velocity` blok/tick; hasar o anki hizla olceklenir: `damage * clamp(|v|/velocity, 0, 1)`
//!    (`ProjectileEntity.kt:771`).
//!  - Her tick: hareket, `vel.y -= gravity` (`:527`), `tickCount > life` ise yok olur (`:529`),
//!    sivi icindeyse `vel *= clamp(UnderwaterMotionScale, 0, 1)` (`:550-553`). Havada surtunme yok.
//!  - Kafa: `goz-0.25 < y < goz+0.3`, bacak: `y < 0.33*boy` (y entity tabanina gore, `:368-376`); kafa oncelikli.
//!  - Mesafe azalmasi: `1/(1+rate*max(0, d-min))`, d = hedef ile atan arasi (`LivingEventHandler.kt:200,254`).
//!  - BypassesArmor orani: `damage*rate` mutlak, `damage*(1-rate)` normal (`ProjectileEntity.kt:966-1003`).
//! DOGRULANMADI: goz yuksekligi verilmezse `0.85*boy` (vanilla Entity varsayilani) tahmini.
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

use super::data::{DamageReduce, GunData};

pub use super::data::{DEFAULT_GRAVITY, DEFAULT_HEADSHOT, DEFAULT_LEG_SHOT, DEFAULT_PROJECTILE_LIFE, DEFAULT_UNDERWATER_MOTION_SCALE};
pub use super::spread::apply_spread;

/// Kafa bolgesi goz yuksekliginin bu kadar altindan baslar (`ProjectileEntity.kt:372`).
pub const HEAD_BELOW_EYE: f64 = 0.25;
/// Kafa bolgesi goz yuksekliginin bu kadar ustunde biter.
pub const HEAD_ABOVE_EYE: f64 = 0.3;
/// Bacak bolgesi: boyun bu oraninin alti (`:375`).
pub const LEG_HEIGHT_RATIO: f64 = 0.33;
/// DOGRULANMADI: goz yuksekligi yoksa tahmini (vanilla `Entity` varsayilani `boy*0.85`).
pub const EYE_HEIGHT_RATIO_GUESS: f64 = 0.85;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// Birim vektor; sifir vektorde sifir doner.
    pub fn normalize(self) -> Vec3 {
        let l = self.length();
        if l > 1e-12 { self * (1.0 / l) } else { Vec3::ZERO }
    }
    fn axis(self, i: usize) -> f64 {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }
    fn with_axis(i: usize, v: f64) -> Vec3 {
        match i {
            0 => Vec3::new(v, 0.0, 0.0),
            1 => Vec3::new(0.0, v, 0.0),
            _ => Vec3::new(0.0, 0.0, v),
        }
    }
    fn min(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    fn max(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl AddAssign for Vec3 {
    fn add_assign(&mut self, o: Vec3) {
        *self = *self + o;
    }
}
impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        self * -1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn new(a: Vec3, b: Vec3) -> Self {
        Self { min: a.min(b), max: a.max(b) }
    }
    pub fn inflate(&self, r: f64) -> Aabb {
        let d = Vec3::new(r, r, r);
        Aabb { min: self.min - d, max: self.max + d }
    }
    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }
    pub fn contains(&self, p: Vec3) -> bool {
        (0..3).all(|i| p.axis(i) >= self.min.axis(i) && p.axis(i) <= self.max.axis(i))
    }

    /// Slab yontemi: `origin + t*delta`, t in [0,1] segmenti ile kesisim.
    /// Doner: (giris t, giris yuzeyi normali). Baslangic kutu icindeyse t=0, normal sifir.
    pub fn segment_hit(&self, origin: Vec3, delta: Vec3) -> Option<(f64, Vec3)> {
        let mut t_enter = 0.0_f64;
        let mut t_exit = 1.0_f64;
        let mut normal = Vec3::ZERO;
        for i in 0..3 {
            let o = origin.axis(i);
            let d = delta.axis(i);
            let (lo, hi) = (self.min.axis(i), self.max.axis(i));
            if d.abs() < 1e-12 {
                if o < lo || o > hi {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / d;
            let (mut t0, mut t1) = ((lo - o) * inv, (hi - o) * inv);
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            if t0 > t_enter {
                t_enter = t0;
                normal = Vec3::with_axis(i, if d > 0.0 { -1.0 } else { 1.0 });
            }
            t_exit = t_exit.min(t1);
            if t_enter > t_exit {
                return None;
            }
        }
        Some((t_enter, normal))
    }

    /// Taban noktasi (`entity.position()`): x/z merkez, y alt yuz.
    pub fn feet(&self) -> Vec3 {
        Vec3::new((self.min.x + self.max.x) * 0.5, self.min.y, (self.min.z + self.max.z) * 0.5)
    }
}

/// Isabet bolgesi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitZone {
    Head,
    Body,
    Leg,
}

/// `rel_y`: isabet yuksekligi, entity tabanina gore. `eye_height`: tabana gore goz yuksekligi
/// (yoksa `EYE_HEIGHT_RATIO_GUESS * height`, DOGRULANMADI). `living` degilse hep `Body`.
/// Kafa ve bacak ayni anda saglanirsa kafa kazanir (orijinalde headshot dali once).
pub fn hit_zone(rel_y: f64, height: f64, eye_height: Option<f64>, living: bool) -> HitZone {
    if !living {
        return HitZone::Body;
    }
    let eye = eye_height.unwrap_or(EYE_HEIGHT_RATIO_GUESS * height);
    if eye - HEAD_BELOW_EYE < rel_y && rel_y < eye + HEAD_ABOVE_EYE {
        HitZone::Head
    } else if rel_y < LEG_HEIGHT_RATIO * height {
        HitZone::Leg
    } else {
        HitZone::Body
    }
}

/// Mermi motorunun dunyadan istedikleri.
pub trait BallisticWorld {
    /// `aabb` ile kesisen varliklar: (id, kutu).
    fn entities_near(&self, aabb: &Aabb) -> Vec<(u64, Aabb)>;
    fn block_solid(&self, x: i32, y: i32, z: i32) -> bool;
    /// Varligin MUTLAK goz yuksekligi (y). Yoksa `0.85*boy` tahmini (DOGRULANMADI).
    fn eye_y(&self, _id: u64) -> Option<f64> {
        None
    }
    /// `LivingEntity` mi? Degilse kafa/bacak yok (orijinal `entity is LivingEntity`).
    fn is_living(&self, _id: u64) -> bool {
        true
    }
    /// Konum sivi icinde mi (su/lav)? Varsayilan: hayir.
    fn in_liquid(&self, _x: f64, _y: f64, _z: f64) -> bool {
        false
    }
    /// Atanin su anki taban konumu (mesafe azalmasi icin). Yoksa `Bullet::origin` kullanilir.
    fn owner_pos(&self, _owner: u64) -> Option<Vec3> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StepResult {
    HitEntity {
        id: u64,
        zone: HitZone,
        point: Vec3,
        /// Toplam hasar = `damage_absolute + damage_normal`.
        damage: f64,
        /// `gunfire_absolute` (zirhi yok sayar) kismi: `damage * BypassesArmor`.
        damage_absolute: f64,
        /// Normal `gunfire` kismi: `damage * (1 - BypassesArmor)`.
        damage_normal: f64,
    },
    HitBlock { point: Vec3, normal: Vec3, block: (i32, i32, i32) },
    Alive,
    Expired,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bullet {
    pub pos: Vec3,
    /// Atis noktasi; mesafe azalmasinda atanin konumu bilinmiyorsa kullanilir.
    pub origin: Vec3,
    /// Blok/tick.
    pub vel: Vec3,
    /// Hasar olceklemesinin referans hizi (SBW `Velocity`), blok/tick. <= 0 ise olcekleme yok.
    pub velocity: f64,
    pub damage: f64,
    pub headshot_mult: f64,
    pub legshot_mult: f64,
    /// 0..1'e kirpilir.
    pub bypass_armor: f64,
    pub owner: u64,
    /// Gecen tick (orijinal `tickCount`).
    pub age: u32,
    /// `age > max_age` olunca yok olur (orijinal `lifeValue`).
    pub max_age: u32,
    pub gravity: f64,
    pub underwater_scale: f64,
    /// Kat edilen toplam yol, blok (bilgi amacli; hasari etkilemez).
    pub traveled: f64,
    pub damage_reduce: DamageReduce,
}

impl Bullet {
    /// `vel` uzunlugu referans hiz kabul edilir.
    pub fn new(pos: Vec3, vel: Vec3, damage: f64, headshot_mult: f64, owner: u64) -> Self {
        Self {
            pos,
            origin: pos,
            vel,
            velocity: vel.length(),
            damage,
            headshot_mult,
            legshot_mult: DEFAULT_LEG_SHOT,
            bypass_armor: 0.0,
            owner,
            age: 0,
            max_age: DEFAULT_PROJECTILE_LIFE,
            gravity: DEFAULT_GRAVITY,
            underwater_scale: DEFAULT_UNDERWATER_MOTION_SCALE,
            traveled: 0.0,
            damage_reduce: DamageReduce::default(),
        }
    }

    /// Silah verisinden; `dir` normalize edilir (spread onceden `spread.rs` ile uygulanmali).
    pub fn from_gun(data: &GunData, origin: Vec3, dir: Vec3, owner: u64) -> Self {
        let mut b = Self::new(origin, dir.normalize() * data.velocity, data.damage, data.headshot, owner);
        b.velocity = data.velocity;
        b.legshot_mult = data.leg_shot;
        b.bypass_armor = data.bypasses_armor;
        b.max_age = data.projectile_life;
        b.gravity = data.gravity;
        b.underwater_scale = data.underwater_motion_scale;
        b.damage_reduce = data.damage_reduce.clone();
        b
    }

    /// O anki hiza gore hasar carpani `clamp(|v|/velocity, 0, 1)`; `velocity <= 0` ise 1.
    pub fn speed_factor(&self) -> f64 {
        if self.velocity > 0.0 { (self.vel.length() / self.velocity).clamp(0.0, 1.0) } else { 1.0 }
    }

    /// Hedef-atan mesafesi `distance` iken bolge carpanli toplam hasar.
    pub fn damage_for(&self, zone: HitZone, distance: f64) -> f64 {
        let zone_mult = match zone {
            HitZone::Head => self.headshot_mult,
            HitZone::Leg => self.legshot_mult,
            HitZone::Body => 1.0,
        };
        self.damage * self.speed_factor() * zone_mult * self.damage_reduce.multiplier(distance)
    }

    /// Toplam hasari (mutlak, normal) olarak boler.
    pub fn split_armor(&self, damage: f64) -> (f64, f64) {
        let rate = self.bypass_armor.clamp(0.0, 1.0);
        (damage * rate, damage * (1.0 - rate))
    }

    /// Bir tick: bu tick'in segmentinde ilk blok/varlik carpismasini bul, yoksa ilerle.
    pub fn step(&mut self, world: &dyn BallisticWorld) -> StepResult {
        if self.age > self.max_age {
            return StepResult::Expired;
        }
        let start = self.pos;
        let delta = self.vel;
        let seg_len = delta.length();

        let block = first_solid_block(world, start, delta);
        let block_t = block.map(|(t, _, _)| t).unwrap_or(f64::INFINITY);

        let query = Aabb::new(start, start + delta).inflate(1.0);
        let mut best: Option<(f64, u64, Aabb)> = None;
        for (id, bb) in world.entities_near(&query) {
            if id == self.owner {
                continue;
            }
            if let Some((t, _)) = bb.segment_hit(start, delta) {
                if t <= block_t && best.is_none_or(|(bt, _, _)| t < bt) {
                    best = Some((t, id, bb));
                }
            }
        }

        if let Some((t, id, bb)) = best {
            let point = start + delta * t;
            let eye = world.eye_y(id).map(|e| e - bb.min.y);
            let zone = hit_zone(point.y - bb.min.y, bb.height(), eye, world.is_living(id));
            let shooter = world.owner_pos(self.owner).unwrap_or(self.origin);
            let distance = (bb.feet() - shooter).length();
            let damage = self.damage_for(zone, distance);
            let (damage_absolute, damage_normal) = self.split_armor(damage);
            self.pos = point;
            return StepResult::HitEntity { id, zone, point, damage, damage_absolute, damage_normal };
        }
        if let Some((t, normal, cell)) = block {
            let point = start + delta * t;
            self.pos = point;
            return StepResult::HitBlock { point, normal, block: cell };
        }

        self.pos = start + delta;
        self.traveled += seg_len;
        self.age += 1;
        self.vel.y -= self.gravity;
        if self.age > self.max_age {
            return StepResult::Expired;
        }
        if world.in_liquid(self.pos.x, self.pos.y, self.pos.z) {
            self.vel = self.vel * self.underwater_scale.clamp(0.0, 1.0);
        }
        StepResult::Alive
    }
}

/// Amanatides-Woo DDA: `origin + t*delta`, t in [0,1] segmentinin gectigi ilk dolu blok.
/// Doner: (t, yuzey normali, blok). Baslangic blogu doluysa t=0, normal = -hareket ekseni.
pub fn first_solid_block(world: &dyn BallisticWorld, origin: Vec3, delta: Vec3) -> Option<(f64, Vec3, (i32, i32, i32))> {
    let mut cell = [origin.x.floor() as i32, origin.y.floor() as i32, origin.z.floor() as i32];
    if world.block_solid(cell[0], cell[1], cell[2]) {
        let d = delta.normalize();
        let ax = (0..3).max_by(|&a, &b| d.axis(a).abs().total_cmp(&d.axis(b).abs())).unwrap_or(0);
        let n = if d.axis(ax) == 0.0 { Vec3::ZERO } else { Vec3::with_axis(ax, -d.axis(ax).signum()) };
        return Some((0.0, n, (cell[0], cell[1], cell[2])));
    }
    let mut step = [0i32; 3];
    let mut t_max = [f64::INFINITY; 3];
    let mut t_delta = [f64::INFINITY; 3];
    for i in 0..3 {
        let d = delta.axis(i);
        let o = origin.axis(i);
        if d > 0.0 {
            step[i] = 1;
            t_max[i] = ((cell[i] as f64 + 1.0) - o) / d;
            t_delta[i] = 1.0 / d;
        } else if d < 0.0 {
            step[i] = -1;
            t_max[i] = (cell[i] as f64 - o) / d;
            t_delta[i] = -1.0 / d;
        }
    }
    loop {
        let ax = if t_max[0] < t_max[1] {
            if t_max[0] < t_max[2] { 0 } else { 2 }
        } else if t_max[1] < t_max[2] {
            1
        } else {
            2
        };
        let t = t_max[ax];
        if !(t <= 1.0) {
            return None;
        }
        cell[ax] += step[ax];
        t_max[ax] += t_delta[ax];
        if world.block_solid(cell[0], cell[1], cell[2]) {
            return Some((t, Vec3::with_axis(ax, -step[ax] as f64), (cell[0], cell[1], cell[2])));
        }
    }
}

/// Deterministik RNG (splitmix64). Ayni seed ayni sapmalari verir.
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// [0, 1)
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::super::gun::GunState;
    use super::super::sbw_json;
    use super::*;

    #[derive(Default)]
    struct TestWorld {
        entities: Vec<(u64, Aabb)>,
        solid: Vec<(i32, i32, i32)>,
        eyes: Vec<(u64, f64)>,
        /// Bu y'nin altindaki her yer sivi.
        liquid_below: Option<f64>,
        owner: Option<Vec3>,
    }

    impl BallisticWorld for TestWorld {
        fn entities_near(&self, aabb: &Aabb) -> Vec<(u64, Aabb)> {
            self.entities
                .iter()
                .filter(|(_, b)| b.min.x <= aabb.max.x && b.max.x >= aabb.min.x && b.min.y <= aabb.max.y && b.max.y >= aabb.min.y && b.min.z <= aabb.max.z && b.max.z >= aabb.min.z)
                .copied()
                .collect()
        }
        fn block_solid(&self, x: i32, y: i32, z: i32) -> bool {
            self.solid.contains(&(x, y, z))
        }
        fn eye_y(&self, id: u64) -> Option<f64> {
            self.eyes.iter().find(|(i, _)| *i == id).map(|(_, e)| *e)
        }
        fn in_liquid(&self, _x: f64, y: f64, _z: f64) -> bool {
            self.liquid_below.is_some_and(|l| y < l)
        }
        fn owner_pos(&self, _owner: u64) -> Option<Vec3> {
            self.owner
        }
    }

    /// Oyuncu boyutu kutusu: ayaklar (x, 0, z), 0.6 x 1.8.
    fn player_at(x: f64, z: f64) -> Aabb {
        Aabb::new(Vec3::new(x - 0.3, 0.0, z - 0.3), Vec3::new(x + 0.3, 1.8, z + 0.3))
    }

    fn run(b: &mut Bullet, w: &TestWorld, max: u32) -> StepResult {
        for _ in 0..max {
            let r = b.step(w);
            if r != StepResult::Alive {
                return r;
            }
        }
        StepResult::Alive
    }

    fn flat(pos: Vec3, vel: Vec3, owner: u64) -> Bullet {
        let mut b = Bullet::new(pos, vel, 10.0, 2.0, owner);
        b.gravity = 0.0;
        b
    }

    fn zone_of(r: StepResult) -> HitZone {
        match r {
            StepResult::HitEntity { zone, .. } => zone,
            r => panic!("{r:?}"),
        }
    }

    #[test]
    fn straight_shot_hits_aabb() {
        let w = TestWorld { entities: vec![(7, player_at(20.0, 0.0))], ..Default::default() };
        let mut b = flat(Vec3::new(0.0, 1.0, 0.0), Vec3::new(3.0, 0.0, 0.0), 1);
        match run(&mut b, &w, 20) {
            StepResult::HitEntity { id, zone, point, damage, damage_absolute, damage_normal } => {
                assert_eq!(id, 7);
                assert_eq!(zone, HitZone::Body);
                assert!((point.x - 19.7).abs() < 1e-9, "{point:?}");
                assert_eq!(damage, 10.0);
                assert_eq!((damage_absolute, damage_normal), (0.0, 10.0));
            }
            r => panic!("{r:?}"),
        }
        // Iska: yandan gecen mermi
        let mut miss = flat(Vec3::new(0.0, 1.0, 5.0), Vec3::new(3.0, 0.0, 0.0), 1);
        assert_eq!(run(&mut miss, &w, 15), StepResult::Alive);
    }

    #[test]
    fn hit_zone_bounds() {
        // Goz 1.62 (oyuncu), boy 1.8: kafa (1.37, 1.92), bacak < 0.594
        let e = Some(1.62);
        assert_eq!(hit_zone(1.38, 1.8, e, true), HitZone::Head);
        assert_eq!(hit_zone(1.37, 1.8, e, true), HitZone::Body); // siniri dahil degil
        assert_eq!(hit_zone(1.79, 1.8, e, true), HitZone::Head);
        assert_eq!(hit_zone(1.0, 1.8, e, true), HitZone::Body);
        assert_eq!(hit_zone(0.59, 1.8, e, true), HitZone::Leg);
        assert_eq!(hit_zone(0.6, 1.8, e, true), HitZone::Body);
        // Canli degil: bolge yok
        assert_eq!(hit_zone(1.7, 1.8, e, false), HitZone::Body);
        // Goz yok: 0.85*1.8 = 1.53 -> kafa (1.28, 1.83)
        assert_eq!(hit_zone(1.3, 1.8, None, true), HitZone::Head);
        assert_eq!(hit_zone(1.25, 1.8, None, true), HitZone::Body);
        // Kucuk varlik: kafa ve bacak ayni anda -> kafa
        assert_eq!(hit_zone(0.1, 0.3, Some(0.2), true), HitZone::Head);
    }

    #[test]
    fn headshot_and_legshot_multipliers() {
        let mut w = TestWorld { entities: vec![(7, player_at(10.0, 0.0))], eyes: vec![(7, 1.62)], ..Default::default() };
        let mut b = flat(Vec3::new(0.0, 1.6, 0.0), Vec3::new(4.0, 0.0, 0.0), 1);
        match run(&mut b, &w, 10) {
            StepResult::HitEntity { zone, damage, .. } => {
                assert_eq!(zone, HitZone::Head);
                assert_eq!(damage, 20.0);
            }
            r => panic!("{r:?}"),
        }
        let mut b = flat(Vec3::new(0.0, 0.3, 0.0), Vec3::new(4.0, 0.0, 0.0), 1);
        match run(&mut b, &w, 10) {
            StepResult::HitEntity { zone, damage, .. } => {
                assert_eq!(zone, HitZone::Leg);
                assert_eq!(damage, 5.0); // varsayilan LegShot 0.5
            }
            r => panic!("{r:?}"),
        }
        // Goz yuksekligi mutlak: varlik y=10'da duruyorsa goz 11.62
        w.entities = vec![(7, Aabb::new(Vec3::new(9.7, 10.0, -0.3), Vec3::new(10.3, 11.8, 0.3)))];
        w.eyes = vec![(7, 11.62)];
        let mut b = flat(Vec3::new(0.0, 11.5, 0.0), Vec3::new(4.0, 0.0, 0.0), 1);
        assert_eq!(zone_of(run(&mut b, &w, 10)), HitZone::Head);
        // AK-47 verisiyle carpan 2
        let d = sbw_json::load_gun(include_str!("fixtures/ak_47.json")).unwrap();
        let b = Bullet::from_gun(&d, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 1);
        assert_eq!(b.headshot_mult, 2.0);
        assert_eq!(b.legshot_mult, 0.5);
        assert!((b.vel.x - 36.0).abs() < 1e-9);
    }

    #[test]
    fn bypasses_armor_splits_damage() {
        let d = sbw_json::load_gun(include_str!("fixtures/ak_47.json")).unwrap(); // BypassesArmor 0.2, Damage 9
        let w = TestWorld { entities: vec![(7, player_at(20.0, 0.0))], eyes: vec![(7, 1.62)], ..Default::default() };
        let mut b = Bullet::from_gun(&d, Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 1);
        b.gravity = 0.0;
        match run(&mut b, &w, 5) {
            StepResult::HitEntity { damage, damage_absolute, damage_normal, .. } => {
                assert!((damage - 9.0).abs() < 1e-9, "{damage}");
                assert!((damage_absolute - 1.8).abs() < 1e-9);
                assert!((damage_normal - 7.2).abs() < 1e-9);
            }
            r => panic!("{r:?}"),
        }
        let mut b = flat(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 1);
        b.bypass_armor = 1.7; // 0..1'e kirpilir
        assert_eq!(b.split_armor(10.0), (10.0, 0.0));
        b.bypass_armor = -1.0;
        assert_eq!(b.split_armor(10.0), (0.0, 10.0));
    }

    #[test]
    fn damage_scales_with_current_speed() {
        let mut b = flat(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 1);
        assert_eq!(b.speed_factor(), 1.0);
        b.vel = Vec3::new(5.0, 0.0, 0.0);
        assert_eq!(b.speed_factor(), 0.5);
        assert_eq!(b.damage_for(HitZone::Body, 0.0), 5.0);
        b.vel = Vec3::new(20.0, 0.0, 0.0);
        assert_eq!(b.speed_factor(), 1.0); // ust sinir 1
        b.velocity = 0.0;
        assert_eq!(b.speed_factor(), 1.0);
    }

    #[test]
    fn damage_reduce_uses_shooter_target_distance() {
        // Rifle: 1/(1+0.005*(d-50)). Hedef 150 blokta -> 1/1.5
        let mut w = TestWorld { entities: vec![(7, player_at(150.0, 0.0))], owner: Some(Vec3::ZERO), ..Default::default() };
        let mut b = flat(Vec3::new(0.0, 1.0, 0.0), Vec3::new(20.0, 0.0, 0.0), 1);
        b.damage_reduce = DamageReduce::of_type("Rifle");
        match run(&mut b, &w, 20) {
            StepResult::HitEntity { damage, .. } => assert!((damage - 10.0 / 1.5).abs() < 1e-9, "{damage}"),
            r => panic!("{r:?}"),
        }
        // Atan ilerlemisse onun konumu kullanilir (mermi yolu degil): 100 blok -> 1/1.25
        w.owner = Some(Vec3::new(50.0, 0.0, 0.0));
        let mut b = flat(Vec3::new(0.0, 1.0, 0.0), Vec3::new(20.0, 0.0, 0.0), 1);
        b.damage_reduce = DamageReduce::of_type("Rifle");
        match run(&mut b, &w, 20) {
            StepResult::HitEntity { damage, .. } => assert!((damage - 10.0 / 1.25).abs() < 1e-9, "{damage}"),
            r => panic!("{r:?}"),
        }
    }

    #[test]
    fn damage_reduce_table_and_formula() {
        let cases = [("Rifle", 0.005, 50.0), ("Shotgun", 0.05, 10.0), ("Sniper", 0.0005, 100.0), ("Heavy", 0.0003, 150.0), ("Handgun", 0.03, 20.0), ("Smg", 0.02, 20.0)];
        for (k, rate, min) in cases {
            let r = DamageReduce::of_type(k);
            assert_eq!(r.values(), (rate, min), "{k}");
            assert_eq!(r.multiplier(min), 1.0);
            assert_eq!(r.multiplier(0.0), 1.0);
            let m = r.multiplier(min + 100.0);
            assert!((m - 1.0 / (1.0 + rate * 100.0)).abs() < 1e-12);
        }
        // Alt sinir yok
        assert!(DamageReduce::of_type("Shotgun").multiplier(1e6) < 1e-3);
        // Type yoksa Rate/MinDistance
        let r = DamageReduce { kind: None, rate: 0.1, min_distance: 5.0 };
        assert!((r.multiplier(15.0) - 0.5).abs() < 1e-12);
        assert_eq!(DamageReduce::default().multiplier(1e6), 1.0);
    }

    #[test]
    fn wall_stops_bullet() {
        let w = TestWorld { entities: vec![(7, player_at(20.0, 0.0))], solid: vec![(10, 1, 0)], ..Default::default() };
        let mut b = flat(Vec3::new(0.0, 1.5, 0.5), Vec3::new(3.0, 0.0, 0.0), 1);
        match run(&mut b, &w, 20) {
            StepResult::HitBlock { point, normal, block } => {
                assert_eq!(block, (10, 1, 0));
                assert!((point.x - 10.0).abs() < 1e-9);
                assert_eq!(normal, Vec3::new(-1.0, 0.0, 0.0));
            }
            r => panic!("{r:?}"),
        }
        // Capraz gidiste de DDA blogu kacirmaz (kose atlama yok).
        let w = TestWorld { solid: vec![(5, 5, 5)], ..Default::default() };
        let mut b = flat(Vec3::new(0.5, 0.5, 0.5), Vec3::new(2.0, 2.0, 2.0), 1);
        assert!(matches!(run(&mut b, &w, 10), StepResult::HitBlock { block: (5, 5, 5), .. }));
    }

    #[test]
    fn does_not_hit_owner() {
        // Sahibi kutunun icinden atis yapiyor; ondan sonra baska varlik var.
        let w = TestWorld { entities: vec![(1, player_at(0.0, 0.0)), (2, player_at(8.0, 0.0))], ..Default::default() };
        let mut b = flat(Vec3::new(0.0, 1.62, 0.0), Vec3::new(3.0, 0.0, 0.0), 1);
        assert!(matches!(run(&mut b, &w, 10), StepResult::HitEntity { id: 2, .. }));
    }

    #[test]
    fn expires_after_life() {
        // Orijinal: hareket, sonra `tickCount > life` ise yok. life=4 -> 5 hareket.
        let w = TestWorld::default();
        let mut b = flat(Vec3::new(0.0, 100.0, 0.0), Vec3::new(5.0, 0.0, 0.0), 1);
        b.max_age = 4;
        for _ in 0..4 {
            assert_eq!(b.step(&w), StepResult::Alive);
        }
        assert_eq!(b.step(&w), StepResult::Expired);
        assert_eq!(b.step(&w), StepResult::Expired);
        assert!((b.traveled - 25.0).abs() < 1e-9);
    }

    #[test]
    fn gun_defaults_gravity_and_life() {
        let d = sbw_json::load_gun(r#"{"Damage": 5}"#).unwrap();
        assert_eq!(d.velocity, 0.0);
        assert_eq!(d.gravity, 0.03);
        assert_eq!(d.projectile_life, 400);
        let b = Bullet::from_gun(&d, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 1);
        assert_eq!(b.vel, Vec3::ZERO);
        assert_eq!((b.gravity, b.max_age), (0.03, 400));
        let d = sbw_json::load_gun(r#"{"Velocity": 10, "Gravity": 0.05, "ProjectileLife": 60}"#).unwrap();
        let mut b = Bullet::from_gun(&d, Vec3::new(0.0, 100.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 1);
        assert_eq!((b.gravity, b.max_age), (0.05, 60));
        let w = TestWorld::default();
        b.step(&w);
        assert!((b.vel.y + 0.05).abs() < 1e-12);
        b.step(&w);
        // y: 100 -> 100 -> 99.95 (yercekimi hareketten SONRA eklenir)
        assert!((b.pos.y - 99.95).abs() < 1e-12, "{:?}", b.pos);
        // Havada surtunme yok
        assert_eq!(b.vel.x, 10.0);
    }

    #[test]
    fn liquid_slows_bullet() {
        let w = TestWorld { liquid_below: Some(50.0), ..Default::default() };
        let mut b = flat(Vec3::new(0.0, 40.0, 0.0), Vec3::new(4.0, 0.0, 0.0), 1);
        b.step(&w);
        assert!((b.vel.x - 3.0).abs() < 1e-12); // 0.75
        b.step(&w);
        assert!((b.vel.x - 2.25).abs() < 1e-12);
        b.underwater_scale = 1.5; // 0..1'e kirpilir
        b.step(&w);
        assert!((b.vel.x - 2.25).abs() < 1e-12);
        // Sivi disinda degismez
        let mut b = flat(Vec3::new(0.0, 60.0, 0.0), Vec3::new(4.0, 0.0, 0.0), 1);
        b.step(&w);
        assert_eq!(b.vel.x, 4.0);
    }

    #[test]
    fn empty_magazine_reload_uses_empty_reload_time() {
        let d = sbw_json::load_gun(include_str!("fixtures/ak_47.json")).unwrap();
        assert_eq!(d.empty_reload_time, Some(65));
        assert_eq!(d.damage_reduce.kind.as_deref(), Some("Rifle"));
        let mut g = GunState::new(d);
        g.pull_trigger();
        let mut shots = 0;
        let mut started = false;
        for _ in 0..200 {
            let o = g.tick();
            shots += o.shot.is_some() as u32;
            if o.reload_started {
                started = true;
                break;
            }
        }
        assert!(started);
        assert_eq!(shots, 30);
        assert_eq!(g.reload_ticks_left(), 65);
        // Kismi sarjorde normal sure
        let mut g = GunState::new(sbw_json::load_gun(include_str!("fixtures/ak_47.json")).unwrap());
        g.pull_trigger();
        g.tick();
        g.release_trigger();
        assert!(g.start_reload());
        assert_eq!(g.reload_ticks_left(), 52);
    }
}
