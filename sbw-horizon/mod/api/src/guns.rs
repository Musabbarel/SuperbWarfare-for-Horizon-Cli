//! 34 mermili SBW silahi + hello_gun veri tablosu (`data/guns_manifest.json`).

use serde::Deserialize;

use crate::engine::ordnance::OrdnanceKind;
use crate::engine::sbw_json::SbwGunJson;
use crate::engine::viewmodel::{AdsProfile, KickProfile};
use crate::engine::GunData;

fn default_true() -> bool {
    true
}
fn default_flare_size() -> f32 {
    0.35
}
fn default_hip_x() -> f32 {
    0.075
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GunSounds {
    pub fire_1p: Option<String>,
    pub fire_3p: Option<String>,
    pub far: Option<String>,
    pub veryfar: Option<String>,
    pub fire_1p_s: Option<String>,
    pub fire_3p_s: Option<String>,
    pub far_s: Option<String>,
    pub veryfar_s: Option<String>,
    pub reload_normal: Option<String>,
    pub reload_empty: Option<String>,
    pub reload_prepare: Option<String>,
    pub reload_prepare_empty: Option<String>,
    pub reload_prepare_load: Option<String>,
    pub reload_loop: Option<String>,
    pub reload_end: Option<String>,
    pub bolt: Option<String>,
    pub locking: Option<String>,
    pub locked: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ModeSoundsEntry {
    pub mode: String,
    pub sounds: GunSounds,
}

#[derive(Clone, Debug, Deserialize)]
struct ManifestEntry {
    pub id: String,
    pub item: String,
    #[serde(default)]
    pub gun_type: String,
    pub data: SbwGunJson,
    pub ads_offset: [f32; 3],
    #[serde(default)]
    pub ads_offsets: Vec<[f32; 3]>,
    #[serde(default)]
    pub ads_rot: [f32; 3],
    #[serde(default = "default_true")]
    pub hide_crosshair_when_zoom: bool,
    #[serde(default = "default_flare_size")]
    pub flare_size: f32,
    #[serde(default = "default_hip_x")]
    pub hip_x: f32,
    #[serde(default)]
    pub supported_att: Vec<Vec<u8>>,
    pub muzzle_hip: [f32; 3],
    pub muzzle_ads: [f32; 3],
    #[serde(default)]
    pub sounds: GunSounds,
    #[serde(default)]
    pub mode_sounds: Vec<ModeSoundsEntry>,
}

pub struct GunDef {
    pub id: String,
    pub item: String,
    pub data: GunData,
    pub sounds: Option<GunSounds>,
    pub mode_sounds: Vec<ModeSoundsEntry>,
    pub sound_radius: f32,
    pub ads: AdsProfile,
    pub ads_offsets: [[f32; 3]; 4],
    pub ads_rot: [f32; 3],
    pub hide_crosshair_when_zoom: bool,
    pub flare_size: f32,
    pub supported_att: [Vec<u8>; 6],
    pub kick: KickProfile,
}

impl GunDef {
    pub fn ads_for_scope(&self, scope: u8) -> AdsProfile {
        let mut p = self.ads;
        p.offset = self.ads_offsets[(scope as usize).min(3)];
        p.rot = self.ads_rot;
        p
    }

    pub fn sound_set(&self, sound_key: u8) -> Option<&GunSounds> {
        let key_name = match sound_key {
            1 => Some("Semi"),
            2 => Some("Hold"),
            _ => None,
        };
        if let Some(kn) = key_name
            && let Some(ms) = self.mode_sounds.iter().find(|m| m.mode == kn)
        {
            return Some(&ms.sounds);
        }
        self.sounds.as_ref()
    }

    pub fn mode_label(&self, mode: u8, mode_idx: u8) -> &str {
        if let Some(ov) = self.data.mode_overrides.get(mode_idx as usize) {
            return &ov.name;
        }
        ["SEMI", "BURST", "AUTO"][(mode as usize).min(2)]
    }

    pub fn ordnance_kind(&self, proj_override: Option<&str>) -> Option<OrdnanceKind> {
        let raw = proj_override.filter(|s| !s.is_empty()).unwrap_or(&self.data.projectile);
        OrdnanceKind::from_projectile_id(raw)
    }
}

pub fn gun_table() -> Vec<GunDef> {
    let mut hello = GunData::from_json(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/hello_gun.json")))
        .expect("data/hello_gun.json gecerli olmali");
    if hello.velocity <= 0.0 {
        hello.velocity = 30.0;
    }
    let mut hello_ads = AdsProfile::hello_gun(hello.ads_zoom() as f32);
    hello_ads.hip_x = 0.075;
    let mut out = vec![GunDef {
        id: "hello_gun".to_string(),
        item: "sbw:hello_gun".to_string(),
        data: hello,
        sounds: None,
        mode_sounds: Vec::new(),
        sound_radius: 4.0,
        ads: hello_ads,
        ads_offsets: [hello_ads.offset; 4],
        ads_rot: [0.0; 3],
        hide_crosshair_when_zoom: true,
        flare_size: 0.35,
        supported_att: [vec![0], vec![0], vec![0], vec![0], vec![0], vec![0, 1, 2, 3, 4, 5, 6]],
        kick: KickProfile::default_rifle(),
    }];

    let manifest: Vec<ManifestEntry> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/guns_manifest.json"
    )))
    .expect("data/guns_manifest.json gecerli olmali");

    for entry in manifest {
        let mut data = entry.data.to_gun_data();
        if entry.id == "bocek" {
            data.no_magazine = true;
        } else if entry.id == "taser" {
            data.max_energy = 0;
        }
        let zoom = data.ads_zoom() as f32;
        let sound_radius = data.sound_radius as f32;
        let (ads_in_secs, ads_out_secs) = if entry.id == "ak_47" {
            (0.18, 0.14)
        } else if matches!(
            entry.gun_type.as_str(),
            "Sniper" | "MachineGun" | "DirectLauncher" | "CurvedLauncher"
        ) {
            (0.24, 0.18)
        } else if matches!(entry.gun_type.as_str(), "Handgun" | "Smg") {
            (0.14, 0.11)
        } else {
            (0.18, 0.14)
        };
        let ads_offsets = if entry.ads_offsets.len() == 4 {
            [entry.ads_offsets[0], entry.ads_offsets[1], entry.ads_offsets[2], entry.ads_offsets[3]]
        } else {
            [entry.ads_offset; 4]
        };
        let ub_sup = if entry.id == "repair_tool" { vec![0] } else { vec![0, 1, 2, 3, 4, 5, 6] };
        let supported_att = if entry.supported_att.len() == 5 {
            [
                entry.supported_att[0].clone(),
                entry.supported_att[1].clone(),
                entry.supported_att[2].clone(),
                entry.supported_att[3].clone(),
                entry.supported_att[4].clone(),
                ub_sup,
            ]
        } else {
            [vec![0], vec![0], vec![0], vec![0], vec![0], ub_sup]
        };
        let mut kick = KickProfile::for_gun(&entry.gun_type, data.recoil_x, data.recoil_y, data.damage, data.weight);
        if matches!(entry.gun_type.as_str(), "DirectLauncher" | "CurvedLauncher") {
            kick.kick_z = 0.048;
            kick.kick_pitch = 3.8;
            kick.shake_pitch = 0.55;
            kick.shake_roll = 0.35;
            kick.omega = 20.0;
            kick.zeta = 0.82;
        }
        let ads = AdsProfile {
            offset: ads_offsets[0],
            rot: entry.ads_rot,
            ads_in_secs,
            ads_out_secs,
            zoom_factor: zoom,
            muzzle_hip: entry.muzzle_hip,
            muzzle_ads: entry.muzzle_ads,
            hip_x: entry.hip_x,
        };
        out.push(GunDef {
            id: entry.id,
            item: entry.item,
            data,
            sounds: Some(entry.sounds),
            mode_sounds: entry.mode_sounds,
            sound_radius,
            ads,
            ads_offsets,
            ads_rot: entry.ads_rot,
            hide_crosshair_when_zoom: entry.hide_crosshair_when_zoom,
            flare_size: entry.flare_size,
            supported_att,
            kick,
        });
    }
    out
}
