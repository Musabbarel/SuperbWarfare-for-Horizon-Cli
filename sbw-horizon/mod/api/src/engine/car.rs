// Kara aracı sürüşü, 20 TPS. Yatay hızlar blok/tick cinsindendir. Sayılar araç tablosundan gelir.

/// Hız ve ivme sınırları (blok/tick, blok/tick^2).
#[derive(Clone, Copy, Debug)]
pub struct DriveParams {
    pub max_forward_speed: f32,
    pub max_reverse_speed: f32,
    pub forward_acceleration: f32,
    pub reverse_acceleration: f32,
    pub brake_deceleration: f32,
    pub coast_deceleration: f32,
}

/// Direksiyon: açı girdiye tick başına `steer_rate` kadar yaklaşır (-1..1).
/// Tam dönüş `full_steering_speed` hızında ve üstünde; altında hızla orantılı (durunca ~0).
/// En yüksek hızda dönüş `1 - high_speed_loss` oranına düşer.
#[derive(Clone, Copy, Debug)]
pub struct SteerParams {
    pub steer_rate: f32,
    pub full_steering_speed: f32,
    pub max_turn_degrees: f32,
    pub high_speed_loss: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CarInput {
    /// İleri +1, geri -1.
    pub throttle: f32,
    /// Sağ +1, sol -1.
    pub steering: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CarStep {
    /// Yumuşatılmış direksiyon açısı (-1..1); sonraki tick'e geri verilir.
    pub steer_angle: f32,
    pub yaw_deg: f32,
    /// İleri harekette pozitif, geri harekette negatif.
    pub speed: f32,
    pub vx: f32,
    pub vz: f32,
}

/// Tek tick hesaplar. Çarpışmada çağıran kod bir sonraki adımın `speed` girdisini düşürebilir.
pub fn step(
    yaw_deg: f32,
    speed: f32,
    steer_angle: f32,
    input: CarInput,
    drive: &DriveParams,
    steer: &SteerParams,
) -> CarStep {
    let throttle = input.throttle.clamp(-1.0, 1.0);
    let steering = input.steering.clamp(-1.0, 1.0);
    let speed = speed.clamp(-drive.max_reverse_speed, drive.max_forward_speed);

    let speed = if throttle == 0.0 {
        approach(speed, 0.0, drive.coast_deceleration)
    } else if speed * throttle < 0.0 {
        approach(speed, 0.0, drive.brake_deceleration * throttle.abs())
    } else if throttle > 0.0 {
        approach(speed, throttle * drive.max_forward_speed, drive.forward_acceleration)
    } else {
        approach(speed, throttle * drive.max_reverse_speed, drive.reverse_acceleration)
    };

    let steer_angle = approach(steer_angle.clamp(-1.0, 1.0), steering, steer.steer_rate);
    // Durunca dönüş yok, hız arttıkça oran azalır, geri giderken yön değiştirir.
    let ramp = (speed / steer.full_steering_speed).clamp(-1.0, 1.0);
    let fade = 1.0 - steer.high_speed_loss * (speed.abs() / drive.max_forward_speed).min(1.0);
    let turn = ramp * fade * steer_angle * steer.max_turn_degrees;
    let yaw_deg = (yaw_deg + turn + 180.0).rem_euclid(360.0) - 180.0;
    // Minecraft: yaw 0 güneye (+Z), yaw 90 batıya (-X) bakar.
    let (sin_yaw, cos_yaw) = yaw_deg.to_radians().sin_cos();
    CarStep {
        steer_angle,
        yaw_deg,
        speed,
        vx: -sin_yaw * speed,
        vz: cos_yaw * speed,
    }
}

fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= max_delta {
        target
    } else {
        current + delta.signum() * max_delta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVE: DriveParams = DriveParams {
        max_forward_speed: 0.44,
        max_reverse_speed: 0.17,
        forward_acceleration: 0.028,
        reverse_acceleration: 0.020,
        brake_deceleration: 0.065,
        coast_deceleration: 0.014,
    };
    const STEER: SteerParams = SteerParams {
        steer_rate: 0.15,
        full_steering_speed: 0.20,
        max_turn_degrees: 2.5,
        high_speed_loss: 0.5,
    };

    fn input(throttle: f32, steering: f32) -> CarInput {
        CarInput { throttle, steering }
    }

    #[test]
    fn steering_eases_toward_input() {
        let a = step(0.0, 0.3, 0.0, input(1.0, 1.0), &DRIVE, &STEER);
        assert!((a.steer_angle - 0.15).abs() < 1e-6);
        let b = step(a.yaw_deg, a.speed, a.steer_angle, input(1.0, 1.0), &DRIVE, &STEER);
        assert!((b.steer_angle - 0.30).abs() < 1e-6);
        // Girdi bırakılınca açı kademeli döner.
        let c = step(0.0, 0.3, 1.0, input(1.0, 0.0), &DRIVE, &STEER);
        assert!((c.steer_angle - 0.85).abs() < 1e-6);
    }

    #[test]
    fn turn_is_capped() {
        let (mut yaw, mut speed, mut angle) = (0.0, 0.2, 0.0);
        for _ in 0..40 {
            let s = step(yaw, speed, angle, input(1.0, 1.0), &DRIVE, &STEER);
            assert!(s.steer_angle <= 1.0);
            let delta = (s.yaw_deg - yaw + 180.0).rem_euclid(360.0) - 180.0;
            assert!(delta.abs() <= STEER.max_turn_degrees + 1e-4);
            (yaw, speed, angle) = (s.yaw_deg, s.speed, s.steer_angle);
        }
    }

    #[test]
    fn no_turn_when_stationary_and_less_at_top_speed() {
        let s = step(10.0, 0.0, 1.0, input(0.0, 1.0), &DRIVE, &STEER);
        assert_eq!(s.yaw_deg, 10.0);
        let slow = step(0.0, 0.18, 1.0, input(0.0, 1.0), &DRIVE, &STEER);
        let fast = step(0.0, 0.44, 1.0, input(1.0, 1.0), &DRIVE, &STEER);
        assert!(fast.yaw_deg.abs() < slow.yaw_deg.abs() || slow.yaw_deg == 0.0);
        assert!(fast.yaw_deg.abs() > 0.0);
    }

    #[test]
    fn reverse_flips_turn_direction() {
        let fwd = step(0.0, 0.2, 1.0, input(1.0, 1.0), &DRIVE, &STEER);
        let back = step(0.0, -0.15, 1.0, input(-1.0, 1.0), &DRIVE, &STEER);
        assert!(back.speed < 0.0);
        assert!(fwd.yaw_deg * back.yaw_deg < 0.0);
    }
}
