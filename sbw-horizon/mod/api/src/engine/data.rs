//! `GunData`: Superb Warfare'in PascalCase JSON silah verisi.
//!
//! Orijinal: `J/data/gun/DefaultGunData.kt` (SBW 0.8.10-snapshot, b98dc7e). Varsayilanlar oradan:
//! Velocity 0 (`:73`), Headshot 1.5 (`:70`), Gravity 0.03 (`:246`), ProjectileLife 400 (`:328`),
//! BypassesArmor 0 (`:174`), Weight 1.0 (`:140`), UnderwaterMotionScale 0.75 (`:367`),
//! RecoilX/RecoilY 0 (`:38-40`). ZoomSpreadRate 0.05 (bkz. kayitlar/13).
//! `LegShot` gun JSON'unda YOK: mermi alaninin varsayilani `legShotValue = 0.5f` (`ProjectileEntity.kt:83`),
//! silahtan set edilmiyor. Burada opsiyonel JSON alani olarak acildi.
//! (Spread, RecoilPitch, RecoilYaw, BurstCount, FireModes) eski iskeletin alanlari: `hello_gun.json` icin korunur.
//! Bilinmeyen alanlar yok sayilir.
use serde::Deserialize;

/// Atis modu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum FireMode {
    #[default]
    #[serde(alias = "Semi", alias = "semi", alias = "SEMI")]
    Semi,
    #[serde(alias = "Burst", alias = "burst", alias = "BURST")]
    Burst,
    #[serde(alias = "Auto", alias = "auto", alias = "AUTO")]
    Auto,
}

/// SBW `DamageReduce` (`J/data/gun/DamageReduce.kt`). `Type` yazildiysa tablo, yoksa `Rate`/`MinDistance`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DamageReduce {
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    #[serde(rename = "Rate")]
    pub rate: f64,
    #[serde(rename = "MinDistance")]
    pub min_distance: f64,
}

impl DamageReduce {
    /// `ReduceType` tablosu (`DamageReduce.kt:33-50`): (rate, minDistance).
    pub fn type_values(kind: &str) -> Option<(f64, f64)> {
        Some(match kind {
            "Shotgun" => (0.05, 10.0),
            "Sniper" => (0.0005, 100.0),
            "Heavy" => (0.0003, 150.0),
            "Handgun" => (0.03, 20.0),
            "Rifle" => (0.005, 50.0),
            "Smg" => (0.02, 20.0),
            "Empty" => (0.0, 0.0),
            _ => return None,
        })
    }

    pub fn of_type(kind: &str) -> Self {
        Self { kind: Some(kind.to_string()), ..Self::default() }
    }

    /// (rate, minDistance). Bilinmeyen `Type` adi: orijinalde serde hatasi; burada `Rate`/`MinDistance`'a duser.
    pub fn values(&self) -> (f64, f64) {
        self.kind.as_deref().and_then(Self::type_values).unwrap_or((self.rate, self.min_distance))
    }

    /// `LivingEventHandler.kt:254-255`: `1 / (1 + rate * max(0, d - minDistance))`. Alt sinir yok.
    pub fn multiplier(&self, distance: f64) -> f64 {
        let (rate, min) = self.values();
        1.0 / (1.0 + rate * (distance - min).max(0.0))
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct GunData {
    #[serde(rename = "Damage")]
    pub damage: f64,
    /// Dakikadaki atis.
    #[serde(rename = "RPM")]
    pub rpm: f64,
    /// Sarjor kapasiteleri. Ilk eleman varsayilan sarjor. Bos ise 30.
    #[serde(rename = "Magazine")]
    pub magazine: Vec<u32>,
    /// Normal reload asamalari, tick. Toplam sure = elemanlarin toplami. Bos ise 40.
    #[serde(rename = "NormalReloadTime")]
    pub normal_reload_time: Vec<u32>,
    #[serde(rename = "DefaultFireMode")]
    pub default_fire_mode: FireMode,
    /// Izinli modlar (bos ise yalniz DefaultFireMode).
    #[serde(rename = "FireModes")]
    pub fire_modes: Vec<FireMode>,
    #[serde(rename = "BurstCount")]
    pub burst_count: u32,
    /// SBW `Spread`: derece (bkz. `spread.rs`).
    #[serde(rename = "Spread")]
    pub spread: f64,
    /// Atis basina dikey tepme (gun.rs). SBW JSON'unda `RecoilX`'ten gelir (birimsiz katsayi).
    #[serde(rename = "RecoilPitch")]
    pub recoil_pitch: f64,
    /// Atis basina yatay tepme (gun.rs). SBW JSON'unda `RecoilY`'den gelir (birimsiz katsayi).
    #[serde(rename = "RecoilYaw")]
    pub recoil_yaw: f64,
    /// SBW `RecoilX`: DIKEY (pitch) katsayisi, `recoil.rs` formullerinde kullanilir.
    #[serde(rename = "RecoilX")]
    pub recoil_x: f64,
    /// SBW `RecoilY`: YATAY (yaw) katsayisi.
    #[serde(rename = "RecoilY")]
    pub recoil_y: f64,
    /// SBW `Weight` (tepme sonumu `4/(w+4)`).
    #[serde(rename = "Weight")]
    pub weight: f64,
    /// SBW `ZoomSpreadRate`: tam nisanda spread carpani.
    #[serde(rename = "ZoomSpreadRate")]
    pub zoom_spread_rate: f64,
    /// Mermi hizi, blok/tick (SBW `Velocity`). Yoksa 0.
    #[serde(rename = "Velocity")]
    pub velocity: f64,
    /// Kafa vurusu carpani (SBW `Headshot`).
    #[serde(rename = "Headshot")]
    pub headshot: f64,
    /// Bacak vurusu carpani (mermi varsayilani 0.5).
    #[serde(rename = "LegShot")]
    pub leg_shot: f64,
    /// Tick basina yercekimi, blok/tick^2 (SBW `Gravity`).
    #[serde(rename = "Gravity")]
    pub gravity: f64,
    /// Mermi omru, tick (SBW `ProjectileLife`).
    #[serde(rename = "ProjectileLife")]
    pub projectile_life: u32,
    /// Sivi icinde her tick hiz carpani (SBW `UnderwaterMotionScale`, 0..1'e kirpilir).
    #[serde(rename = "UnderwaterMotionScale")]
    pub underwater_motion_scale: f64,
    /// Zirh delme ORANI 0..1 (SBW `BypassesArmor`).
    #[serde(rename = "BypassesArmor")]
    pub bypasses_armor: f64,
    /// Bos sarjorden reload suresi, tick (SBW `EmptyReloadTime`). Yoksa normal sure.
    #[serde(rename = "EmptyReloadTime")]
    pub empty_reload_time: Option<u32>,
    /// SBW `DamageReduce`.
    #[serde(rename = "DamageReduce")]
    pub damage_reduce: DamageReduce,
    /// Varsayilan nisan (ADS) zoom carpani (SBW `DefaultZoom`).
    #[serde(rename = "DefaultZoom")]
    pub default_zoom: f64,
    /// En dusuk zoom carpani (SBW `MinZoom`).
    #[serde(rename = "MinZoom")]
    pub min_zoom: f64,
    /// En yuksek zoom carpani (SBW `MaxZoom`).
    #[serde(rename = "MaxZoom")]
    pub max_zoom: f64,
    /// Ses yayin yaricapi (SBW `SoundRadius`).
    #[serde(rename = "SoundRadius")]
    pub sound_radius: f64,
    #[serde(rename = "GunType")]
    pub gun_type: String,
    #[serde(rename = "ProjectileAmount")]
    pub projectile_amount: u32,
    #[serde(rename = "BurstCooldown")]
    pub burst_cooldown: u32,
    #[serde(rename = "BoltActionTime")]
    pub bolt_action_time: u32,
    #[serde(rename = "IterativeTime")]
    pub iterative_time: u32,
    #[serde(rename = "IterativeAmmoLoadTime")]
    pub iterative_ammo_load_time: u32,
    #[serde(rename = "PrepareTime")]
    pub prepare_time: u32,
    #[serde(rename = "PrepareLoadTime")]
    pub prepare_load_time: u32,
    #[serde(rename = "PrepareEmptyTime")]
    pub prepare_empty_time: u32,
    #[serde(rename = "FinishTime")]
    pub finish_time: u32,
    #[serde(rename = "ReloadTypes")]
    pub reload_types: Vec<String>,
    #[serde(rename = "HeatPerShoot")]
    pub heat_per_shoot: f64,
    #[serde(rename = "ShootDelay")]
    pub shoot_delay: u32,
    #[serde(rename = "AutoReload")]
    pub auto_reload: bool,
    #[serde(rename = "AmmoType")]
    pub ammo_type: String,
    #[serde(rename = "AmmoCostPerShoot")]
    pub ammo_cost_per_shoot: u32,
    #[serde(rename = "MaxEnergy")]
    pub max_energy: u32,
    #[serde(rename = "Projectile")]
    pub projectile: String,
    #[serde(rename = "ExplosionDamage")]
    pub explosion_damage: f64,
    #[serde(rename = "ExplosionRadius")]
    pub explosion_radius: f64,
    #[serde(rename = "SeekTime")]
    pub seek_time: u32,
    #[serde(rename = "SeekAngle")]
    pub seek_angle: f64,
    #[serde(rename = "SeekRange")]
    pub seek_range: f64,
    pub no_magazine: bool,
    pub mode_overrides: Vec<FireModeOverride>,
}

/// Gelismis atis modu / alternatif muhimmat gecersiz kilmasi (`ql_1031`, `trachelium`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FireModeOverride {
    pub name: String,
    pub mode: FireMode,
    pub damage: Option<f64>,
    pub rpm: Option<f64>,
    pub spread: Option<f64>,
    pub recoil_x: Option<f64>,
    pub recoil_y: Option<f64>,
    pub velocity: Option<f64>,
    pub headshot: Option<f64>,
    pub bypasses_armor: Option<f64>,
    pub heat_per_shoot: Option<f64>,
    pub shoot_delay: Option<u32>,
    pub clear_hold_after_shoot: bool,
    pub ammo_cost: Option<u32>,
    pub projectile_amount: Option<u32>,
    pub sound_radius: Option<f64>,
    pub sound_key: Option<String>,
    pub ammo_type: Option<String>,
    pub explosion_damage: Option<f64>,
    pub explosion_radius: Option<f64>,
    pub gravity: Option<f64>,
    pub projectile: Option<String>,
}

pub const DEFAULT_HEADSHOT: f64 = 1.5;
pub const DEFAULT_LEG_SHOT: f64 = 0.5;
pub const DEFAULT_GRAVITY: f64 = 0.03;
pub const DEFAULT_PROJECTILE_LIFE: u32 = 400;
pub const DEFAULT_UNDERWATER_MOTION_SCALE: f64 = 0.75;
pub const DEFAULT_WEIGHT: f64 = 1.0;
pub const DEFAULT_ZOOM_SPREAD_RATE: f64 = 0.05;
pub const DEFAULT_SOUND_RADIUS: f64 = 14.0;

impl Default for GunData {
    fn default() -> Self {
        Self {
            damage: 5.0,
            rpm: 600.0,
            magazine: Vec::new(),
            normal_reload_time: Vec::new(),
            default_fire_mode: FireMode::Semi,
            fire_modes: Vec::new(),
            burst_count: 3,
            spread: 0.0,
            recoil_pitch: 1.0,
            recoil_yaw: 0.3,
            recoil_x: 0.0,
            recoil_y: 0.0,
            weight: DEFAULT_WEIGHT,
            zoom_spread_rate: DEFAULT_ZOOM_SPREAD_RATE,
            velocity: 0.0,
            headshot: DEFAULT_HEADSHOT,
            leg_shot: DEFAULT_LEG_SHOT,
            gravity: DEFAULT_GRAVITY,
            projectile_life: DEFAULT_PROJECTILE_LIFE,
            underwater_motion_scale: DEFAULT_UNDERWATER_MOTION_SCALE,
            bypasses_armor: 0.0,
            empty_reload_time: None,
            damage_reduce: DamageReduce::default(),
            default_zoom: 0.0,
            min_zoom: 0.0,
            max_zoom: 0.0,
            sound_radius: DEFAULT_SOUND_RADIUS,
            gun_type: String::new(),
            projectile_amount: 1,
            burst_cooldown: 0,
            bolt_action_time: 0,
            iterative_time: 0,
            iterative_ammo_load_time: 0,
            prepare_time: 0,
            prepare_load_time: 0,
            prepare_empty_time: 0,
            finish_time: 0,
            reload_types: Vec::new(),
            heat_per_shoot: 0.0,
            shoot_delay: 0,
            auto_reload: false,
            ammo_type: "@RifleAmmo".to_string(),
            ammo_cost_per_shoot: 1,
            max_energy: 0,
            projectile: String::new(),
            explosion_damage: 0.0,
            explosion_radius: 0.0,
            seek_time: 0,
            seek_angle: 0.0,
            seek_range: 0.0,
            no_magazine: false,
            mode_overrides: Vec::new(),
        }
    }
}

impl GunData {
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Varsayilan sarjor kapasitesi (en az 1).
    pub fn capacity(&self) -> u32 {
        self.magazine.first().copied().unwrap_or(30).max(1)
    }

    /// Toplam reload suresi, tick (en az 1).
    pub fn reload_ticks(&self) -> u32 {
        let sum: u32 = self.normal_reload_time.iter().sum();
        if self.normal_reload_time.is_empty() {
            self.empty_reload_time.unwrap_or(40).max(1)
        } else {
            sum.max(1)
        }
    }

    /// Reload suresi; `empty` (sarjor bos) ise ve `EmptyReloadTime` varsa o kullanilir.
    pub fn reload_ticks_for(&self, empty: bool) -> u32 {
        match (empty, self.empty_reload_time) {
            (true, Some(t)) => t.max(1),
            _ => self.reload_ticks(),
        }
    }

    /// Iki atis arasi tick (kesirli; 20 tick/sn). RPM <= 0 ise 20 tick.
    pub fn shot_interval_ticks(&self) -> f64 {
        if self.rpm <= 0.0 { 20.0 } else { 1200.0 / self.rpm }
    }

    /// Izinli modlar; varsayilan her zaman icinde ve ilk sirada.
    pub fn modes(&self) -> Vec<FireMode> {
        let mut modes = vec![self.default_fire_mode];
        for m in &self.fire_modes {
            if !modes.contains(m) {
                modes.push(*m);
            }
        }
        modes
    }

    /// ADS zoom carpani: DefaultZoom > 1 ise onu, degilse MinZoom > 1 ise onu, yoksa 1.25.
    pub fn ads_zoom(&self) -> f64 {
        if self.default_zoom > 1.0 {
            self.default_zoom
        } else if self.min_zoom > 1.0 {
            self.min_zoom
        } else {
            1.25
        }
    }

    pub fn is_shotgun(&self) -> bool {
        self.gun_type == "Shotgun" || self.projectile_amount > 1
    }

    pub fn is_iterative_reload(&self) -> bool {
        self.iterative_time > 0 || self.reload_types.iter().any(|t| t == "Iterative")
    }

    pub fn has_clip_reload(&self) -> bool {
        self.reload_types.iter().any(|t| t == "Clip")
    }

    pub fn has_variable_zoom(&self) -> bool {
        self.max_zoom > self.min_zoom && self.min_zoom >= 1.0
    }

    pub fn max_ads_zoom(&self) -> f64 {
        self.max_zoom.max(self.ads_zoom())
    }
}
