// Paletli arac surusu (tank), 20 TPS. Yatay hizlar blok/tick cinsindendir.
// Kendi basina yeterli: `super::` kullanmaz (mod tarafinda `sbw_track` modulu olarak da derlenir, bkz. sync-engine.sh).
// Orijinal SBW `trackEngine`: yerinde donus VAR (hiz sifirken de doner); sol/sag palet farki `TrackDifferential`.

/// Hiz/ivme ve donus sayilari.
#[derive(Clone, Copy, Debug)]
pub struct TrackParams {
    pub max_forward_speed: f32,
    pub max_reverse_speed: f32,
    pub forward_acceleration: f32,
    pub reverse_acceleration: f32,
    pub brake_deceleration: f32,
    pub coast_deceleration: f32,
    /// Direksiyon acisi girdiye tick basina bu kadar yaklasir (0..1).
    pub steer_rate: f32,
    /// Tam direksiyonda tick basina en cok donus (derece); hiz sifirken de gecerli.
    pub turn_degrees: f32,
    /// En yuksek hizda donusun kaybettigi oran (0..1).
    pub high_speed_loss: f32,
    /// Palet animasyonu/hiz farki carpani (T-90A 0.6, ZTZ-99A 1.7, BMP-2 0.8).
    pub differential: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TrackStep {
    pub steer_angle: f32,
    pub yaw_deg: f32,
    /// Ileri +, geri -.
    pub speed: f32,
    pub vx: f32,
    pub vz: f32,
    /// Sol/sag palet hizi (blok/tick); saga donuste sol palet hizli.
    pub left: f32,
    pub right: f32,
}

/// Tek tick. `throttle`: ileri +1, geri -1; `steering`: sag +1, sol -1.
pub fn step(yaw_deg: f32, speed: f32, steer_angle: f32, throttle: f32, steering: f32, p: &TrackParams) -> TrackStep {
    let throttle = throttle.clamp(-1.0, 1.0);
    let steering = steering.clamp(-1.0, 1.0);
    let speed = speed.clamp(-p.max_reverse_speed, p.max_forward_speed);
    let speed = if throttle == 0.0 {
        approach(speed, 0.0, p.coast_deceleration)
    } else if speed * throttle < 0.0 {
        approach(speed, 0.0, p.brake_deceleration * throttle.abs())
    } else if throttle > 0.0 {
        approach(speed, throttle * p.max_forward_speed, p.forward_acceleration)
    } else {
        approach(speed, throttle * p.max_reverse_speed, p.reverse_acceleration)
    };

    let steer_angle = approach(steer_angle.clamp(-1.0, 1.0), steering, p.steer_rate);
    // Yerinde donus: hiz carpani yok; yalniz yuksek hizda azalir. Geri giderken yon degismez (palet mantigi).
    let fade = 1.0 - p.high_speed_loss * (speed.abs() / p.max_forward_speed).min(1.0);
    let turn = steer_angle * p.turn_degrees * fade;
    let yaw_deg = (yaw_deg + turn + 180.0).rem_euclid(360.0) - 180.0;
    // Minecraft: yaw 0 +Z'ye bakar, yaw arttikca saga doner.
    let (sin_yaw, cos_yaw) = yaw_deg.to_radians().sin_cos();
    let turn_rad = turn.to_radians();
    TrackStep {
        steer_angle,
        yaw_deg,
        speed,
        vx: -sin_yaw * speed,
        vz: cos_yaw * speed,
        left: speed + p.differential * turn_rad,
        right: speed - p.differential * turn_rad,
    }
}

fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= max_delta { target } else { current + delta.signum() * max_delta }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T-90A (kayit 27): MaxForward 0.78 / MaxBackward 0.5, TrackDifferential 0.6. Sodayo olcegi (x0.297) ile blok/tick.
    const T90: TrackParams = TrackParams {
        max_forward_speed: 0.232,
        max_reverse_speed: 0.149,
        forward_acceleration: 0.012,
        reverse_acceleration: 0.010,
        brake_deceleration: 0.04,
        coast_deceleration: 0.008,
        steer_rate: 0.2,
        turn_degrees: 2.5,
        high_speed_loss: 0.5,
        differential: 0.6,
    };

    #[test]
    fn turns_in_place_without_moving() {
        let (mut yaw, mut angle) = (0.0, 0.0);
        for _ in 0..10 {
            let s = step(yaw, 0.0, angle, 0.0, 1.0, &T90);
            assert_eq!((s.vx, s.vz, s.speed), (0.0, 0.0, 0.0));
            (yaw, angle) = (s.yaw_deg, s.steer_angle);
        }
        assert!(yaw > 10.0, "yerinde donmeli: {yaw}");
    }

    #[test]
    fn right_turn_runs_left_track_faster_and_pivots_tracks_opposite() {
        let s = step(0.0, 0.0, 1.0, 0.0, 1.0, &T90);
        assert!(s.yaw_deg > 0.0);
        assert!(s.left > 0.0 && s.right < 0.0, "yerinde donuste paletler ters: {} {}", s.left, s.right);
        let moving = step(0.0, 0.2, 1.0, 1.0, 1.0, &T90);
        assert!(moving.left > moving.right);
    }

    #[test]
    fn differential_scales_track_difference() {
        let a = step(0.0, 0.1, 1.0, 1.0, 1.0, &T90);
        let wide = TrackParams { differential: 1.7, ..T90 };
        let b = step(0.0, 0.1, 1.0, 1.0, 1.0, &wide);
        let (da, db) = (a.left - a.right, b.left - b.right);
        assert!((db / da - 1.7 / 0.6).abs() < 1e-3, "{da} {db}");
    }

    #[test]
    fn speed_limits_and_coasting() {
        let (mut speed, mut forward) = (0.0, 0.0f32);
        for _ in 0..60 {
            speed = step(0.0, speed, 0.0, 1.0, 0.0, &T90).speed;
            forward = forward.max(speed);
        }
        assert!((forward - 0.232).abs() < 1e-6);
        let back = (0..80).fold(0.0, |s, _| step(0.0, s, 0.0, -1.0, 0.0, &T90).speed);
        assert!((back + 0.149).abs() < 1e-6);
        let coast = step(0.0, 0.232, 0.0, 0.0, 0.0, &T90).speed;
        assert!(coast < 0.232 && coast > 0.0);
    }

    #[test]
    fn turn_is_capped_and_slower_at_top_speed() {
        let slow = step(0.0, 0.0, 1.0, 0.0, 1.0, &T90).yaw_deg;
        let fast = step(0.0, 0.232, 1.0, 1.0, 1.0, &T90).yaw_deg;
        assert!(slow <= T90.turn_degrees + 1e-5);
        assert!(fast < slow && fast > 0.0);
    }
}
