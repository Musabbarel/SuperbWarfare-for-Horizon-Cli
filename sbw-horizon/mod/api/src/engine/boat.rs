// Saf Rust su aracı (tekne) fiziği (20 TPS, yatay hızlar blok/tick, Horizon bağımsız).
// Kaynak: SBW 0.8.9.2 `speedboat` & `tiny_speedboat` JSON parametreleri (`kayitlar/31-su-araclari-hazirlik.md`).
// Not: Orijinal Kotlin `shipEngine` iç formülleri yerelde olmadığından DOGRULANMADI;
// kaldırma/sürüklenme/yatış katsayıları oyun içi testle ince ayarlanabilir.

#[derive(Clone, Copy, Debug)]
pub struct BoatParams {
    pub max_forward_speed: f32,
    pub max_reverse_speed: f32,
    pub forward_accel: f32,
    pub reverse_accel: f32,
    pub brake_decel: f32,
    pub water_drag: f32,
    pub land_drag: f32,
    pub land_thrust_scale: f32,
    pub steer_rate: f32,
    pub max_turn_degrees: f32,
    pub min_turn_factor: f32,
    pub high_speed_loss: f32,
    pub buoyancy: f32,
    pub gravity: f32,
    pub water_draft: f32,
    pub vertical_damping: f32,
    pub body_roll_rate: f32,
    pub max_roll_degrees: f32,
    pub prop_spin_per_speed: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BoatState {
    pub yaw_deg: f32,
    pub speed: f32,
    pub vy: f32,
    pub steer_angle: f32,
    pub roll_deg: f32,
    pub prop_deg: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BoatWater {
    pub in_water: bool,
    /// Tekne altındaki su yüzeyi Y koordinatı (`Some(y)` ise su var).
    pub surface_y: Option<f64>,
    pub current_y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct BoatStep {
    pub state: BoatState,
    pub vx: f32,
    pub vz: f32,
    pub dy: f32,
    pub rudder_deg: f32,
}

fn wrap_deg(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

pub fn step(state: BoatState, throttle: f32, steering: f32, water: BoatWater, p: &BoatParams) -> BoatStep {
    let throttle = throttle.clamp(-1.0, 1.0);
    let steering = steering.clamp(-1.0, 1.0);

    // 1. İtki ve sürüklenme (suda tam itki + uzun süzülme; karada çok zayıf itki + yüksek sürtünme).
    let thrust_scale = if water.in_water { 1.0 } else { p.land_thrust_scale };
    let drag = if water.in_water { p.water_drag } else { p.land_drag };
    let mut speed = state.speed;
    if throttle > 0.0 {
        let accel = if speed < 0.0 { p.brake_decel } else { p.forward_accel };
        speed += throttle * accel * thrust_scale;
    } else if throttle < 0.0 {
        let accel = if speed > 0.0 { p.brake_decel } else { p.reverse_accel };
        speed += throttle * accel * thrust_scale;
    } else {
        // Gaz kesilince süzülme sürtünmesi.
        if speed.abs() <= drag {
            speed = 0.0;
        } else {
            speed -= speed.signum() * drag;
        }
    }
    if !water.in_water && speed.abs() > 0.0 {
        // Karada ekstra sürtünme.
        if speed.abs() <= p.land_drag {
            speed = 0.0;
        } else {
            speed -= speed.signum() * p.land_drag * 0.5;
        }
    }
    let max_fwd = if water.in_water { p.max_forward_speed } else { p.max_forward_speed * p.land_thrust_scale };
    let max_rev = if water.in_water { p.max_reverse_speed } else { p.max_reverse_speed * p.land_thrust_scale };
    speed = speed.clamp(-max_rev, max_fwd);

    // 2. Dümen ve dönüş (suda tam dönüş, dururken de kıyıdan kurtulmak için min_turn_factor).
    let steer_angle = (state.steer_angle + (steering - state.steer_angle) * p.steer_rate).clamp(-1.0, 1.0);
    let speed_norm = (speed.abs() / p.max_forward_speed.max(1e-4)).clamp(0.0, 1.0);
    let turn_base = if water.in_water {
        let low = p.min_turn_factor + (1.0 - p.min_turn_factor) * speed_norm;
        let high = 1.0 - p.high_speed_loss * speed_norm * speed_norm;
        low * high
    } else {
        p.land_thrust_scale * 0.5
    };
    let dir_sign = if speed < -0.02 { -1.0 } else { 1.0 };
    let yaw_deg = wrap_deg(state.yaw_deg + steer_angle * p.max_turn_degrees * turn_base * dir_sign);

    // 3. Yüzme ve dikey denge (buoyancy + yerçekimi + sönümleme).
    let mut vy = state.vy;
    if let Some(surface_y) = water.surface_y {
        let target_y = surface_y - f64::from(p.water_draft);
        let depth = (target_y - water.current_y) as f32;
        if depth > 0.0 {
            vy += (depth * p.buoyancy * 2.5).min(p.buoyancy * 2.0);
        } else {
            vy -= p.gravity;
        }
        vy *= p.vertical_damping;
        // Su yüzeyine çok yakınsa küçük salınımı sabitle.
        if depth.abs() < 0.01 && vy.abs() < 0.005 {
            vy = 0.0;
        }
    } else {
        vy = (vy - p.gravity).max(-1.2);
    }

    // 4. Gövde yatışı (roll) ve pervane açısı.
    let target_roll = if water.in_water {
        (steer_angle * speed_norm * p.body_roll_rate * 14.0).clamp(-p.max_roll_degrees, p.max_roll_degrees)
    } else {
        0.0
    };
    let roll_deg = state.roll_deg + (target_roll - state.roll_deg) * 0.18;
    let prop_delta = (throttle.abs() * 12.0 + speed.abs() * p.prop_spin_per_speed) * if water.in_water { 1.0 } else { 0.3 };
    let prop_deg = (state.prop_deg + prop_delta).rem_euclid(360.0);

    // Horizon yön kuralı: yaw 0 = +Z, yaw arttıkça -X.
    let rad = yaw_deg.to_radians();
    let vx = -rad.sin() * speed;
    let vz = rad.cos() * speed;

    BoatStep {
        state: BoatState { yaw_deg, speed, vy, steer_angle, roll_deg, prop_deg },
        vx,
        vz,
        dy: vy,
        rudder_deg: -steer_angle * 35.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEEDBOAT: BoatParams = BoatParams {
        max_forward_speed: 0.45,
        max_reverse_speed: 0.30,
        forward_accel: 0.025,
        reverse_accel: 0.018,
        brake_decel: 0.035,
        water_drag: 0.008,
        land_drag: 0.08,
        land_thrust_scale: 0.08,
        steer_rate: 0.15,
        max_turn_degrees: 3.5,
        min_turn_factor: 0.25,
        high_speed_loss: 0.35,
        buoyancy: 0.09,
        gravity: 0.04,
        water_draft: 0.35,
        vertical_damping: 0.75,
        body_roll_rate: 0.8,
        max_roll_degrees: 18.0,
        prop_spin_per_speed: 90.0,
    };

    #[test]
    fn accelerates_and_coasts_on_water() {
        let mut s = BoatState::default();
        let w = BoatWater { in_water: true, surface_y: Some(63.0), current_y: 62.65 };
        for _ in 0..40 {
            s = step(s, 1.0, 0.0, w, &SPEEDBOAT).state;
        }
        assert!((s.speed - SPEEDBOAT.max_forward_speed).abs() < 1e-3);
        let after_10 = (0..10).fold(s, |st, _| step(st, 0.0, 0.0, w, &SPEEDBOAT).state);
        assert!(after_10.speed > 0.2, "tekne suda bir süre süzülmeli: {}", after_10.speed);
    }

    #[test]
    fn stops_quickly_on_land() {
        let mut s = BoatState { speed: 0.40, ..Default::default() };
        let land = BoatWater { in_water: false, surface_y: None, current_y: 64.0 };
        for _ in 0..5 {
            s = step(s, 0.0, 0.0, land, &SPEEDBOAT).state;
        }
        assert!(s.speed.abs() < 0.01, "karada hızla durmalı: {}", s.speed);
        let driven = step(BoatState::default(), 1.0, 0.0, land, &SPEEDBOAT).state;
        assert!(driven.speed < 0.05, "karada araba gibi gidememeli: {}", driven.speed);
    }

    #[test]
    fn floats_toward_water_draft() {
        let mut s = BoatState::default();
        let mut y = 61.5f64;
        for _ in 0..60 {
            let out = step(s, 0.0, 0.0, BoatWater { in_water: true, surface_y: Some(63.0), current_y: y }, &SPEEDBOAT);
            s = out.state;
            y += f64::from(out.dy);
        }
        let target = 63.0 - f64::from(SPEEDBOAT.water_draft);
        assert!((y - target).abs() < 0.15, "su yüzeyine oturmalı: y={y}, target={target}");
    }

    #[test]
    fn turns_and_rolls_then_levels_out() {
        let w = BoatWater { in_water: true, surface_y: Some(63.0), current_y: 62.65 };
        let mut s = BoatState { speed: 0.35, ..Default::default() };
        for _ in 0..20 {
            s = step(s, 1.0, 1.0, w, &SPEEDBOAT).state;
        }
        assert!(s.yaw_deg > 10.0);
        assert!(s.roll_deg.abs() > 2.0);
        for _ in 0..40 {
            s = step(s, 0.0, 0.0, w, &SPEEDBOAT).state;
        }
        assert!(s.roll_deg.abs() < 0.5, "düzde yatış sıfıra dönmeli: {}", s.roll_deg);
    }

    #[test]
    fn propeller_spins_faster_with_speed() {
        let w = BoatWater { in_water: true, surface_y: Some(63.0), current_y: 62.65 };
        let idle = step(BoatState::default(), 0.0, 0.0, w, &SPEEDBOAT).state.prop_deg;
        let fast = step(BoatState { speed: 0.4, ..Default::default() }, 1.0, 0.0, w, &SPEEDBOAT).state.prop_deg;
        assert!(fast > idle + 20.0);
    }
}
