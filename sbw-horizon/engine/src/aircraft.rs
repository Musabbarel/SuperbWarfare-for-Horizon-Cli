// Saf Rust hava aracı (helikopter + uçak) fiziği (20 TPS, blok/tick, Horizon bağımsız).
// Kaynak: SBW 0.8.9.2 `ah_6`, `mi_28`, `a_10a`, `j_16` EngineInfo parametreleri.
// Not: Orijinal Kotlin helicopterEngine/aircraftEngine iç formülleri yerelde olmadığından DOGRULANMADI.

#[derive(Clone, Copy, Debug)]
pub struct HeliParams {
    pub max_speed: f32,
    pub lift_power: f32,
    pub gravity: f32,
    pub pitch_speed: f32,
    pub roll_speed: f32,
    pub yaw_speed: f32,
    pub max_tilt_deg: f32,
    pub air_drag: f32,
    pub spool_rate: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HeliState {
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub roll_deg: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub rotor_rpm: f32,
    pub main_rotor_deg: f32,
    pub tail_rotor_deg: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HeliInput {
    /// -1..1: kolektif (aşağı/yukarı itki).
    pub collective: f32,
    /// -1..1: ileri/geri eğim (W/S).
    pub pitch: f32,
    /// -1..1: sağ/sol yatış (A/D).
    pub roll: f32,
    /// -1..1: kuyruk rotoru dönüşü.
    pub yaw: f32,
    pub engine_on: bool,
    pub on_ground: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PlaneParams {
    pub max_speed: f32,
    pub stall_speed: f32,
    pub thrust_accel: f32,
    pub air_drag: f32,
    pub gravity: f32,
    pub pitch_speed: f32,
    pub roll_speed: f32,
    pub yaw_speed: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlaneState {
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub roll_deg: f32,
    pub throttle: f32,
    pub speed: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlaneInput {
    /// -1..1: gaz değişimi (W artırır, S azaltır).
    pub throttle_delta: f32,
    pub pitch: f32,
    pub roll: f32,
    pub yaw: f32,
    pub on_ground: bool,
}

fn wrap_deg(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

pub fn step_heli(mut s: HeliState, inp: HeliInput, p: &HeliParams) -> HeliState {
    let target_rpm = if inp.engine_on { 1.0 } else { 0.0 };
    let spool = p.spool_rate.max(0.06);
    s.rotor_rpm += (target_rpm - s.rotor_rpm).clamp(-spool, spool);

    let active = (s.rotor_rpm - 0.45).max(0.0) / 0.55; // 0..1 etkili kaldırma
    let pitch_in = inp.pitch.clamp(-1.0, 1.0);
    let roll_in = inp.roll.clamp(-1.0, 1.0);
    let yaw_in = inp.yaw.clamp(-1.0, 1.0);
    let coll = inp.collective.clamp(-1.0, 1.0);

    // Yumuşak eğim ve yatış geçişi (giriş bırakılınca 0'a pürüzsüz dengeleme).
    let target_pitch = if inp.on_ground { 0.0 } else { pitch_in * p.max_tilt_deg };
    let target_roll = if inp.on_ground { 0.0 } else { roll_in * p.max_tilt_deg };
    let smooth_p = (0.10 * p.pitch_speed).clamp(0.05, 0.22);
    let smooth_r = (0.10 * p.roll_speed).clamp(0.05, 0.22);
    s.pitch_deg += (target_pitch - s.pitch_deg) * smooth_p;
    s.roll_deg += (target_roll - s.roll_deg) * smooth_r;
    s.yaw_deg = wrap_deg(s.yaw_deg + yaw_in * 2.2 * p.yaw_speed * (0.35 + 0.65 * active));

    // Rotor itki vektörü: Horizon yaw 0 = +Z, +yaw = -X.
    let yaw_rad = s.yaw_deg.to_radians();
    let fwd_x = -yaw_rad.sin();
    let fwd_z = yaw_rad.cos();
    let right_x = -yaw_rad.cos();
    let right_z = -yaw_rad.sin();

    let pitch_rad = s.pitch_deg.to_radians();
    let roll_rad = s.roll_deg.to_radians();
    let tilt_cos = (pitch_rad.cos() * roll_rad.cos()).max(0.75);
    // Eğilince otomatik kaldırma telafisi: helikopter ileri giderken aniden çökmez.
    let hover = (p.gravity / tilt_cos) + coll * p.lift_power;
    let thrust = (hover * active).max(0.0);

    let ax = fwd_x * pitch_rad.sin() * thrust * 2.1 + right_x * roll_rad.sin() * thrust * 1.7;
    let az = fwd_z * pitch_rad.sin() * thrust * 2.1 + right_z * roll_rad.sin() * thrust * 1.7;
    let ay = thrust * tilt_cos - p.gravity;

    let h_drag = (1.0 - p.air_drag * 1.35).clamp(0.82, 0.98);
    let v_drag = if coll.abs() < 0.05 && inp.engine_on { 0.84 } else { (1.0 - p.air_drag * 2.2).clamp(0.82, 0.96) };
    s.vx = (s.vx + ax) * h_drag;
    s.vz = (s.vz + az) * h_drag;
    s.vy = (s.vy + ay) * v_drag;

    let horiz = (s.vx * s.vx + s.vz * s.vz).sqrt();
    if horiz > p.max_speed {
        let k = p.max_speed / horiz;
        s.vx *= k;
        s.vz *= k;
    }
    if inp.on_ground && s.vy < 0.0 {
        s.vy = 0.0;
        s.vx *= 0.78;
        s.vz *= 0.78;
    }

    s.main_rotor_deg = (s.main_rotor_deg + s.rotor_rpm * 38.0).rem_euclid(360.0);
    s.tail_rotor_deg = (s.tail_rotor_deg + s.rotor_rpm * 64.0).rem_euclid(360.0);
    s
}

pub fn step_plane(mut s: PlaneState, inp: PlaneInput, p: &PlaneParams) -> PlaneState {
    s.throttle = (s.throttle + inp.throttle_delta * 0.032).clamp(0.0, 1.0);
    let target_speed = s.throttle * p.max_speed;
    let accel_rate = if target_speed > s.speed { p.thrust_accel } else { p.air_drag * 1.4 };
    // Dalış/tırmanış enerji değişimi: burun aşağıda hız kazanır, yukarıda hız kaybeder.
    let energy_delta = if inp.on_ground { 0.0 } else { -s.pitch_deg.to_radians().sin() * p.gravity * 0.45 };
    s.speed = (s.speed + (target_speed - s.speed).clamp(-accel_rate, accel_rate) + energy_delta)
        .clamp(0.0, p.max_speed * 1.15);

    let authority = (s.speed / p.stall_speed.max(0.05)).clamp(0.0, 1.15);
    let pitch_in = inp.pitch.clamp(-1.0, 1.0);
    let roll_in = inp.roll.clamp(-1.0, 1.0);
    let yaw_in = inp.yaw.clamp(-1.0, 1.0);

    if inp.on_ground {
        s.roll_deg *= 0.82;
        s.pitch_deg = (s.pitch_deg + pitch_in * 1.6 * p.pitch_speed * authority).clamp(0.0, 22.0);
        if pitch_in.abs() < 0.05 {
            s.pitch_deg *= 0.90;
        }
        s.yaw_deg = wrap_deg(s.yaw_deg + yaw_in * 1.8 * p.yaw_speed);
    } else {
        if roll_in.abs() > 0.05 {
            let target_roll = (s.roll_deg + roll_in * 2.8 * p.roll_speed * authority).clamp(-65.0, 65.0);
            s.roll_deg += (target_roll - s.roll_deg) * 0.45;
        } else {
            // Giriş bırakılınca kanatlar yumuşakça yatay konuma düzleşir.
            s.roll_deg *= 0.90;
        }
        if pitch_in.abs() > 0.05 {
            let target_pitch = (s.pitch_deg + pitch_in * 2.0 * p.pitch_speed * authority).clamp(-60.0, 60.0);
            s.pitch_deg += (target_pitch - s.pitch_deg) * 0.45;
        } else {
            // Giriş bırakılınca burun çok hafif ufka dengelenir.
            s.pitch_deg *= 0.97;
        }
        // Stall kurtarma: havada hız stall eşiğinin altındaysa burun kendiliğinden aşağı iner.
        if s.speed < p.stall_speed * 0.85 {
            let deficit = (1.0 - s.speed / (p.stall_speed * 0.85).max(0.01)).clamp(0.0, 1.0);
            s.pitch_deg = (s.pitch_deg - deficit * 1.8).clamp(-60.0, 60.0);
        }
        // Yatışla yumuşak koordineli dönüş (bank-to-turn) + dümen.
        let bank_turn = (s.roll_deg / 45.0) * 1.45 * authority.min(1.0);
        s.yaw_deg = wrap_deg(s.yaw_deg + (yaw_in * 1.35 * p.yaw_speed + bank_turn));
    }

    let yaw_rad = s.yaw_deg.to_radians();
    let pitch_rad = s.pitch_deg.to_radians();
    let fwd_x = -yaw_rad.sin() * pitch_rad.cos();
    let fwd_y = pitch_rad.sin();
    let fwd_z = yaw_rad.cos() * pitch_rad.cos();

    let lift_factor = (s.speed / p.stall_speed.max(0.05)).powi(2).min(1.0);
    let desired_vx = fwd_x * s.speed;
    let desired_vz = fwd_z * s.speed;
    let desired_vy = fwd_y * s.speed * lift_factor - p.gravity * (1.0 - lift_factor);
    // Hız vektörüne yumuşak sönümleme: ani sarsıntısız akıcı uçuş.
    s.vx += (desired_vx - s.vx) * 0.35;
    s.vz += (desired_vz - s.vz) * 0.35;
    s.vy += (desired_vy - s.vy) * 0.35;
    if inp.on_ground && s.vy < 0.0 {
        s.vy = 0.0;
    }
    s
}

#[derive(Clone, Copy, Debug)]
pub struct AirshipParams {
    pub max_speed: f32,
    pub max_vertical_speed: f32,
    pub accel: f32,
    pub vertical_accel: f32,
    pub turn_speed: f32,
    pub drag: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AirshipState {
    pub yaw_deg: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AirshipInput {
    /// -1..1: ileri/geri.
    pub forward: f32,
    /// -1..1: sağ/sol dönüş.
    pub yaw: f32,
    /// -1..1: alçalma/yükselme.
    pub vertical: f32,
}

pub fn step_airship(mut s: AirshipState, inp: AirshipInput, p: &AirshipParams) -> AirshipState {
    let fwd = inp.forward.clamp(-1.0, 1.0);
    let yaw_in = inp.yaw.clamp(-1.0, 1.0);
    let vert = inp.vertical.clamp(-1.0, 1.0);

    s.yaw_deg = wrap_deg(s.yaw_deg + yaw_in * p.turn_speed);
    let rad = s.yaw_deg.to_radians();
    let (sin_y, cos_y) = rad.sin_cos();
    let fx = -sin_y;
    let fz = cos_y;

    s.vx += fx * fwd * p.accel;
    s.vz += fz * fwd * p.accel;
    s.vy += vert * p.vertical_accel;

    let keep = (1.0 - p.drag).clamp(0.5, 0.99);
    s.vx *= keep;
    s.vz *= keep;
    s.vy *= keep;

    let hspd = (s.vx * s.vx + s.vz * s.vz).sqrt();
    if hspd > p.max_speed && hspd > 1e-5 {
        let k = p.max_speed / hspd;
        s.vx *= k;
        s.vz *= k;
    }
    s.vy = s.vy.clamp(-p.max_vertical_speed, p.max_vertical_speed);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const AH6: HeliParams = HeliParams {
        max_speed: 1.05,
        lift_power: 0.06,
        gravity: 0.04,
        pitch_speed: 1.0,
        roll_speed: 0.75,
        yaw_speed: 1.0,
        max_tilt_deg: 30.0,
        air_drag: 0.04,
        spool_rate: 0.05,
    };

    const A10: PlaneParams = PlaneParams {
        max_speed: 1.8,
        stall_speed: 0.55,
        thrust_accel: 0.045,
        air_drag: 0.025,
        gravity: 0.04,
        pitch_speed: 1.0,
        roll_speed: 1.0,
        yaw_speed: 1.0,
    };

    #[test]
    fn heli_spools_up_and_climbs() {
        let mut s = HeliState::default();
        for _ in 0..30 {
            s = step_heli(s, HeliInput { collective: 1.0, engine_on: true, ..Default::default() }, &AH6);
        }
        assert!(s.rotor_rpm > 0.95);
        assert!(s.vy > 0.1, "helikopter yükselmeli: vy={}", s.vy);
    }

    #[test]
    fn heli_tilts_forward_and_accelerates() {
        let mut s = HeliState { rotor_rpm: 1.0, ..Default::default() };
        for _ in 0..25 {
            s = step_heli(s, HeliInput { pitch: 1.0, engine_on: true, ..Default::default() }, &AH6);
        }
        assert!(s.vz > 0.25, "ileri eğimle +Z hızlanmalı: vz={}", s.vz);
        assert!(s.pitch_deg > 10.0);
    }

    #[test]
    fn plane_accelerates_and_takes_off_above_stall() {
        let mut s = PlaneState::default();
        for _ in 0..40 {
            s = step_plane(s, PlaneInput { throttle_delta: 1.0, pitch: 0.5, on_ground: true, ..Default::default() }, &A10);
        }
        assert!(s.speed > A10.stall_speed, "kalkış hızına ulaşmalı: {}", s.speed);
        assert!(s.vy > 0.05, "burun yukarı + hız varken havalanmalı: vy={}", s.vy);
    }

    #[test]
    fn plane_stalls_at_low_speed() {
        let s = PlaneState { speed: 0.1, pitch_deg: 5.0, ..Default::default() };
        let next = step_plane(s, PlaneInput::default(), &A10);
        assert!(next.vy < 0.0, "stall hızının altında düşmeli: vy={}", next.vy);
    }

    #[test]
    fn airship_hovers_and_climbs() {
        const KIROV: AirshipParams = AirshipParams {
            max_speed: 0.45,
            max_vertical_speed: 0.22,
            accel: 0.025,
            vertical_accel: 0.02,
            turn_speed: 1.4,
            drag: 0.06,
        };
        let mut s = AirshipState::default();
        for _ in 0..20 {
            s = step_airship(s, AirshipInput { forward: 1.0, yaw: 0.0, vertical: 1.0 }, &KIROV);
        }
        assert!(s.vz > 0.2, "zeplin ileri gitmeli: vz={}", s.vz);
        assert!(s.vy > 0.1, "zeplin yükselmeli: vy={}", s.vy);
        for _ in 0..40 {
            s = step_airship(s, AirshipInput::default(), &KIROV);
        }
        assert!(s.vy.abs() < 0.05, "giriş yokken havada asılı kalmalı: vy={}", s.vy);
    }
}
