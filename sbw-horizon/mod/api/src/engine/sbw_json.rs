//! Gercek Superb Warfare silah JSON'u (data/superbwarfare/sbw/guns/*.json) yukleyicisi.
//!
//! Gercek formatta `Magazine` ve `NormalReloadTime` TEK sayidir; `AvailableFireModes` modlari listeler.
//! Bilinmeyen alanlar (Icon, AvailablePerks, SoundInfo, ...) serde ile yok sayilir.
//! Varsayilanlar `DefaultGunData.kt` ile ayni (bkz. data.rs).
//! Dosyalar arasi `super::` kullanilir (bkz. lib.rs notu).
use serde::Deserialize;

use super::data::{DamageReduce, FireMode, FireModeOverride, GunData};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ModeOverrideFields {
    #[serde(rename = "Damage")]
    pub damage: Option<f64>,
    #[serde(rename = "RPM")]
    pub rpm: Option<f64>,
    #[serde(rename = "Spread")]
    pub spread: Option<f64>,
    #[serde(rename = "RecoilX")]
    pub recoil_x: Option<f64>,
    #[serde(rename = "RecoilY")]
    pub recoil_y: Option<f64>,
    #[serde(rename = "Velocity")]
    pub velocity: Option<f64>,
    #[serde(rename = "Headshot")]
    pub headshot: Option<f64>,
    #[serde(rename = "BypassesArmor")]
    pub bypasses_armor: Option<f64>,
    #[serde(rename = "HeatPerShoot")]
    pub heat_per_shoot: Option<f64>,
    #[serde(rename = "ShootDelay")]
    pub shoot_delay: Option<u32>,
    #[serde(rename = "ClearHoldProgressAfterShoot")]
    pub clear_hold_progress_after_shoot: bool,
    #[serde(rename = "AmmoCostPerShoot")]
    pub ammo_cost_per_shoot: Option<u32>,
    #[serde(rename = "ProjectileAmount")]
    pub projectile_amount: Option<u32>,
    #[serde(rename = "SoundRadius")]
    pub sound_radius: Option<f64>,
    #[serde(rename = "ExplosionDamage")]
    pub explosion_damage: Option<f64>,
    #[serde(rename = "ExplosionRadius")]
    pub explosion_radius: Option<f64>,
    #[serde(rename = "Gravity")]
    pub gravity: Option<f64>,
    #[serde(rename = "Projectile")]
    pub projectile: Option<String>,
}

impl ModeOverrideFields {
    fn into_override(
        self,
        name: String,
        mode: FireMode,
        sound_key: Option<String>,
        ammo_type: Option<String>,
        projectile: Option<String>,
    ) -> FireModeOverride {
        FireModeOverride {
            name,
            mode,
            damage: self.damage,
            rpm: self.rpm,
            spread: self.spread,
            recoil_x: self.recoil_x,
            recoil_y: self.recoil_y,
            velocity: self.velocity,
            headshot: self.headshot,
            bypasses_armor: self.bypasses_armor,
            heat_per_shoot: self.heat_per_shoot,
            shoot_delay: self.shoot_delay,
            clear_hold_after_shoot: self.clear_hold_progress_after_shoot,
            ammo_cost: self.ammo_cost_per_shoot,
            projectile_amount: self.projectile_amount,
            sound_radius: self.sound_radius,
            sound_key,
            ammo_type,
            explosion_damage: self.explosion_damage,
            explosion_radius: self.explosion_radius,
            gravity: self.gravity,
            projectile: projectile.or(self.projectile),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum RawFireMode {
    Simple(FireMode),
    Named(String),
    Object {
        #[serde(rename = "Mode")]
        mode: FireMode,
        #[serde(rename = "Name", default)]
        name: Option<String>,
        #[serde(rename = "Override", default)]
        override_fields: Option<ModeOverrideFields>,
    },
}

impl RawFireMode {
    pub fn fire_mode(&self) -> FireMode {
        match self {
            RawFireMode::Simple(m) => *m,
            RawFireMode::Named(_) => FireMode::Semi,
            RawFireMode::Object { mode, .. } => *mode,
        }
    }
}

fn de_one_or_many_fire_modes<'de, D>(deserializer: D) -> Result<Vec<RawFireMode>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(RawFireMode),
        Many(Vec<RawFireMode>),
    }
    match OneOrMany::deserialize(deserializer)? {
        OneOrMany::One(m) => Ok(vec![m]),
        OneOrMany::Many(v) => Ok(v),
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum RawAmmoEntry {
    Simple(String),
    Object {
        #[serde(rename = "Ammo", default)]
        ammo: Option<String>,
        #[serde(rename = "Projectile", default)]
        projectile: Option<String>,
        #[serde(rename = "Override", default)]
        override_fields: Option<ModeOverrideFields>,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum RawAmmoType {
    Single(String),
    List(Vec<RawAmmoEntry>),
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SbwGunJson {
    #[serde(rename = "Damage")]
    pub damage: Option<f64>,
    #[serde(rename = "Headshot")]
    pub headshot: Option<f64>,
    #[serde(rename = "LegShot")]
    pub leg_shot: Option<f64>,
    #[serde(rename = "Velocity")]
    pub velocity: Option<f64>,
    #[serde(rename = "Gravity")]
    pub gravity: Option<f64>,
    #[serde(rename = "ProjectileLife")]
    pub projectile_life: Option<u32>,
    #[serde(rename = "UnderwaterMotionScale")]
    pub underwater_motion_scale: Option<f64>,
    #[serde(rename = "RPM")]
    pub rpm: Option<f64>,
    #[serde(rename = "Magazine")]
    pub magazine: Option<u32>,
    #[serde(rename = "NormalReloadTime")]
    pub normal_reload_time: Option<u32>,
    #[serde(rename = "EmptyReloadTime")]
    pub empty_reload_time: Option<u32>,
    #[serde(rename = "DefaultFireMode")]
    pub default_fire_mode: Option<FireMode>,
    #[serde(rename = "AvailableFireModes", default, deserialize_with = "de_one_or_many_fire_modes")]
    pub available_fire_modes: Vec<RawFireMode>,
    #[serde(rename = "BurstAmount")]
    pub burst_amount: Option<u32>,
    #[serde(rename = "BurstCooldown")]
    pub burst_cooldown: Option<u32>,
    #[serde(rename = "Spread")]
    pub spread: Option<f64>,
    #[serde(rename = "ZoomSpreadRate")]
    pub zoom_spread_rate: Option<f64>,
    /// DIKEY (pitch) tepme katsayisi (`ClientEventHandler.kt:3388-3396`).
    #[serde(rename = "RecoilX")]
    pub recoil_x: Option<f64>,
    /// YATAY (yaw) tepme katsayisi (`ClientEventHandler.kt:2444-2446`).
    #[serde(rename = "RecoilY")]
    pub recoil_y: Option<f64>,
    #[serde(rename = "Weight")]
    pub weight: Option<f64>,
    #[serde(rename = "BypassesArmor")]
    pub bypasses_armor: Option<f64>,
    #[serde(rename = "DamageReduce")]
    pub damage_reduce: Option<DamageReduce>,
    #[serde(rename = "GunType")]
    pub gun_type: Option<String>,
    #[serde(rename = "DefaultZoom")]
    pub default_zoom: Option<f64>,
    #[serde(rename = "MinZoom")]
    pub min_zoom: Option<f64>,
    #[serde(rename = "MaxZoom")]
    pub max_zoom: Option<f64>,
    #[serde(rename = "SoundRadius")]
    pub sound_radius: Option<f64>,
    #[serde(rename = "ProjectileAmount")]
    pub projectile_amount: Option<u32>,
    #[serde(rename = "BoltActionTime")]
    pub bolt_action_time: Option<u32>,
    #[serde(rename = "IterativeTime")]
    pub iterative_time: Option<u32>,
    #[serde(rename = "IterativeAmmoLoadTime")]
    pub iterative_ammo_load_time: Option<u32>,
    #[serde(rename = "PrepareTime")]
    pub prepare_time: Option<u32>,
    #[serde(rename = "PrepareLoadTime")]
    pub prepare_load_time: Option<u32>,
    #[serde(rename = "PrepareEmptyTime")]
    pub prepare_empty_time: Option<u32>,
    #[serde(rename = "FinishTime")]
    pub finish_time: Option<u32>,
    #[serde(rename = "ReloadTypes")]
    pub reload_types: Vec<String>,
    #[serde(rename = "HeatPerShoot")]
    pub heat_per_shoot: Option<f64>,
    #[serde(rename = "ShootDelay")]
    pub shoot_delay: Option<u32>,
    #[serde(rename = "AutoReload")]
    pub auto_reload: Option<bool>,
    #[serde(rename = "AmmoType")]
    pub ammo_type: Option<RawAmmoType>,
    #[serde(rename = "AmmoCostPerShoot")]
    pub ammo_cost_per_shoot: Option<u32>,
    #[serde(rename = "MaxEnergy")]
    pub max_energy: Option<u32>,
    #[serde(rename = "Projectile")]
    pub projectile: Option<String>,
    #[serde(rename = "ExplosionDamage")]
    pub explosion_damage: Option<f64>,
    #[serde(rename = "ExplosionRadius")]
    pub explosion_radius: Option<f64>,
    #[serde(rename = "SeekTime")]
    pub seek_time: Option<u32>,
    #[serde(rename = "SeekAngle")]
    pub seek_angle: Option<f64>,
    #[serde(rename = "SeekRange")]
    pub seek_range: Option<f64>,
}

fn mode_display_name(m: FireMode) -> String {
    match m {
        FireMode::Semi => "SEMI".to_string(),
        FireMode::Burst => "BURST".to_string(),
        FireMode::Auto => "AUTO".to_string(),
    }
}

impl SbwGunJson {
    /// Motorun `GunData`'sina esler; eksik alanlar `GunData::default()` degerinde kalir.
    pub fn to_gun_data(&self) -> GunData {
        let mut d = GunData::default();
        if let Some(v) = self.damage { d.damage = v; }
        if let Some(v) = self.rpm { d.rpm = v; }
        if let Some(v) = self.magazine {
            d.magazine = vec![v];
        } else if let Some(e) = self.max_energy {
            d.magazine = vec![e];
            d.max_energy = e;
        } else if self.shoot_delay.is_some() || self.heat_per_shoot.is_some() {
            d.no_magazine = true;
            d.magazine = vec![200];
        }
        if let Some(v) = self.normal_reload_time { d.normal_reload_time = vec![v]; }
        if let Some(v) = self.default_fire_mode { d.default_fire_mode = v; }
        d.fire_modes = self.available_fire_modes.iter().map(RawFireMode::fire_mode).collect();
        if let Some(v) = self.burst_amount { d.burst_count = v; }
        if let Some(v) = self.burst_cooldown { d.burst_cooldown = v; }
        if let Some(v) = self.spread { d.spread = v; }
        if let Some(v) = self.zoom_spread_rate { d.zoom_spread_rate = v.clamp(0.0, 1.0); }
        if let Some(v) = self.velocity { d.velocity = v; }
        if let Some(v) = self.headshot { d.headshot = v; }
        if let Some(v) = self.leg_shot { d.leg_shot = v; }
        if let Some(v) = self.gravity { d.gravity = v; }
        if let Some(v) = self.projectile_life { d.projectile_life = v; }
        if let Some(v) = self.underwater_motion_scale { d.underwater_motion_scale = v; }
        if let Some(v) = self.weight { d.weight = v; }
        if let Some(v) = self.bypasses_armor { d.bypasses_armor = v; }
        d.empty_reload_time = self.empty_reload_time;
        if let Some(r) = &self.damage_reduce { d.damage_reduce = r.clone(); }
        if let Some(gt) = &self.gun_type { d.gun_type = gt.clone(); }
        if let Some(v) = self.default_zoom { d.default_zoom = v; }
        if let Some(v) = self.min_zoom { d.min_zoom = v; }
        if let Some(v) = self.max_zoom { d.max_zoom = v; }
        if let Some(v) = self.sound_radius { d.sound_radius = v; }
        if let Some(v) = self.projectile_amount { d.projectile_amount = v.max(1); }
        if let Some(v) = self.bolt_action_time { d.bolt_action_time = v; }
        if let Some(v) = self.iterative_time { d.iterative_time = v; }
        if let Some(v) = self.iterative_ammo_load_time { d.iterative_ammo_load_time = v; }
        if let Some(v) = self.prepare_time { d.prepare_time = v; }
        if let Some(v) = self.prepare_load_time { d.prepare_load_time = v; }
        if let Some(v) = self.prepare_empty_time { d.prepare_empty_time = v; }
        if let Some(v) = self.finish_time { d.finish_time = v; }
        d.reload_types = self.reload_types.clone();
        if let Some(v) = self.heat_per_shoot { d.heat_per_shoot = v; }
        if let Some(v) = self.shoot_delay { d.shoot_delay = v; }
        if let Some(v) = self.auto_reload { d.auto_reload = v; }
        if let Some(v) = self.ammo_cost_per_shoot { d.ammo_cost_per_shoot = v.max(1); }
        if let Some(p) = &self.projectile { d.projectile = p.clone(); }
        if let Some(v) = self.explosion_damage { d.explosion_damage = v; }
        if let Some(v) = self.explosion_radius { d.explosion_radius = v; }
        if let Some(v) = self.seek_time { d.seek_time = v; }
        if let Some(v) = self.seek_angle { d.seek_angle = v; }
        if let Some(v) = self.seek_range { d.seek_range = v; }

        // RecoilX = dikey (pitch), RecoilY = yatay (yaw). Birimsiz katsayilar (derece DEGIL).
        let rx = self.recoil_x.unwrap_or(0.0);
        let ry = self.recoil_y.unwrap_or(0.0);
        d.recoil_x = rx;
        d.recoil_y = ry;
        d.recoil_pitch = rx;
        d.recoil_yaw = ry;

        // Mod gecersiz kilmalari (ql_1031 Semi/Hold, javelin Dir/Top vb.)
        let has_obj_override = self.available_fire_modes.iter().any(|m| {
            matches!(m, RawFireMode::Object { override_fields: Some(_), .. } | RawFireMode::Named(_))
        });
        if has_obj_override {
            let mut list = Vec::new();
            let mut has_default = false;
            for fm in &self.available_fire_modes {
                match fm {
                    RawFireMode::Simple(m) => {
                        if *m == d.default_fire_mode {
                            has_default = true;
                        }
                        list.push(FireModeOverride {
                            name: mode_display_name(*m),
                            mode: *m,
                            ..Default::default()
                        });
                    }
                    RawFireMode::Named(s) => {
                        if d.default_fire_mode == FireMode::Semi {
                            has_default = true;
                        }
                        list.push(FireModeOverride {
                            name: s.to_ascii_uppercase(),
                            mode: FireMode::Semi,
                            ..Default::default()
                        });
                    }
                    RawFireMode::Object { mode, name, override_fields } => {
                        let lbl = name.clone().unwrap_or_else(|| mode_display_name(*mode));
                        let ov = match override_fields.clone() {
                            Some(fields) => fields.into_override(lbl.clone(), *mode, Some(lbl), None, None),
                            None => FireModeOverride { name: lbl, mode: *mode, ..Default::default() },
                        };
                        list.push(ov);
                    }
                }
            }
            if !has_default && list.iter().all(|o| o.mode != d.default_fire_mode) {
                list.insert(
                    0,
                    FireModeOverride {
                        name: mode_display_name(d.default_fire_mode),
                        mode: d.default_fire_mode,
                        ..Default::default()
                    },
                );
            }
            d.mode_overrides = list;
        }

        // Muhimmat turu ve alternatif muhimmat (rpg PG-7VM, trachelium/secondary_cataclysm SHOTGUN vb.)
        if let Some(at) = &self.ammo_type {
            match at {
                RawAmmoType::Single(s) => d.ammo_type = s.clone(),
                RawAmmoType::List(entries) => {
                    for (idx, ent) in entries.iter().enumerate() {
                        match ent {
                            RawAmmoEntry::Simple(s) if idx == 0 => d.ammo_type = s.clone(),
                            RawAmmoEntry::Object { ammo, projectile, override_fields } => {
                                let Some(ammo) = ammo else { continue };
                                if idx == 0 {
                                    d.ammo_type = ammo.clone();
                                    if let Some(p) = projectile {
                                        d.projectile = p.clone();
                                    }
                                } else {
                                    if d.mode_overrides.is_empty() {
                                        for m in d.modes() {
                                            d.mode_overrides.push(FireModeOverride {
                                                name: mode_display_name(m),
                                                mode: m,
                                                ..Default::default()
                                            });
                                        }
                                    }
                                    let lbl = if ammo.contains("rpg_rocket_standard") {
                                        "PG-7VM"
                                    } else if ammo.contains("Shotgun") {
                                        "SHOTGUN"
                                    } else {
                                        "ALT"
                                    }
                                    .to_string();
                                    let base_m = d.default_fire_mode;
                                    let ov = match override_fields.clone() {
                                        Some(f) => f.into_override(lbl, base_m, None, Some(ammo.clone()), projectile.clone()),
                                        None => FireModeOverride {
                                            name: lbl,
                                            mode: base_m,
                                            ammo_type: Some(ammo.clone()),
                                            projectile: projectile.clone(),
                                            ..Default::default()
                                        },
                                    };
                                    d.mode_overrides.push(ov);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        d
    }
}

/// Gercek SBW silah JSON metnini `GunData`'ya yukler.
pub fn load_gun(text: &str) -> Result<GunData, serde_json::Error> {
    Ok(serde_json::from_str::<SbwGunJson>(text)?.to_gun_data())
}
