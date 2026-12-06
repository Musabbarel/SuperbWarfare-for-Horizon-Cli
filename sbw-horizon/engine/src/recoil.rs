//! Kamera tepmesi: SBW istemcisinin kare bazli formulleri, saf fonksiyonlar.
//! Dosyalar arasi `super::` (bkz. lib.rs notu).
//!
//! Kaynak: SBW b98dc7e `K/event/ClientEventHandler.kt`, kayitlar/13 §7.
//!  - `RecoilX` = DIKEY (pitch), `RecoilY` = YATAY (yaw). Birimsiz katsayilar.
//!  - Atista: `recoilY = rand(-1,1) * RecoilY * 10` (`:2444-2446`), `fireRecoilTime = 10` (`:2429`).
//!  - Her kare `handleWeaponFire` (`:3111-3144`) sonra `handleGunRecoil` (`:3342-3401`).
//!  - `recoilForce *= 0.55` her istemci tick'i (`:1008`).
//! `dt` = Minecraft `deltaFrameTime` (bir karenin tick cinsinden suresi).
//! Isaretler: `yaw_delta` `yRot`'a EKLENIR; `pitch_rise` pozitifse YUKARI (orijinal `xRot -= rise`).

/// Durus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Standing,
    /// Egilme (shift, boy >= 1, yuzustu degil).
    Crouching,
    Prone,
    /// Yuzustu + bipod (`BIPOD_RECOIL_POSE`, `:114`).
    ProneBipod,
    /// Yuzustu + deploy (`DEPLOYED_RECOIL_POSE = 0.1*0.1`, `:117`).
    Deployed,
}

pub fn pose_factor(p: Pose) -> f64 {
    match p {
        Pose::Standing => 1.0,
        Pose::Crouching => 0.7,
        Pose::Prone => 0.5,
        Pose::ProneBipod => 0.1,
        Pose::Deployed => 0.1 * 0.1,
    }
}

/// Agirlik sonumu `4/(w+4)`; `w` = silahin (handling) agirligi, SBW `Weight`.
pub fn weight_damping(weight: f64) -> f64 {
    4.0 / (weight + 4.0)
}

/// Atis aninda yatay itme: `unit` in [-1, 1] rastgele.
pub fn shot_recoil_y(recoil_y: f64, unit: f64) -> f64 {
    unit * recoil_y * 10.0
}

/// `handleWeaponFire` zaman olcegi: `1.25 * animSpeed * min(dt, 0.48)`.
pub fn fire_times(dt: f64, anim_speed: f64) -> f64 {
    1.25 * anim_speed * dt.min(0.48)
}

/// `handleGunRecoil` zaman olcegi: `min(dt, 1.6)`.
pub fn recoil_times(dt: f64) -> f64 {
    dt.min(1.6)
}

/// `recoilHorizon = lerp(0.2*t, rh, 0) + pendingRecoilY`.
pub fn horizon_step(recoil_horizon: f64, t: f64, pending_recoil_y: f64) -> f64 {
    recoil_horizon * (1.0 - 0.2 * t) + pending_recoil_y
}

/// Bu karede `yRot`'a eklenecek (derece): `-0.6*rh*pose*t*(0.5+fireSpread)*3.6*4/(w+4)`.
pub fn yaw_delta(recoil_horizon: f64, pose: f64, t: f64, fire_spread: f64, weight: f64) -> f64 {
    -(0.6 * recoil_horizon * pose * t * (0.5 + fire_spread) * 3.6 * weight_damping(weight))
}

/// Bu karede kameranin YUKARI kalkmasi (derece; `xRot -= sonuc`). `phase` = `firePosTimer` (0 ise etkisiz).
/// `(70*pose*RX*sin(2*pi*phase)*(2.2-phase)*4.8*d + force^2*RX*pose*4.8*d) * t`, negatifse x1.8.
pub fn pitch_rise(recoil_x: f64, phase: f64, recoil_force: f64, pose: f64, weight: f64, t: f64) -> f64 {
    if phase <= 0.0 {
        return 0.0;
    }
    let d = weight_damping(weight);
    let wave = 70.0 * pose * recoil_x * (phase * std::f64::consts::TAU).sin() * (2.2 - phase) * 4.8 * d;
    let push = recoil_force * recoil_force * recoil_x * pose * 4.8 * d;
    let r = (wave + push) * t;
    if r < 0.0 { r * 1.8 } else { r }
}

/// `firePosTimer`: calisiyorsa `+0.16*times`, 2'ye ulasinca 0.
pub fn fire_pos_timer_step(timer: f64, times: f64) -> f64 {
    let t = if timer > 0.0 { timer + 0.16 * times } else { timer };
    if t >= 2.0 { 0.0 } else { t }
}

/// Kamera sarsintisi genligi `25000 * RecoilY * RecoilX` (`:3115`).
pub fn shake_amplitude(recoil_x: f64, recoil_y: f64) -> f64 {
    25000.0 * recoil_y * recoil_x
}

/// Istemci tepme durumu (ana silah; alt silah yolu yok).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RecoilCamera {
    pub recoil_horizon: f64,
    pub pending_recoil_y: f64,
    pub fire_recoil_time: f64,
    pub fire_pos_timer: f64,
    pub recoil_force: f64,
    pub fire_spread: f64,
}

/// Bir karenin kamera itmesi (derece).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraKick {
    /// `yRot += yaw`.
    pub yaw: f64,
    /// Yukari kalkis: `xRot -= pitch_up`.
    pub pitch_up: f64,
}

const CAM_PITCH_SCALE: f64 = 0.50;
const CAM_YAW_SCALE: f64 = 0.30;

impl RecoilCamera {
    /// Atis: `unit` in [-1, 1] rastgele. FPS'ten bagimsiz tepme darbesi verir.
    pub fn on_shot(&mut self, recoil_y: f64, unit: f64) {
        self.pending_recoil_y = shot_recoil_y(recoil_y, unit);
        self.fire_recoil_time = 2.0;
        self.fire_pos_timer = 0.001;
        self.recoil_force = (self.recoil_force + 0.85).min(2.6);
    }

    /// Her istemci tick'i (sürekli sonumleme `frame` icinde yapilir; sinir koruma).
    pub fn client_tick(&mut self) {
        if self.recoil_force < 1e-6 {
            self.recoil_force = 0.0;
        }
    }

    /// Bir kare: kare hizindan bagimsiz (30/60/144/240/600+ FPS esdeger) kamera tepmesi.
    pub fn frame(&mut self, dt: f64, pose: Pose, weight: f64, recoil_x: f64, anim_speed: f64) -> CameraKick {
        self.frame_scaled(dt, pose, weight, recoil_x, anim_speed, 0.0)
    }

    /// `ads_factor` in [0, 1]: tam nisanda dikey ve yatay tepme %35 daha kararli.
    pub fn frame_scaled(
        &mut self,
        dt: f64,
        pose: Pose,
        weight: f64,
        recoil_x: f64,
        anim_speed: f64,
        ads_factor: f64,
    ) -> CameraKick {
        let times = fire_times(dt, anim_speed);
        let firing = self.fire_recoil_time > 0.0;
        if firing {
            self.fire_recoil_time = (self.fire_recoil_time - 7.0 * times).max(0.0);
        }
        self.fire_spread = super::spread::fire_spread_frame(self.fire_spread, firing, times);
        self.fire_pos_timer = fire_pos_timer_step(self.fire_pos_timer, times);

        let t = recoil_times(dt);
        self.recoil_force *= 0.55_f64.powf(t);
        if self.recoil_force < 1e-6 {
            self.recoil_force = 0.0;
        }
        self.recoil_horizon = self.recoil_horizon * 0.8_f64.powf(t) + self.pending_recoil_y;
        self.pending_recoil_y = 0.0;
        if self.recoil_horizon.abs() < 1e-6 {
            self.recoil_horizon = 0.0;
        }

        let p = pose_factor(pose);
        let stab = 1.0 - 0.35 * ads_factor.clamp(0.0, 1.0);
        let raw_up = pitch_rise(recoil_x, self.fire_pos_timer, self.recoil_force, p, weight, t);
        let pitch_up = (if raw_up < 0.0 { raw_up * 0.40 } else { raw_up }) * CAM_PITCH_SCALE * stab;
        CameraKick {
            yaw: yaw_delta(self.recoil_horizon, p, t, self.fire_spread, weight) * CAM_YAW_SCALE * stab,
            pitch_up,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sbw_json;
    use super::*;

    /// 20 tick/sn, 60 fps: dt = 1/3 tick. `n` kare toplam itme.
    fn simulate(rx: f64, ry: f64, unit: f64, pose: Pose, w: f64, frames: u32) -> (f64, f64) {
        let mut c = RecoilCamera::default();
        c.on_shot(ry, unit);
        let (mut yaw, mut up) = (0.0, 0.0);
        for i in 0..frames {
            if i % 3 == 0 {
                c.client_tick();
            }
            let k = c.frame(1.0 / 3.0, pose, w, rx, 1.0);
            yaw += k.yaw;
            up += k.pitch_up;
        }
        (yaw, up)
    }

    #[test]
    fn recoil_x_is_vertical_recoil_y_is_horizontal() {
        let d = sbw_json::load_gun(include_str!("fixtures/ak_47.json")).unwrap();
        assert_eq!(d.recoil_x, 0.0018);
        assert_eq!(d.recoil_y, 0.012);
        assert_eq!(d.recoil_pitch, 0.0018);
        assert_eq!(d.recoil_yaw, 0.012);
        assert_eq!(d.weight, 1.0); // fixture'da yok -> varsayilan
        // Yalniz RecoilX: yaw yok, yukari kalkis var
        let (yaw, up) = simulate(0.0018, 0.0, 1.0, Pose::Standing, 1.0, 30);
        assert_eq!(yaw, 0.0);
        assert!(up > 0.0, "{up}");
        // Yalniz RecoilY: pitch yok, yaw var; unit=+1 -> sola (yRot azalir)
        let (yaw, up) = simulate(0.0, 0.012, 1.0, Pose::Standing, 1.0, 30);
        assert_eq!(up, 0.0);
        assert!(yaw < 0.0, "{yaw}");
        let (yaw2, _) = simulate(0.0, 0.012, -1.0, Pose::Standing, 1.0, 30);
        assert!((yaw + yaw2).abs() < 1e-12);
    }

    #[test]
    fn pose_and_weight_scale_recoil() {
        let (y1, u1) = simulate(0.002, 0.01, 1.0, Pose::Standing, 1.0, 30);
        let (y2, u2) = simulate(0.002, 0.01, 1.0, Pose::Crouching, 1.0, 30);
        assert!((u2 / u1 - 0.7).abs() < 1e-9);
        assert!((y2 / y1 - 0.7).abs() < 1e-9);
        let (_, u3) = simulate(0.002, 0.01, 1.0, Pose::Standing, 6.0, 30);
        assert!((u3 / u1 - (4.0 / 10.0) / (4.0 / 5.0)).abs() < 1e-9);
        assert_eq!(pose_factor(Pose::Prone), 0.5);
        assert!((pose_factor(Pose::Deployed) - 0.01).abs() < 1e-15);
    }

    #[test]
    fn pure_formulas() {
        assert_eq!(pitch_rise(0.002, 0.0, 3.0, 1.0, 1.0, 1.0), 0.0);
        // phase 0.25: sin = 1
        let r = pitch_rise(0.002, 0.25, 0.0, 1.0, 1.0, 1.0);
        assert!((r - 70.0 * 0.002 * 1.95 * 4.8 * 0.8).abs() < 1e-12);
        // phase 0.75: sin = -1 -> negatif, x1.8
        let r = pitch_rise(0.002, 0.75, 0.0, 1.0, 1.0, 1.0);
        assert!((r + 1.8 * 70.0 * 0.002 * 1.45 * 4.8 * 0.8).abs() < 1e-12);
        assert!((yaw_delta(1.0, 1.0, 1.0, 0.0, 0.0) + 0.6 * 0.5 * 3.6).abs() < 1e-12);
        assert_eq!(horizon_step(10.0, 1.0, 0.5), 8.5);
        assert_eq!(fire_pos_timer_step(0.0, 1.0), 0.0);
        assert!((fire_pos_timer_step(1.0, 1.0) - 1.16).abs() < 1e-12);
        assert_eq!(fire_pos_timer_step(1.95, 1.0), 0.0);
        assert!((shake_amplitude(0.0018, 0.012) - 0.54).abs() < 1e-12);
        assert_eq!(shot_recoil_y(0.012, -0.5), -0.06);
        assert_eq!(fire_times(1.0, 1.0), 0.6);
        assert_eq!(recoil_times(3.0), 1.6);
    }

    #[test]
    fn timer_finishes_and_force_decays() {
        let mut c = RecoilCamera::default();
        c.on_shot(0.01, 0.3);
        for i in 0..600 {
            if i % 3 == 0 {
                c.client_tick();
            }
            c.frame(1.0 / 3.0, Pose::Standing, 1.0, 0.002, 1.0);
        }
        assert_eq!(c.fire_pos_timer, 0.0);
        assert!(c.fire_recoil_time <= 0.0);
        assert!(c.recoil_force < 1e-6);
        assert!(c.recoil_horizon.abs() < 1e-3);
        let k = c.frame(1.0 / 3.0, Pose::Standing, 1.0, 0.002, 1.0);
        assert_eq!(k.pitch_up, 0.0);
    }

    #[test]
    fn fps_invariance_60_vs_240_vs_600() {
        let run_spray = |fps: u32| -> (f64, f64) {
            let mut c = RecoilCamera::default();
            let dt = 20.0 / fps as f64; // ticks/frame
            let shot_frames = (fps / 10).max(1); // 600 RPM -> 10 atis/sn
            let (mut yaw, mut up) = (0.0, 0.0);
            for f in 0..(fps * 2) {
                if f < fps && f % shot_frames == 0 {
                    c.on_shot(0.012, 1.0);
                }
                let k = c.frame_scaled(dt, Pose::Standing, 5.0, 0.0018, 1.0, 0.0);
                yaw += k.yaw;
                up += k.pitch_up;
            }
            (yaw, up)
        };
        let (y60, u60) = run_spray(60);
        let (y240, u240) = run_spray(240);
        let (y600, u600) = run_spray(600);
        assert!((1.2..=12.0).contains(&u60), "u60={u60}");
        assert!((1.2..=12.0).contains(&u600), "u600={u600}");
        assert!(((u240 - u60).abs() / u60) < 0.12, "u60={u60} u240={u240}");
        assert!(((u600 - u60).abs() / u60) < 0.12, "u60={u60} u600={u600}");
        assert!(((y240 - y60).abs() / y60.abs()) < 0.12, "y60={y60} y240={y240}");
        assert!(((y600 - y60).abs() / y60.abs()) < 0.12, "y60={y60} y600={y600}");
        let (_, u_ads) = {
            let mut c = RecoilCamera::default();
            c.on_shot(0.0, 1.0);
            let mut sum = 0.0;
            for _ in 0..60 {
                sum += c.frame_scaled(1.0 / 3.0, Pose::Standing, 5.0, 0.0018, 1.0, 1.0).pitch_up;
            }
            (0.0, sum)
        };
        assert!(u_ads < u60);
    }
}
