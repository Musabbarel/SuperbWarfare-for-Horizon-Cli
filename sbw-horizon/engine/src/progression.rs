//! Silah seviye/XP sistemi ve takilar (attachments). Saf Rust; Horizon bagimliligi yok.

use super::data::GunData;

pub const SLOT_NAMES_TR: [&str; 6] = ["Dürbün", "Namlu", "Şarjör", "Dipçik", "Kabza", "Silah Altı"];

/// Silah altı (`slot = 5`) parça sabitleri.
pub const UB_NONE: u8 = 0;
pub const UB_FLASHLIGHT: u8 = 1;
pub const UB_RED_LASER: u8 = 2;
pub const UB_GREEN_LASER: u8 = 3;
pub const UB_GRENADE_LAUNCHER: u8 = 4;
pub const UB_MASTERKEY: u8 = 5;
pub const UB_RANGEFINDER_IR: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GunProgression {
    pub level: u16,
    pub xp: u32,
}

impl Default for GunProgression {
    fn default() -> Self {
        Self { level: 1, xp: 0 }
    }
}

impl GunProgression {
    pub fn xp_needed(level: u16) -> u32 {
        100 * u32::from(level.max(1))
    }

    /// XP ekler, atlanan seviye sayisini doner.
    pub fn add_xp(&mut self, pts: u32) -> u16 {
        if self.level == 0 {
            self.level = 1;
        }
        self.xp = self.xp.saturating_add(pts);
        let mut gained = 0u16;
        while self.xp >= Self::xp_needed(self.level) && self.level < 100 {
            self.xp -= Self::xp_needed(self.level);
            self.level += 1;
            gained += 1;
        }
        gained
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attachments {
    pub scope: u8,
    pub barrel: u8,
    pub magazine: u8,
    pub stock: u8,
    pub grip: u8,
    pub underbarrel: u8,
}

impl Attachments {
    pub fn as_array(&self) -> [u8; 6] {
        [self.scope, self.barrel, self.magazine, self.stock, self.grip, self.underbarrel]
    }

    pub fn from_array(a: [u8; 6]) -> Self {
        Self {
            scope: a[0].min(3),
            barrel: a[1].min(2),
            magazine: a[2].min(2),
            stock: a[3].min(2),
            grip: a[4].min(3),
            underbarrel: a[5].min(6),
        }
    }

    pub fn get(&self, slot: u8) -> u8 {
        match slot {
            0 => self.scope,
            1 => self.barrel,
            2 => self.magazine,
            3 => self.stock,
            4 => self.grip,
            5 => self.underbarrel,
            _ => 0,
        }
    }

    fn set_slot(&mut self, slot: u8, val: u8) {
        match slot {
            0 => self.scope = val.min(3),
            1 => self.barrel = val.min(2),
            2 => self.magazine = val.min(2),
            3 => self.stock = val.min(2),
            4 => self.grip = val.min(3),
            5 => self.underbarrel = val.min(6),
            _ => {}
        }
    }

    pub fn cycle_slot(&mut self, slot: u8) {
        match slot {
            0 => self.scope = (self.scope + 1) % 4,
            1 => self.barrel = (self.barrel + 1) % 3,
            2 => self.magazine = (self.magazine + 1) % 3,
            3 => self.stock = (self.stock + 1) % 3,
            4 => self.grip = (self.grip + 1) % 4,
            5 => self.underbarrel = (self.underbarrel + 1) % 7,
            _ => {}
        }
    }

    /// Yalnizca bu silahin destekledigi parca indeksleri arasinda dongu yapar.
    pub fn cycle_slot_supported(&mut self, slot: u8, supported: &[u8]) -> bool {
        if supported.len() <= 1 || slot > 5 {
            return false;
        }
        let cur = self.get(slot);
        let next = match supported.iter().position(|&v| v == cur) {
            Some(i) => supported[(i + 1) % supported.len()],
            None => supported[0],
        };
        self.set_slot(slot, next);
        next != cur || supported.len() > 1
    }

    pub fn slot_name(slot: u8) -> &'static str {
        SLOT_NAMES_TR.get(slot as usize).copied().unwrap_or("?")
    }

    pub fn part_name(slot: u8, val: u8) -> &'static str {
        match (slot, val) {
            (0, 0) => "Demir Nişangâh",
            (0, 1) => "Kırmızı Nokta (1.5x)",
            (0, 2) => "ACOG (2.8x)",
            (0, 3) => "Dürbün (6.0x)",
            (1, 0) => "Standart",
            (1, 1) => "Susturucu",
            (1, 2) => "Namlu Freni",
            (2, 0) => "Standart",
            (2, 1) => "Uzatılmış (+35%)",
            (2, 2) => "Hızlı Şarjör",
            (3, 0) => "Standart",
            (3, 1) => "Hafif Dipçik",
            (3, 2) => "Ağır Dipçik",
            (4, 0) => "Yok",
            (4, 1) => "Dikey Kabza",
            (4, 2) => "Açılı Kabza",
            (4, 3) => "Çatal Ayak (Bipod)",
            (5, 0) => "Yok",
            (5, 1) => "Fener",
            (5, 2) => "Kırmızı Lazer",
            (5, 3) => "Yeşil Lazer",
            (5, 4) => "Bomba Atar (40mm)",
            (5, 5) => "Masterkey Pompalı",
            (5, 6) => "Mesafe Ölçer + IR",
            _ => "?",
        }
    }

    pub fn compute(&self, base: &GunData) -> AttachmentMods {
        let cap_mult = if self.magazine == 1 { 1.35 } else { 1.0 };
        let capacity = if base.no_magazine || base.max_energy > 0 {
            base.capacity()
        } else {
            ((base.capacity() as f64) * cap_mult).round().max(1.0) as u32
        };
        let reload_scale = if self.magazine == 2 { 0.80 } else { 1.0 };
        let barrel_rec = match self.barrel {
            1 => 0.85,
            2 => 0.75,
            _ => 1.0,
        };
        let stock_rec = if self.stock == 2 { 0.80 } else { 1.0 };
        let grip_rx = match self.grip {
            1 => 0.80,
            3 => 0.72,
            _ => 1.0,
        };
        let grip_ry = match self.grip {
            2 => 0.80,
            3 => 0.72,
            _ => 1.0,
        };

        let ads_scale = (if self.stock == 1 { 0.80f32 } else { 1.0 })
            * (if self.grip == 2 { 0.90f32 } else { 1.0 });

        let (min_zoom, max_zoom) = match self.scope {
            1 => (1.5, 1.5),
            2 => (2.8, 2.8),
            3 => (base.min_zoom.max(4.0), base.max_zoom.max(6.0)),
            _ => {
                let def_z = base.ads_zoom();
                (def_z, def_z)
            }
        };

        let silenced = self.barrel == 1;
        let sound_radius_scale = if silenced { 0.45 } else { 1.0 };

        AttachmentMods {
            capacity,
            reload_scale,
            recoil_x_scale: barrel_rec * stock_rec * grip_rx,
            recoil_y_scale: barrel_rec * stock_rec * grip_ry,
            ads_scale,
            min_zoom,
            max_zoom,
            silenced,
            sound_radius_scale,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttachmentMods {
    pub capacity: u32,
    pub reload_scale: f64,
    pub recoil_x_scale: f64,
    pub recoil_y_scale: f64,
    pub ads_scale: f32,
    pub min_zoom: f64,
    pub max_zoom: f64,
    pub silenced: bool,
    pub sound_radius_scale: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::sbw_json;

    #[test]
    fn progression_levels_up_and_carries_xp() {
        let mut p = GunProgression::default();
        assert_eq!(p.level, 1);
        assert_eq!(p.add_xp(50), 0);
        assert_eq!(p.xp, 50);
        assert_eq!(p.add_xp(160), 1); // 210 -> lv1(100) + 110 < lv2(200)
        assert_eq!(p.level, 2);
        assert_eq!(p.xp, 110);
        assert_eq!(p.add_xp(90), 1); // 200 -> lv3
        assert_eq!(p.level, 3);
        assert_eq!(p.xp, 0);
    }

    #[test]
    fn attachments_cycle_and_modify_stats() {
        let mut a = Attachments::default();
        a.cycle_slot(0);
        assert_eq!(a.scope, 1);
        a.cycle_slot(0);
        a.cycle_slot(0);
        a.cycle_slot(0);
        assert_eq!(a.scope, 0);

        a.cycle_slot(1); // susturucu
        a.cycle_slot(2); // uzatilmis sarjor
        a.cycle_slot(3); // hafif dipcik
        let base = sbw_json::load_gun(r#"{"Damage":9,"Magazine":30,"NormalReloadTime":50,"RecoilX":0.002,"RecoilY":0.01,"MinZoom":1.25,"MaxZoom":6}"#).unwrap();
        let mods = a.compute(&base);
        assert!(mods.silenced);
        assert_eq!(mods.sound_radius_scale, 0.45);
        assert_eq!(mods.capacity, 41);
        assert!(mods.ads_scale < 0.85);
        assert!(mods.recoil_x_scale < 0.9);

        a.scope = 3; // durbun
        let mods_scope = a.compute(&base);
        assert!(mods_scope.min_zoom >= 4.0);
        assert!(mods_scope.max_zoom >= 6.0);

        // scope == 0: demir nisangahta sniper durbununu acmamali
        a.scope = 0;
        let mods_iron = a.compute(&base);
        assert!((mods_iron.min_zoom - 1.25).abs() < 1e-6);
        assert!((mods_iron.max_zoom - 1.25).abs() < 1e-6);

        // Desteklenen takilar + bipod
        let mut sup = Attachments::default();
        assert!(!sup.cycle_slot_supported(0, &[0]));
        assert!(sup.cycle_slot_supported(0, &[0, 2, 3]));
        assert_eq!(sup.scope, 2);
        assert!(sup.cycle_slot_supported(0, &[0, 2, 3]));
        assert_eq!(sup.scope, 3);
        assert!(sup.cycle_slot_supported(0, &[0, 2, 3]));
        assert_eq!(sup.scope, 0);

        sup.grip = 3; // bipod
        assert_eq!(Attachments::part_name(4, 3), "Çatal Ayak (Bipod)");
        assert!(sup.compute(&base).recoil_x_scale < 0.75);
    }
}
