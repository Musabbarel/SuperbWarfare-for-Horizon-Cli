//! Isabet dagilimi (spread). Saf fonksiyonlar; dosyalar arasi `super::` (bkz. lib.rs notu).
//!
//! Kaynak: SBW b98dc7e, kayitlar/13-sbw-balistik-dogrulama.md §5.
//!  - `spread_legacy`: eski yol `VectorTool.randomSpreadVec` (`VectorTool.kt:216`): `dir.normalize()`'a her eksende
//!    `triangle(0, 0.0172275*spread)` eklenir, `shoot()` sonucu normalize eder. 0.8.9.2'nin bu yolu kullandigi
//!    raporda "muhtemelen" diye geciyor: DOGRULANMADI. `apply_spread` bunu kullanir.
//!  - `spread_cone`: 0.8.10 `ProjectileSpreadTool.generateDirections` (UNIFORM_CIRCLE, `:28-53,76-87`).
//!  - `instant_spread`: istemcideki anlik spread (`ClientEventHandler.kt:2184-2199`).
use super::ballistics::{Rng, Vec3};

/// Eski yolun derece -> ofset katsayisi.
pub const LEGACY_SPREAD_SCALE: f64 = 0.0172275;
/// 0.8.10 koni yarim acisinin ust siniri, derece.
pub const MAX_CONE_DEG: f64 = 85.0;

impl Rng {
    /// Minecraft `RandomSource.triangle(mean, dev)`: `mean + dev*(r1 - r2)`, aralik (-dev, dev).
    pub fn triangle(&mut self, mean: f64, dev: f64) -> f64 {
        let a = self.next_f64();
        let b = self.next_f64();
        mean + dev * (a - b)
    }
}

/// 0.8.9.2 (eski) yol: her eksene bagimsiz `triangle(0, 0.0172275*spread)`, sonra normalize.
pub fn spread_legacy(dir: Vec3, spread: f64, rng: &mut Rng) -> Vec3 {
    let d = dir.normalize();
    let k = LEGACY_SPREAD_SCALE * spread;
    let off = Vec3::new(rng.triangle(0.0, k), rng.triangle(0.0, k), rng.triangle(0.0, k));
    (d + off).normalize()
}

/// 0.8.10 yol: `spread` derece yarim aci (en fazla 85), teget duzlemde birim diskte duzgun ofset.
pub fn spread_cone(dir: Vec3, spread: f64, rng: &mut Rng) -> Vec3 {
    let f = dir.normalize();
    if spread <= 0.0 || f == Vec3::ZERO {
        return f;
    }
    let max_tan = spread.min(MAX_CONE_DEG).to_radians().tan();
    if max_tan <= 1e-6 {
        return f;
    }
    let (rx, rz) = (-f.z, f.x);
    let rl = rx * rx + rz * rz;
    let right = if rl > 0.0 { Vec3::new(rx / rl.sqrt(), 0.0, rz / rl.sqrt()) } else { Vec3::new(-1.0, 0.0, 0.0) };
    let up = right.cross(f).normalize();
    let theta = rng.next_f64() * std::f64::consts::TAU;
    let r = rng.next_f64().sqrt();
    (f + right * (max_tan * r * theta.cos()) + up * (max_tan * r * theta.sin())).normalize()
}

/// Varsayilan dagilim (hedef surum 0.8.9.2): eski yol.
pub fn apply_spread(dir: Vec3, spread: f64, rng: &mut Rng) -> Vec3 {
    spread_legacy(dir, spread, rng)
}

/// Anlik spread girdileri (istemci durumu).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpreadInputs {
    pub moving: bool,
    pub sprinting: bool,
    pub crouching: bool,
    pub prone: bool,
    pub on_ground: bool,
    pub deployed: bool,
    /// 0 (nisan yok) .. 1 (tam nisan).
    pub zoom_time: f64,
    /// Atislarla biriken ek spread, 0..2 (bkz. `fire_spread_frame`).
    pub fire_spread: f64,
    pub shotgun: bool,
}

/// `ClientEventHandler.kt:2184-2199`. `base` = silahin `Spread`i.
/// Not: orijinalde "ride" terimi `onGround()` iken -0.25b uygulaniyor (binek kontrolu yok); aynen korundu.
pub fn instant_spread(base: f64, zoom_spread_rate: f64, s: &SpreadInputs) -> f64 {
    let b = base;
    let walk = if s.moving { 0.3 * b } else { 0.0 };
    let sprint = if s.sprinting { 0.25 * b } else { 0.0 };
    let crouch = if s.crouching { -0.15 * b } else { 0.0 };
    let prone = if s.prone { -0.3 * b } else { 0.0 };
    let jump = if s.on_ground { 0.0 } else { 0.35 * b };
    let ride = if s.on_ground { -0.25 * b } else { 0.0 };
    let deployed = if s.deployed { -0.75 * b } else { 0.0 };
    let sum = walk + sprint + crouch + prone + jump + ride + deployed;
    let zoom = 1.0 - (1.0 - zoom_spread_rate) * s.zoom_time;
    if s.shotgun {
        1.2 * zoom * (b + 0.2 * sum + s.fire_spread)
    } else {
        zoom * (0.7 * b + sum + 0.8 * s.fire_spread)
    }
}

/// Kare basina yumusatma: `lerp(0.5*min(dt, 0.8), current, target)`. `dt`: kare suresi, tick.
pub fn smooth_spread(current: f64, target: f64, dt: f64) -> f64 {
    let a = 0.5 * dt.min(0.8);
    current + (target - current) * a
}

/// `fireSpread`'in bir karesi (`ClientEventHandler.kt:3111-3133`). `firing`: atis sonrasi
/// `fireRecoilTime > 0` kareleri. `times = 1.25*animSpeed*min(dt, 0.48)` (bkz. `recoil::fire_times`).
pub fn fire_spread_frame(fire_spread: f64, firing: bool, times: f64) -> f64 {
    let mut fs = fire_spread;
    if firing {
        fs += 0.1 * times;
    }
    (fs - 0.1 * fs * fs * times).clamp(0.0, 2.0)
}

/// Kalibre edilmis efektif yarim-aci dagilimi (derece): gerçekçi kalca isabeti ve keskin ADS.
pub fn effective_spread_deg(base: f64, zoom_spread_rate: f64, s: &SpreadInputs) -> f64 {
    if s.shotgun {
        let hip = (base * 1.15).clamp(2.2, 5.2);
        let mov = if s.moving { 0.35 } else { 0.0 } + if s.on_ground { 0.0 } else { 0.45 };
        let z = 1.0 - (1.0 - zoom_spread_rate.clamp(0.55, 0.90)) * s.zoom_time.clamp(0.0, 1.0);
        return (z * (hip + mov + 0.35 * s.fire_spread.clamp(0.0, 2.0))).max(0.0);
    }
    let b = (base * 0.28).clamp(0.35, 2.2);
    let mut mult: f64 = 1.0;
    if s.moving {
        mult += 0.22;
    }
    if s.sprinting {
        mult += 0.30;
    }
    if s.crouching {
        mult -= 0.25;
    }
    if s.prone {
        mult -= 0.35;
    }
    if !s.on_ground {
        mult += 0.35;
    }
    if s.deployed {
        mult -= 0.55;
    }
    let hip = (b * mult.max(0.35)) + 0.40 * s.fire_spread.clamp(0.0, 2.0);
    let z_rate = zoom_spread_rate.clamp(0.005, 0.08);
    let zt = s.zoom_time.clamp(0.0, 1.0).powf(0.6);
    let z = 1.0 - (1.0 - z_rate) * zt;
    (z * hip).max(0.0)
}

/// Kalibre koni icinde mermi yonu dondurur (`spread_deg` = yarim aci derece).
pub fn apply_calibrated_spread(dir: Vec3, spread_deg: f64, rng: &mut Rng) -> Vec3 {
    spread_cone(dir, spread_deg, rng)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_spread_deterministic_and_bounded() {
        let dir = Vec3::new(0.0, 0.0, 1.0);
        let a: Vec<Vec3> = { let mut r = Rng::new(42); (0..200).map(|_| spread_legacy(dir, 4.0, &mut r)).collect() };
        let b: Vec<Vec3> = { let mut r = Rng::new(42); (0..200).map(|_| spread_legacy(dir, 4.0, &mut r)).collect() };
        assert_eq!(a, b);
        // Her eksen ofseti < 0.0172275*4 = 0.06891; normalize oncesi
        let k = LEGACY_SPREAD_SCALE * 4.0;
        let mut r = Rng::new(7);
        for _ in 0..1000 {
            let t = r.triangle(0.0, k);
            assert!(t.abs() < k);
        }
        // En kotu sapma acisi: atan(k*sqrt2/(1-k)) ~ 5.97 derece
        let worst = ((k * 2f64.sqrt()) / (1.0 - k)).atan();
        for v in &a {
            assert!((v.length() - 1.0).abs() < 1e-9);
            assert!(v.dot(dir).acos() <= worst + 1e-9);
        }
        assert!(a.iter().any(|v| v.dot(dir) < 0.9999));
        assert_eq!(spread_legacy(dir, 0.0, &mut Rng::new(1)), dir);
        // apply_spread = eski yol
        assert_eq!(apply_spread(dir, 4.0, &mut Rng::new(42)), a[0]);
    }

    #[test]
    fn cone_spread_inside_half_angle() {
        let dir = Vec3::new(1.0, 0.2, -0.5);
        let mut r = Rng::new(3);
        let cos_max = 4.0_f64.to_radians().cos();
        let mut any_wide = false;
        for _ in 0..500 {
            let v = spread_cone(dir, 4.0, &mut r);
            assert!((v.length() - 1.0).abs() < 1e-9);
            let c = v.dot(dir.normalize());
            assert!(c >= cos_max - 1e-9);
            any_wide |= c < 3.0_f64.to_radians().cos();
        }
        assert!(any_wide);
        // Dikey bakista da calisir
        let up = Vec3::new(0.0, 1.0, 0.0);
        let v = spread_cone(up, 10.0, &mut r);
        assert!(v.dot(up) >= 10.0_f64.to_radians().cos() - 1e-9);
        assert_eq!(spread_cone(up, 0.0, &mut r), up);
    }

    #[test]
    fn instant_spread_modifiers() {
        let ground = SpreadInputs { on_ground: true, ..Default::default() };
        // Yerde durgun: 0.7b - 0.25b ("ride" terimi orijinalde yerdeyken uygulanir)
        assert!((instant_spread(4.0, 0.05, &ground) - 4.0 * 0.45).abs() < 1e-12);
        let air = SpreadInputs::default();
        assert!((instant_spread(4.0, 0.05, &air) - 4.0 * (0.7 + 0.35)).abs() < 1e-12);
        let run = SpreadInputs { moving: true, sprinting: true, ..ground };
        assert!((instant_spread(4.0, 0.05, &run) - 4.0 * (0.45 + 0.3 + 0.25)).abs() < 1e-12);
        let crouch = SpreadInputs { crouching: true, ..ground };
        assert!((instant_spread(4.0, 0.05, &crouch) - 4.0 * 0.3).abs() < 1e-12);
        // Tam nisan: x ZoomSpreadRate
        let zoom = SpreadInputs { zoom_time: 1.0, ..ground };
        assert!((instant_spread(4.0, 0.05, &zoom) - 0.05 * 4.0 * 0.45).abs() < 1e-12);
        // fireSpread 0.8 katsayi
        let fired = SpreadInputs { fire_spread: 1.0, ..ground };
        assert!((instant_spread(4.0, 0.05, &fired) - (1.8 + 0.8)).abs() < 1e-12);
        // Pompali
        let sg = SpreadInputs { shotgun: true, moving: true, ..ground };
        assert!((instant_spread(10.0, 0.05, &sg) - 1.2 * (10.0 + 0.2 * (3.0 - 2.5))).abs() < 1e-12);
    }

    #[test]
    fn fire_spread_accumulates_and_caps() {
        let mut fs = 0.0;
        fs = fire_spread_frame(fs, true, 0.6);
        assert!((fs - (0.06 - 0.1 * 0.06 * 0.06 * 0.6)).abs() < 1e-12);
        for _ in 0..10_000 {
            fs = fire_spread_frame(fs, true, 0.6);
            assert!(fs <= 2.0);
        }
        // Atis yokken soner
        let before = fs;
        fs = fire_spread_frame(fs, false, 0.6);
        assert!(fs < before);
        assert_eq!(fire_spread_frame(5.0, false, 0.0), 2.0);
        assert!((smooth_spread(0.0, 10.0, 1.0) - 4.0).abs() < 1e-12); // 0.5*min(1,0.8)=0.4
    }

    #[test]
    fn calibrated_spread_tight_hip_and_pinpoint_ads() {
        let ground = SpreadInputs { on_ground: true, ..Default::default() };
        let ak_hip = effective_spread_deg(4.0, 0.05, &ground);
        assert!((ak_hip - 1.12).abs() < 1e-6, "ak_hip={ak_hip}");
        let ak_mov = effective_spread_deg(4.0, 0.05, &SpreadInputs { moving: true, ..ground });
        assert!(ak_mov > ak_hip && ak_mov < 1.5, "ak_mov={ak_mov}");
        let ak_ads = effective_spread_deg(4.0, 0.05, &SpreadInputs { zoom_time: 1.0, ..ground });
        assert!(ak_ads <= 0.12, "ak_ads={ak_ads}");

        let sg = effective_spread_deg(3.0, 0.75, &SpreadInputs { shotgun: true, ..ground });
        assert!(sg >= 2.2, "sg={sg}");

        let dir = Vec3::new(0.0, 0.0, 1.0);
        let mut r = Rng::new(9);
        for _ in 0..100 {
            let v = apply_calibrated_spread(dir, ak_ads, &mut r);
            assert!(v.dot(dir).acos().to_degrees() <= ak_ads + 1e-5);
        }
    }
}
