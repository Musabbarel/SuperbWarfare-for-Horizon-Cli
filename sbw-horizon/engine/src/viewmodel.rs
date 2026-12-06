//! Birinci sahis silah pozu (ADS, ates tepmesi, reload animasyonu) ve namlu alevi durumu.
//! Saf Rust; Horizon bagimliligi yok.

/// Bir silahin ADS ve namlu konumu profili (`render_hand_pose` / `world_primitives`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdsProfile {
    /// Tam ADS'te el pozu ofseti [x, y, z] (blok birimi; +X sag, +Y yukari, +Z geri).
    pub offset: [f32; 3],
    /// Tam ADS'te el pozu donusu [pitch, yaw, roll] (derece).
    pub rot: [f32; 3],
    /// ADS'e giris suresi (saniye).
    pub ads_in_secs: f32,
    /// ADS'ten cikis suresi (saniye).
    pub ads_out_secs: f32,
    /// ADS FOV zoom carpani (> 1.0).
    pub zoom_factor: f32,
    /// Kalcadan atista namlu konumu (kamera uzayi: +X sag, +Y yukari, +Z ileri).
    pub muzzle_hip: [f32; 3],
    /// Tam ADS'te namlu konumu (kamera uzayi: +X sag, +Y yukari, +Z ileri).
    pub muzzle_ads: [f32; 3],
    /// Kalcadan atista saga ek kaydirma (blok birimi; +X sag; tam ADS'te 0'a iner).
    pub hip_x: f32,
}

impl AdsProfile {
    pub fn ak_47(zoom_factor: f32) -> Self {
        Self {
            offset: [-0.1225, 0.0694, 0.10],
            rot: [0.0, 0.0, 0.0],
            ads_in_secs: 0.18,
            ads_out_secs: 0.14,
            zoom_factor,
            muzzle_hip: [0.1225, -0.1613, 1.72],
            muzzle_ads: [0.0, -0.092, 1.65],
            hip_x: 0.0,
        }
    }

    pub fn hello_gun(zoom_factor: f32) -> Self {
        Self {
            offset: [-0.22, 0.06, 0.05],
            rot: [0.0, 0.0, 0.0],
            ads_in_secs: 0.15,
            ads_out_secs: 0.12,
            zoom_factor,
            muzzle_hip: [0.22, -0.14, 1.0],
            muzzle_ads: [0.0, -0.08, 1.0],
            hip_x: 0.0,
        }
    }
}

/// `render_hand_pose` kancasina eklenecek el ve esya pozu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandPose {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub scale: f32,
}

impl Default for HandPose {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0, pitch: 0.0, yaw: 0.0, roll: 0.0, scale: 1.0 }
    }
}

/// `camera_shake` kancasina eklenecek sarsinti acilari (derece).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShakeOut {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

/// Silah sinifina ve tepmesine gore kalibre edilmis tok viewmodel yay profili.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KickProfile {
    pub kick_z: f32,
    pub kick_pitch: f32,
    pub kick_y: f32,
    pub kick_roll: f32,
    pub shake_pitch: f32,
    pub shake_roll: f32,
    pub omega: f32,
    pub zeta: f32,
}

impl KickProfile {
    pub fn default_rifle() -> Self {
        Self {
            kick_z: 0.028,
            kick_pitch: 2.0,
            kick_y: -0.004,
            kick_roll: 1.0,
            shake_pitch: 0.28,
            shake_roll: 0.24,
            omega: 28.0,
            zeta: 0.85,
        }
    }

    pub fn for_gun(gun_type: &str, recoil_x: f64, recoil_y: f64, damage: f64, weight: f64) -> Self {
        let mut p = match gun_type {
            "Handgun" => Self {
                kick_z: 0.022,
                kick_pitch: 2.6,
                kick_y: -0.003,
                kick_roll: 1.0,
                shake_pitch: 0.22,
                shake_roll: 0.22,
                omega: 32.0,
                zeta: 0.86,
            },
            "Smg" => Self {
                kick_z: 0.018,
                kick_pitch: 1.4,
                kick_y: -0.002,
                kick_roll: 0.8,
                shake_pitch: 0.16,
                shake_roll: 0.18,
                omega: 34.0,
                zeta: 0.88,
            },
            "Shotgun" => Self {
                kick_z: 0.052,
                kick_pitch: 4.2,
                kick_y: -0.008,
                kick_roll: 1.6,
                shake_pitch: 0.60,
                shake_roll: 0.42,
                omega: 22.0,
                zeta: 0.82,
            },
            "MachineGun" => Self {
                kick_z: 0.032,
                kick_pitch: 2.2,
                kick_y: -0.005,
                kick_roll: 1.1,
                shake_pitch: 0.34,
                shake_roll: 0.28,
                omega: 26.0,
                zeta: 0.85,
            },
            "Sniper" => Self {
                kick_z: 0.055,
                kick_pitch: 4.5,
                kick_y: -0.008,
                kick_roll: 1.5,
                shake_pitch: 0.65,
                shake_roll: 0.45,
                omega: 20.0,
                zeta: 0.82,
            },
            _ => Self::default_rifle(),
        };
        let power = ((damage / 10.0).clamp(0.7, 1.8) as f32).sqrt();
        let rec_boost = (1.0 + ((recoil_x + recoil_y * 0.25) * 40.0).clamp(0.0, 0.45) as f32)
            * (1.0 - (weight.clamp(1.0, 20.0) as f32 - 4.0).max(0.0) * 0.015).max(0.75);
        let m = (power * rec_boost).clamp(0.82, 1.25);
        p.kick_z = (p.kick_z * m).min(0.068);
        p.kick_pitch = (p.kick_pitch * m).min(5.5);
        p.shake_pitch = (p.shake_pitch * m).min(0.75);
        p.shake_roll = (p.shake_roll * m).min(0.65);
        p
    }
}

/// Istemcinin birinci sahis gorunum ve animasyon durumu.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewModelState {
    pub aim_wanted: bool,
    pub zoom_raw: f32,
    pub kick_z: f32,
    pub kick_y: f32,
    pub kick_pitch: f32,
    pub kick_yaw: f32,
    pub kick_roll: f32,
    pub kick_z_vel: f32,
    pub kick_y_vel: f32,
    pub kick_pitch_vel: f32,
    pub spring_omega: f32,
    pub spring_zeta: f32,
    pub shake_pitch: f32,
    pub shake_yaw: f32,
    pub shake_roll: f32,
    pub reloading: bool,
    pub reload_empty: bool,
    pub reload_elapsed: f32,
    pub reload_duration: f32,
    pub flash_time: f32,
    pub flash_seed: u32,
    pub breath_time: f32,
    pub bolt_timer: f32,
    pub iter_pulse: f32,
}

const FLASH_DURATION_SECS: f32 = 0.045;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn pulse(p: f32, start: f32, end: f32) -> f32 {
    if p <= start || p >= end || end <= start {
        return 0.0;
    }
    let local = (p - start) / (end - start);
    (std::f32::consts::PI * local).sin()
}

fn damp(val: &mut f32, rate: f32, dt: f32) {
    *val *= (-rate * dt).exp();
    if val.abs() < 1e-4 {
        *val = 0.0;
    }
}

fn step_spring(pos: &mut f32, vel: &mut f32, omega: f32, zeta: f32, dt: f32) {
    if *pos == 0.0 && *vel == 0.0 {
        return;
    }
    let steps = ((dt / 0.008).ceil() as u32).clamp(1, 32);
    let h = dt / steps as f32;
    let w2 = omega * omega;
    let c = 2.0 * zeta * omega;
    for _ in 0..steps {
        let acc = -w2 * (*pos) - c * (*vel);
        *vel += acc * h;
        *pos += (*vel) * h;
    }
    if pos.abs() < 2e-4 && vel.abs() < 4e-3 {
        *pos = 0.0;
        *vel = 0.0;
    }
}

impl ViewModelState {
    pub fn zoom_eased(&self) -> f32 {
        smoothstep(self.zoom_raw.clamp(0.0, 1.0))
    }

    pub fn set_aim(&mut self, down: bool) {
        self.aim_wanted = down;
    }

    pub fn start_reload(&mut self, duration_secs: f32, empty: bool) {
        self.reloading = true;
        self.reload_empty = empty;
        self.reload_elapsed = 0.0;
        self.reload_duration = duration_secs.max(0.1);
    }

    pub fn finish_reload(&mut self) {
        self.reloading = false;
        self.reload_elapsed = 0.0;
    }

    /// Silah degistiginde tum animasyon ve nisan durumunu sifirlar.
    pub fn reset_on_swap(&mut self) {
        self.aim_wanted = false;
        self.zoom_raw = 0.0;
        self.reloading = false;
        self.reload_empty = false;
        self.reload_elapsed = 0.0;
        self.kick_z = 0.0;
        self.kick_y = 0.0;
        self.kick_pitch = 0.0;
        self.kick_yaw = 0.0;
        self.kick_roll = 0.0;
        self.kick_z_vel = 0.0;
        self.kick_y_vel = 0.0;
        self.kick_pitch_vel = 0.0;
        self.shake_pitch = 0.0;
        self.shake_yaw = 0.0;
        self.shake_roll = 0.0;
        self.flash_time = 0.0;
        self.bolt_timer = 0.0;
        self.iter_pulse = 0.0;
    }

    pub fn on_bolt(&mut self) {
        self.bolt_timer = 0.35;
    }

    pub fn on_iter_load(&mut self) {
        self.iter_pulse = 0.18;
    }

    /// Atis aninda elde geri tepme, kamera sarsintisi ve namlu alevi tetikler.
    pub fn on_shot(&mut self, yaw_unit: f32) {
        self.on_shot_profiled(yaw_unit, KickProfile::default_rifle());
    }

    /// Silah profiline gore sonumlu yayli, tok geri tepme + kamera sarsintisi uygular.
    pub fn on_shot_profiled(&mut self, yaw_unit: f32, kp: KickProfile) {
        let u = yaw_unit.clamp(-1.0, 1.0);
        let e = self.zoom_eased();
        self.spring_omega = kp.omega.max(12.0);
        self.spring_zeta = kp.zeta.clamp(0.65, 0.96);

        let kz = kp.kick_z * (1.0 - 0.50 * e);
        let kp_deg = kp.kick_pitch * (1.0 - 0.65 * e);
        let ky = kp.kick_y * (1.0 - 0.65 * e);

        // Aninda kare darbesi + yay hizi: ilk karede tokluk, devaminda oturma
        self.kick_z = (self.kick_z + kz * 0.45).min(0.075);
        self.kick_z_vel = (self.kick_z_vel + kz * self.spring_omega * 0.45).min(1.2);
        self.kick_pitch = (self.kick_pitch + kp_deg * 0.45).min(6.0);
        self.kick_pitch_vel = (self.kick_pitch_vel + kp_deg * self.spring_omega * 0.45).min(85.0);
        self.kick_y = (self.kick_y + ky * 0.45).clamp(-0.015, 0.008);
        self.kick_y_vel = (self.kick_y_vel + ky * self.spring_omega * 0.45).clamp(-0.35, 0.35);

        self.kick_roll = (self.kick_roll + u * kp.kick_roll * (1.0 - 0.75 * e)).clamp(-2.5, 2.5);
        self.kick_yaw = (self.kick_yaw + u * 0.45 * (1.0 - 0.75 * e)).clamp(-1.0, 1.0);

        self.shake_pitch = (self.shake_pitch + kp.shake_pitch * (1.0 - 0.50 * e)).min(0.85);
        self.shake_roll = (self.shake_roll + u * kp.shake_roll * (1.0 - 0.55 * e)).clamp(-0.75, 0.75);
        self.shake_yaw = (self.shake_yaw + u * kp.shake_roll * 0.20).clamp(-0.30, 0.30);

        self.flash_time = FLASH_DURATION_SECS;
        self.flash_seed = self.flash_seed.wrapping_mul(1664525).wrapping_add(1013904223);
    }

    /// Her istemci karesinde durumu `dt_secs` kadar ilerletir.
    pub fn step(&mut self, dt_secs: f32, profile: &AdsProfile) {
        let dt = dt_secs.clamp(0.0, 0.25);
        let ads_active = self.aim_wanted && !self.reloading;
        if ads_active {
            let rate = 1.0 / profile.ads_in_secs.max(0.01);
            self.zoom_raw = (self.zoom_raw + dt * rate).min(1.0);
        } else {
            let rate = 1.0 / profile.ads_out_secs.max(0.01);
            self.zoom_raw = (self.zoom_raw - dt * rate).max(0.0);
        }

        let omega = if self.spring_omega > 5.0 { self.spring_omega } else { 28.0 };
        let zeta = if self.spring_zeta > 0.2 { self.spring_zeta } else { 0.85 };
        step_spring(&mut self.kick_z, &mut self.kick_z_vel, omega, zeta, dt);
        step_spring(&mut self.kick_pitch, &mut self.kick_pitch_vel, omega, zeta, dt);
        step_spring(&mut self.kick_y, &mut self.kick_y_vel, omega, zeta, dt);
        damp(&mut self.kick_yaw, 24.0, dt);
        damp(&mut self.kick_roll, 24.0, dt);

        damp(&mut self.shake_pitch, 24.0, dt);
        damp(&mut self.shake_yaw, 24.0, dt);
        damp(&mut self.shake_roll, 24.0, dt);

        if self.reloading {
            self.reload_elapsed += dt;
            if self.reload_elapsed >= self.reload_duration + 0.25 {
                self.finish_reload();
            }
        }

        self.flash_time = (self.flash_time - dt).max(0.0);
        self.bolt_timer = (self.bolt_timer - dt).max(0.0);
        self.iter_pulse = (self.iter_pulse - dt).max(0.0);
        self.breath_time = (self.breath_time + dt) % std::f32::consts::TAU;
    }

    /// Mevcut anin el pozu (`render_hand_pose` icin).
    pub fn hand_pose(&self, profile: &AdsProfile) -> HandPose {
        let e = self.zoom_eased();
        let mut p = HandPose {
            x: profile.hip_x * (1.0 - e) + profile.offset[0] * e,
            y: profile.offset[1] * e + self.kick_y + (self.breath_time * 1.4).sin() * 0.0015 * (1.0 - 0.8 * e),
            z: profile.offset[2] * e + self.kick_z,
            pitch: profile.rot[0] * e + self.kick_pitch,
            yaw: profile.rot[1] * e + self.kick_yaw,
            roll: profile.rot[2] * e + self.kick_roll,
            scale: 1.0,
        };

        if self.reloading && self.reload_duration > 0.0 {
            let prog = (self.reload_elapsed / self.reload_duration).clamp(0.0, 1.0);
            let hold_end = if self.reload_empty { 0.85 } else { 0.78 };
            let env = if prog <= 0.0 || prog >= 1.0 {
                0.0
            } else if prog < 0.15 {
                smoothstep(prog / 0.15)
            } else if prog <= hold_end {
                1.0
            } else {
                1.0 - smoothstep((prog - hold_end) / (1.0 - hold_end))
            };

            p.x -= 0.055 * env;
            p.y -= 0.095 * env;
            p.z += 0.05 * env;
            p.pitch -= 16.0 * env;
            p.roll += 30.0 * env;
            p.yaw += 8.0 * env;

            let mag_out = pulse(prog, 0.16, 0.38);
            p.y -= 0.045 * mag_out;
            p.pitch -= 5.0 * mag_out;

            let mag_in = pulse(prog, 0.46, 0.68);
            p.y += 0.055 * mag_in;
            p.roll -= 6.0 * mag_in;

            if self.reload_empty {
                let bolt = pulse(prog, 0.72, 0.88);
                p.z += 0.065 * bolt;
                p.pitch += 7.0 * bolt;
                p.roll += 10.0 * bolt;
            }
        }

        if self.bolt_timer > 0.0 {
            let b = (std::f32::consts::PI * (1.0 - self.bolt_timer / 0.35)).sin();
            p.z += 0.05 * b;
            p.roll += 16.0 * b;
            p.pitch += 5.0 * b;
        }
        if self.iter_pulse > 0.0 {
            let s = (std::f32::consts::PI * (self.iter_pulse / 0.18)).sin();
            p.y += 0.04 * s;
            p.roll -= 5.0 * s;
        }

        p
    }

    /// `zoom` hook'u icin `(factor, turn)` dondurur. Nisan yokken `None`.
    pub fn zoom_params(&self, profile: &AdsProfile) -> Option<(f32, f32)> {
        self.zoom_params_for(profile.zoom_factor)
    }

    /// Verilen hedef zoom carpani icin `(factor, turn)` dondurur.
    pub fn zoom_params_for(&self, target_zoom: f32) -> Option<(f32, f32)> {
        let e = self.zoom_eased();
        if e <= 1e-4 || target_zoom <= 1.0 {
            return None;
        }
        let factor = 1.0 + (target_zoom - 1.0) * e;
        let turn = (1.0 / factor).clamp(0.05, 1.0);
        Some((factor, turn))
    }

    pub fn camera_shake(&self) -> ShakeOut {
        ShakeOut {
            pitch: self.shake_pitch,
            yaw: self.shake_yaw,
            roll: self.shake_roll,
        }
    }

    pub fn flash_alpha(&self) -> f32 {
        (self.flash_time / FLASH_DURATION_SECS).clamp(0.0, 1.0)
    }

    /// Kamera uzayinda namlu ucunun konumu (`[right, up, forward]`).
    pub fn muzzle_camera_offset(&self, profile: &AdsProfile) -> [f32; 3] {
        let e = self.zoom_eased();
        let mut out = [0.0f32; 3];
        out[0] = (profile.muzzle_hip[0] + profile.hip_x) * (1.0 - e) + profile.muzzle_ads[0] * e;
        for i in 1..3 {
            out[i] = profile.muzzle_hip[i] + (profile.muzzle_ads[i] - profile.muzzle_hip[i]) * e;
        }
        out[2] = (out[2] - self.kick_z).max(0.4);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ads_transitions_and_zoom_bounds() {
        let prof = AdsProfile::ak_47(1.25);
        let mut vm = ViewModelState::default();
        assert!(vm.zoom_params(&prof).is_none());

        vm.set_aim(true);
        for _ in 0..20 {
            vm.step(0.02, &prof);
        }
        assert!((vm.zoom_raw - 1.0).abs() < 1e-6);
        assert!((vm.zoom_eased() - 1.0).abs() < 1e-6);
        let (factor, turn) = vm.zoom_params(&prof).unwrap();
        assert!((factor - 1.25).abs() < 1e-5);
        assert!((turn - 0.8).abs() < 1e-5);

        let pose = vm.hand_pose(&prof);
        assert!((pose.x - prof.offset[0]).abs() < 1e-5);
        assert!((pose.y - prof.offset[1]).abs() < 5e-4);
        assert!((pose.z - prof.offset[2]).abs() < 1e-5);

        vm.set_aim(false);
        for _ in 0..20 {
            vm.step(0.02, &prof);
        }
        assert_eq!(vm.zoom_raw, 0.0);
        assert!(vm.zoom_params(&prof).is_none());
    }

    #[test]
    fn reload_suppresses_ads_returns_to_zero_and_has_empty_bolt_phase() {
        let prof = AdsProfile::ak_47(1.25);
        let mut vm = ViewModelState::default();
        vm.set_aim(true);
        for _ in 0..20 {
            vm.step(0.02, &prof);
        }
        assert_eq!(vm.zoom_raw, 1.0);

        // Reload baslayinca ADS kapanir.
        vm.start_reload(3.25, true);
        let p0 = vm.hand_pose(&prof);
        // p = 0'da reload katkisi tam 0.
        assert!((p0.x - prof.offset[0]).abs() < 1e-5);

        for _ in 0..20 {
            vm.step(0.02, &prof);
        }
        assert!(vm.zoom_raw < 0.01);

        // Bos sarjor kurma kolu fazi (~%80): normal reload'a gore z ve roll farkli olmali.
        let mut vm_norm = ViewModelState::default();
        vm_norm.start_reload(2.6, false);
        vm_norm.reload_elapsed = 2.6 * 0.80;

        let mut vm_empty = ViewModelState::default();
        vm_empty.start_reload(3.25, true);
        vm_empty.reload_elapsed = 3.25 * 0.80;

        let pn = vm_norm.hand_pose(&prof);
        let pe = vm_empty.hand_pose(&prof);
        assert!(pe.z > pn.z + 0.03, "bolt pull z diff: empty={} norm={}", pe.z, pn.z);
        assert!(pe.roll > pn.roll + 5.0, "bolt pull roll diff: empty={} norm={}", pe.roll, pn.roll);

        // p = 1.0'da reload katkisi tam 0.
        vm_empty.reload_elapsed = 3.25;
        let pend = vm_empty.hand_pose(&prof);
        assert!(pend.x.abs() < 1e-6);
        assert!(pend.z.abs() < 1e-6);
        assert!(pend.roll.abs() < 1e-6);
    }

    #[test]
    fn shot_kick_shake_and_flash_decay() {
        let prof = AdsProfile::ak_47(1.25);
        let mut vm = ViewModelState::default();
        vm.on_shot(0.8);
        assert!(0.01 < vm.kick_z && vm.kick_z < 0.05);
        assert!(0.7 < vm.kick_pitch && vm.kick_pitch < 4.0);
        assert!(0.1 < vm.shake_pitch && vm.shake_pitch < 0.7);
        assert!((vm.flash_alpha() - 1.0).abs() < 1e-6);

        let muz = vm.muzzle_camera_offset(&prof);
        assert!(muz[2] < prof.muzzle_hip[2]);

        for _ in 0..50 {
            vm.step(0.02, &prof);
        }
        assert_eq!(vm.kick_z, 0.0);
        assert_eq!(vm.kick_pitch, 0.0);
        assert_eq!(vm.shake_pitch, 0.0);
        assert_eq!(vm.flash_alpha(), 0.0);
    }

    #[test]
    fn spring_profile_differs_by_gun_class() {
        let prof = AdsProfile::ak_47(1.25);
        let pistol = KickProfile::for_gun("Handgun", 0.001, 0.013, 8.0, 1.0);
        let sniper = KickProfile::for_gun("Sniper", 0.010, 0.038, 40.0, 13.0);
        assert!(sniper.kick_z > pistol.kick_z * 1.5);
        assert!(sniper.shake_pitch > pistol.shake_pitch * 2.0);

        let mut vm = ViewModelState::default();
        vm.on_shot_profiled(0.5, sniper);
        let z0 = vm.kick_z;
        vm.step(0.016, &prof);
        // Yay hizi baslangic karesinden hemen sonra tepmeyi zirveye tasir
        assert!(vm.kick_z > z0, "spring overshoot: z0={z0} z1={}", vm.kick_z);
        for _ in 0..90 {
            vm.step(0.02, &prof);
        }
        assert_eq!(vm.kick_z, 0.0);
        assert_eq!(vm.kick_z_vel, 0.0);
    }

    #[test]
    fn hip_x_shifts_right_in_hipfire_and_vanishes_in_ads() {
        let mut prof = AdsProfile::ak_47(1.25);
        prof.hip_x = 0.075;
        let mut vm = ViewModelState::default();

        let pose_hip = vm.hand_pose(&prof);
        let muzzle_hip = vm.muzzle_camera_offset(&prof);
        assert_eq!(pose_hip.x, 0.075);
        assert_eq!(muzzle_hip[0], prof.muzzle_hip[0] + 0.075);

        vm.set_aim(true);
        for _ in 0..20 {
            vm.step(0.02, &prof);
        }
        assert_eq!(vm.zoom_raw, 1.0);
        let pose_ads = vm.hand_pose(&prof);
        let muzzle_ads = vm.muzzle_camera_offset(&prof);
        assert_eq!(pose_ads.x, prof.offset[0]);
        assert_eq!(muzzle_ads[0], prof.muzzle_ads[0]);
    }
}
