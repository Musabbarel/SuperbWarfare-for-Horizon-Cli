use std::{
    cell::RefCell,
    ops::ControlFlow,
    sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
};

use horizon_client::{
    mobs::{
        Mob,
        sbw_car_drive_engine::{CarInput, step},
        sbw_vehicle_defs::{VehicleDef, car_bounds, vehicle},
    },
    sprint::Keys,
};
use horizon_core::geometry::{Aabb, Vec3};

use super::{
    Game, Screen,
    lan::LanHost,
    sbw_car_inventory::{consume_fuel, has_fuel},
    sbw_world::{self, VehicleFeed},
};

// WanderingTrader ve ortak hareket yolu bu geçici yuvayı kullanmıyor.
const SPEED_SLOT: usize = 3;
// Direksiyon açısı (f32 bit). Yalnız Shulker/Piglin/Happy Ghast/balık kullanır; WanderingTrader kullanmaz
// (counter alanını kullandığı için o seçilmedi). Yuva 2: yalnız Shulker (mobs/shulker.rs) kullanıyor.
const STEER_SLOT: usize = 2;
const LIFT_STEP: f64 = 0.25;
const PROBE: f64 = 0.08;

// Taret açıları scratch[0]'da (yaw, pitch; yüzde derece, i16'şar). WanderingTrader scratch[0]'ı kullanmıyor
// (Horizon 66f3981: yalnız piglin/shulker/happy ghast/sniffer yazıyor).
const TURRET_SLOT: usize = 0;
// Oyuncunun koltuğu (tek oyunculu: aynı anda tek binici). Çok oyunculu koltuk durumu DOGRULANMADI/desteksiz.
static SEAT: AtomicU8 = AtomicU8::new(0);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
// Alt+sayı hotbar'ı da değiştirir (native_key iptal edilemez); bir sonraki tick'te eski yuvaya döner.
const NO_SLOT: usize = usize::MAX;
static RESTORE_HOTBAR: AtomicUsize = AtomicUsize::new(NO_SLOT);

thread_local! {
    // LAN hub'ı konuğun turunda Game'den ödünç alınmış olabilir.
    static GUEST_VEHICLES: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn capture_guest_vehicles(game: &Game<'_>, host: &LanHost, conn: u32) {
    if game.lan_acting == Some(conn) {
        return;
    }
    GUEST_VEHICLES.with_borrow_mut(|vehicles| {
        vehicles.clear();
        vehicles.extend(game.riding);
        vehicles.extend(
            host.hub.guests.iter()
                .filter(|guest| guest.conn != conn)
                .filter_map(|guest| guest.vehicle),
        );
    });
}

/// Koltuk `seat` için dünya konumu; taret koltukları taret yaw'ıyla (`turret_yaw`, araca göre) döner.
fn seat_position(def: &VehicleDef, position: Vec3, yaw: f32, seat: usize, turret_yaw: f32) -> Vec3 {
    let seat = def.seats.get(seat).unwrap_or(&def.seats[0]);
    let local = match def.turret {
        Some(turret) if seat.turret => turret.pos.add_vector(seat.pos.rotate_y(-turret_yaw.to_radians())),
        _ => seat.pos,
    };
    position.add_vector(local.rotate_y(-yaw.to_radians()))
}

/// (yaw araca göre, pitch yukarı pozitif), derece.
pub fn turret_angles(car: &Mob) -> (f32, f32) {
    let packed = car.extra.scratch[TURRET_SLOT] as u32;
    (f32::from((packed >> 16) as u16 as i16) / 100.0, f32::from(packed as u16 as i16) / 100.0)
}

fn set_turret_angles(car: &mut Mob, yaw: f32, pitch: f32) {
    let (y, p) = ((yaw * 100.0).round() as i16, (pitch * 100.0).round() as i16);
    car.extra.scratch[TURRET_SLOT] = ((u32::from(y as u16) << 16) | u32::from(p as u16)) as i32;
}

fn wrap_deg(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

// Horizon bakış vektörü: yaw 0 = +Z, pitch pozitif = aşağı.
fn look_vector(yaw: f32, pitch: f32) -> [f64; 3] {
    let (y, p) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
}

/// `native_key` (sbw_car_key.rs): Alt izleme, Alt+1..9 koltuk değişimi, sol tık = ateş.
/// Bu istemcinin oturduğu koltuk (tek oyunculu).
pub fn local_seat() -> usize {
    usize::from(SEAT.load(Ordering::Relaxed))
}

pub(super) fn on_key(game: &mut Game<'_>, key: &str, pressed: bool) {
    match key {
        "key.keyboard.left.alt" | "key.keyboard.right.alt" => ALT_DOWN.store(pressed, Ordering::Relaxed),
        "key.mouse.left" => sbw_world::set_fire(pressed && matches!(game.screen, Screen::Playing)),
        "key.mouse.right" => sbw_world::set_aim(pressed && matches!(game.screen, Screen::Playing)),
        _ => {
            let Some(n) = key.strip_prefix("key.keyboard.").and_then(|d| d.parse::<usize>().ok()) else {
                return;
            };
            if !pressed || n == 0 || !(ALT_DOWN.load(Ordering::Relaxed) || game.modifiers.alt_key()) || !matches!(game.screen, Screen::Playing) {
                return;
            }
            let Some(index) = game.mount_index() else { return };
            let Some(def) = vehicle(&game.mobs[index].kind.id) else { return };
            RESTORE_HOTBAR.store(game.selected, Ordering::Relaxed);
            // Binici tek (board dolu aracı reddeder): koltuk çakışması yok; yalnız geçerli numara.
            if n <= def.seats.len() {
                SEAT.store((n - 1) as u8, Ordering::Relaxed);
            }
        }
    }
}

fn player_bounds_at(game: &Game<'_>, position: Vec3) -> Option<Aabb> {
    Some(game.player.as_ref()?.dimensions.bounds(position))
}

fn steer_angle(car: &Mob) -> f32 {
    f32::from_bits(car.extra.scratch[STEER_SLOT] as u32)
}

pub fn speed(car: &Mob) -> f32 {
    f32::from_bits(car.extra.scratch[SPEED_SLOT] as u32)
}

pub(super) fn board(game: &mut Game<'_>, entity: i32, kind: &str, claimed: &mut bool) {
    let Some(def) = vehicle(kind) else {
        return;
    };
    if game.remote.is_some() || *claimed {
        return;
    }
    *claimed = true;
    let id = entity as u32;
    if game.riding.is_some() || !game.may_board() || game.spectator() {
        return;
    }
    let occupied = if game.lan_acting.is_some() {
        GUEST_VEHICLES.with_borrow(|vehicles| vehicles.contains(&id))
    } else {
        game.ridden_by_guest(id)
    };
    if occupied || game.mobs.iter().any(|p| p.extra.mount == Some(id) && !p.removed && p.alive()) {
        return;
    }
    let Some(index) = game.mobs.iter().position(|car| {
        car.id == id && car.kind.id == def.id && !car.removed && car.alive()
    }) else {
        return;
    };
    let car = &game.mobs[index];
    let Some(bounds) = player_bounds_at(game, seat_position(def, car.position, car.yaw, 0, 0.0)) else {
        return;
    };
    if game.sbw_car_space_clear(bounds, Some(id)) && game.native_may_board(id) {
        game.mobs[index].extra.scratch[SPEED_SLOT] = 0;
        game.mobs[index].extra.scratch[STEER_SLOT] = 0;
        SEAT.store(0, Ordering::Relaxed);
        game.start_riding(id);
    }
}

fn can_drive_to(game: &Game<'_>, def: &VehicleDef, car: &Mob, position: Vec3, yaw: f32) -> bool {
    // Yalnız gövde: koltuktaki oyuncu kutusu alçak tavanda aracı durdurmasın.
    game.sbw_car_space_clear(car_bounds(def, position, yaw), Some(car.id))
}

// Aracın şablonu yerçekimsiz. Her tick zemine doğru kısa adımlarla ilerle;
// ilk çarpışmada konumu blok şeklinin üst yüzeyine yaklaştır.
fn settle_ground(game: &Game<'_>, def: &VehicleDef, car: &Mob, mut position: Vec3, yaw: f32) -> (Vec3, bool) {
    for _ in 0..4 {
        let lower = position.add_vector(Vec3::new(0.0, -PROBE, 0.0));
        if can_drive_to(game, def, car, lower, yaw) {
            position = lower;
            continue;
        }
        let (mut clear, mut blocked) = (0.0, PROBE);
        for _ in 0..8 {
            let drop = (clear + blocked) / 2.0;
            if can_drive_to(game, def, car, position.add_vector(Vec3::new(0.0, -drop, 0.0)), yaw) {
                clear = drop;
            } else {
                blocked = drop;
            }
        }
        position.y -= clear;
        return (position, true);
    }
    (position, false)
}

fn dismount_spot(game: &Game<'_>, def: &VehicleDef, car: &Mob) -> Option<Vec3> {
    let bounds = car_bounds(def, car.position, car.yaw);
    let min = bounds.min_position();
    let max = bounds.max_position();
    let clearance = f64::from(game.player.as_ref()?.dimensions.width) / 2.0 + 0.05;
    let side = Vec3::new(1.0, 0.0, 0.0).rotate_y(-car.yaw.to_radians());
    let mut sides = if side.x.abs() >= side.z.abs() {
        [
            Vec3::new(max.x + clearance, car.position.y, car.position.z),
            Vec3::new(min.x - clearance, car.position.y, car.position.z),
        ]
    } else {
        [
            Vec3::new(car.position.x, car.position.y, max.z + clearance),
            Vec3::new(car.position.x, car.position.y, min.z - clearance),
        ]
    };
    if side.x + side.z < 0.0 {
        sides.swap(0, 1);
    }
    sides.into_iter()
        .chain([Vec3::new(car.position.x, max.y, car.position.z)])
        .find(|&position| {
            player_bounds_at(game, position)
                .is_some_and(|bounds| game.sbw_car_space_clear(bounds, Some(car.id)))
        })
}

pub(super) fn tick(game: &mut Game<'_>, keys: Keys) -> ControlFlow<bool> {
    let Some(index) = game.mount_index() else {
        return ControlFlow::Continue(());
    };
    let car = &game.mobs[index];
    let Some(def) = vehicle(&car.kind.id) else {
        return ControlFlow::Continue(());
    };
    if let slot @ 0..=8 = RESTORE_HOTBAR.swap(NO_SLOT, Ordering::Relaxed) {
        game.selected = slot;
    }
    if !matches!(game.screen, Screen::Playing) {
        sbw_world::set_fire(false);
    }
    if !car.alive() || car.removed {
        game.mobs[index].extra.scratch[SPEED_SLOT] = 0;
        game.dismount_mount();
        sbw_world::clear_feed();
        return ControlFlow::Break(true);
    }
    if keys.shift {
        if let Some(position) = dismount_spot(game, def, car) {
            game.dismount_mount();
            sbw_world::clear_feed();
            if game.riding.is_none() {
                game.mobs[index].extra.scratch[SPEED_SLOT] = 0;
                game.mobs[index].extra.scratch[STEER_SLOT] = 0;
                if let Some(player) = game.player.as_mut() {
                    player.position = position;
                    player.velocity = Vec3::ZERO;
                }
            }
        }
        return ControlFlow::Break(true);
    }
    if game.remote.is_some() {
        return ControlFlow::Break(true);
    }

    // Yalnız koltuk 0'dayken sürülür.
    let mut keys = keys;
    let seat = usize::from(SEAT.load(Ordering::Relaxed));
    if seat != 0 {
        keys.forward = false;
        keys.backward = false;
        keys.left = false;
        keys.right = false;
    }
    let mut throttle = i32::from(keys.forward) as f32 - i32::from(keys.backward) as f32;
    if throttle != 0.0 && !has_fuel(game, car) {
        throttle = 0.0;
    }
    let movement = step(
        car.yaw,
        speed(car),
        steer_angle(car),
        CarInput {
            throttle,
            steering: i32::from(keys.right) as f32 - i32::from(keys.left) as f32,
        },
        &def.drive,
        &def.steer,
    );
    let (mut position, mut yaw) = (car.position, car.yaw);
    let yaw_delta = (movement.yaw_deg - car.yaw + 180.0).rem_euclid(360.0) - 180.0;
    let mut next_speed = movement.speed;
    let subdivisions = (f64::from(movement.speed.abs()) / PROBE).ceil() as u32;
    let grounded = !can_drive_to(
        game, def, car, car.position.add_vector(Vec3::new(0.0, -0.002, 0.0)), car.yaw,
    );
    // Önce düz ilerle, olmazsa basamağa çık; çıkış 0.25'lik adımlarla en düşük geçerli yükseklikte.
    let advance = |from: Vec3, x: f64, z: f64, yaw: f32, may_lift: bool| -> Option<Vec3> {
        let target = Vec3::new(x, from.y, z);
        if can_drive_to(game, def, car, target, yaw) {
            return Some(target);
        }
        if !may_lift {
            return None;
        }
        (1..)
            .map(|i| f64::from(i) * LIFT_STEP)
            .take_while(|h| *h <= def.step_height + 1e-9)
            .find_map(|h| {
                let lift = Vec3::new(0.0, h, 0.0);
                (can_drive_to(game, def, car, from.add_vector(lift), yaw)
                    && can_drive_to(game, def, car, target.add_vector(lift), yaw))
                .then(|| target.add_vector(lift))
            })
    };
    let (mut lifted, mut slid) = (false, false);
    for part in 1..=subdivisions {
        let factor = f64::from(part) / f64::from(subdivisions);
        let x = car.position.x + f64::from(movement.vx) * factor;
        let z = car.position.z + f64::from(movement.vz) * factor;
        let target_yaw = car.yaw + yaw_delta * factor as f32;
        // Sıra: yeni yaw ile ilerle, eski yaw ile ilerle, x ekseninde kay, z ekseninde kay.
        let attempts = [
            (x, z, target_yaw, false),
            (x, z, yaw, false),
            (x, position.z, target_yaw, true),
            (x, position.z, yaw, true),
            (position.x, z, target_yaw, true),
            (position.x, z, yaw, true),
        ];
        let moved = attempts.iter().find_map(|&(ax, az, ayaw, is_slide)| {
            advance(position, ax, az, ayaw, grounded && !lifted).map(|p| (p, ayaw, is_slide))
        });
        if let Some((next, next_yaw, is_slide)) = moved {
            lifted |= next.y > position.y;
            slid |= is_slide;
            position = next;
            yaw = next_yaw;
            continue;
        }
        // Hiç ilerleyemedi: yalnız dönmeyi dene, hızı sıfırla.
        if can_drive_to(game, def, car, position, target_yaw) {
            yaw = target_yaw;
        }
        next_speed = 0.0;
        break;
    }
    if slid {
        next_speed *= 0.7;
    }

    let (position, on_ground) = settle_ground(game, def, car, position, yaw);
    let car = &mut game.mobs[index];
    car.extra.scratch[SPEED_SLOT] = next_speed.to_bits() as i32;
    // Tekerlek dönüş açısı (derece, yarıçap 0.5 blok), render için (sbw_car_render.rs).
    let wheel = (f32::from_bits(car.extra.scratch[1] as u32) + next_speed / 0.5 * 57.29578) % 360.0;
    car.extra.scratch[1] = wheel.to_bits() as i32;
    let (turret_yaw, turret_pitch) = turret_angles(car);
    sbw_world::set_vehicle_view([turret_yaw, turret_pitch, wheel, movement.steer_angle, next_speed]);
    car.extra.scratch[STEER_SLOT] = movement.steer_angle.to_bits() as i32;
    if car.position != position || car.yaw != yaw || car.on_ground != on_ground {
        car.position = position;
        car.yaw = yaw;
        car.body_yaw = yaw;
        car.head_yaw = yaw;
        car.on_ground = on_ground;
        car.velocity = Vec3::ZERO;
        car.needs_sync = true;
    }
    if next_speed != 0.0 {
        consume_fuel(game, index, next_speed.abs());
    }
    update_turret(game, index, def, seat);
    ControlFlow::Break(true)
}

// Taret, silahlı koltuktaki oyuncunun bakışını (hız sınırlı) izler; sbw_world besleme durumunu yazar.
fn update_turret(game: &mut Game<'_>, index: usize, def: &VehicleDef, seat: usize) {
    let armed = def.turret.filter(|t| t.controller == seat);
    if let Some(t) = armed {
        let (turret_yaw, turret_pitch) = turret_angles(&game.mobs[index]);
        let pitch_up = (-game.pitch).clamp(t.pitch_min, t.pitch_max);
        game.pitch = -pitch_up;
        let want_yaw = wrap_deg(game.yaw - game.mobs[index].yaw);
        let yaw = wrap_deg(turret_yaw + wrap_deg(want_yaw - turret_yaw).clamp(-t.yaw_speed, t.yaw_speed));
        let pitch = turret_pitch + (pitch_up - turret_pitch).clamp(-t.pitch_speed, t.pitch_speed);
        set_turret_angles(&mut game.mobs[index], yaw, pitch);
    }
    let car = &game.mobs[index];
    let (turret_yaw, turret_pitch) = turret_angles(car);
    let world_yaw = car.yaw + turret_yaw;
    let dir = look_vector(world_yaw, -turret_pitch);
    let mut muzzle = [0.0; 3];
    if let Some(t) = def.turret {
        let pivot = car.position.add_vector(t.pos.rotate_y(-car.yaw.to_radians()));
        let base = pivot.add_vector(t.barrel.rotate_y(-world_yaw.to_radians()));
        muzzle = [base.x + dir[0], base.y + dir[1], base.z + dir[2]];
    }
    let vehicle = car.id;
    let Some(feet) = game.player.as_ref().map(|p| p.position) else { return };
    let armed_mask = def.turret.map_or(0u16, |t| 1 << t.controller);
    let feed = VehicleFeed {
        stamp_ms: 0,
        uuid: horizon_client::lan::playerdata::ints_uuid(game.level.ensure_player_uuid()),
        vehicle,
        weapon: def.turret.map_or(0, |t| t.weapon),
        armed_seat: armed.is_some(),
        seat: seat as u8,
        seat_count: def.seats.len() as u8,
        armed_mask,
        muzzle,
        dir,
        eye: [feet.x, feet.y + 1.62, feet.z],
        look: look_vector(game.yaw, game.pitch),
    };
    sbw_world::set_feed(feed, game.options.player_name.as_deref());
}

pub(super) fn position_rider(game: &mut Game<'_>) -> ControlFlow<()> {
    let Some(index) = game.mount_index() else {
        return ControlFlow::Continue(());
    };
    let car = &game.mobs[index];
    let Some(def) = vehicle(&car.kind.id) else {
        return ControlFlow::Continue(());
    };
    let seat = usize::from(SEAT.load(Ordering::Relaxed));
    let at = seat_position(def, car.position, car.yaw, seat, turret_angles(car).0);
    let first = game.posed_rider != game.riding;
    game.posed_rider = game.riding;
    if let Some(player) = game.player.as_mut() {
        game.previous_position = if first { at } else { player.position };
        player.position = at;
        player.velocity = Vec3::ZERO;
        player.fall_distance = 0.0;
    }
    // Binerken bakış aracın yönüne döner; sonrasında 360° serbest (kullanıcı isteği, eski ±80° sınırı kaldırıldı).
    if game.remote.is_some() && first {
        game.yaw = car.yaw;
    }
    ControlFlow::Break(())
}
