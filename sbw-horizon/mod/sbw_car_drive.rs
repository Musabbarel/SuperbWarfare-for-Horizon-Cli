use std::{
    cell::RefCell,
    collections::HashMap,
    ops::ControlFlow,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use horizon_client::{
    blocks::Fluid,
    mobs::{
        Mob,
        sbw_aircraft::{self, AirshipInput, AirshipState, HeliInput, HeliState, PlaneInput, PlaneState},
        sbw_boat::{self, BoatParams, BoatState, BoatWater},
        sbw_car_drive_engine::{CarInput, CarStep, step},
        sbw_track,
        sbw_vehicle_defs::{Motor, VehicleDef, car_bounds, seat_turret, turret_frame, vehicle},
        sbw_vehicle_weapon::{WeaponDef, next_ammo, weapon},
    },
    sprint::Keys,
};
use horizon_core::geometry::{Aabb, Vec3};

use super::{
    Game, Screen,
    lan::LanHost,
    sbw_car_inventory::{consume_fuel, fuel_ratio, has_fuel},
    sbw_world::{self, MAX_TURRETS, VehicleFeed, VehicleView},
};

// WanderingTrader ve ortak hareket yolu bu geçici yuvayı kullanmıyor.
const SPEED_SLOT: usize = 3;
// Direksiyon açısı (f32 bit). Yalnız Shulker/Piglin/Happy Ghast/balık kullanır; WanderingTrader kullanmaz
// (counter alanını kullandığı için o seçilmedi). Yuva 2: yalnız Shulker (mobs/shulker.rs) kullanıyor.
const STEER_SLOT: usize = 2;
const LIFT_STEP: f64 = 0.25;
const PROBE: f64 = 0.08;

// 0. taretin açıları scratch[0]'da (yaw, pitch; yüzde derece, i16'şar). WanderingTrader scratch[0]'ı kullanmıyor
// (Horizon 66f3981: yalnız piglin/shulker/happy ghast/sniffer yazıyor). Diğer taretler için scratch'te yer yok:
// araç kimliğine göre bellek içi tablo (yalnız binilen araç görünür, bkz. sbw_world::VehicleView).
const TURRET_SLOT: usize = 0;
static EXTRA_TURRETS: Mutex<Option<HashMap<u32, [[f32; 2]; MAX_TURRETS]>>> = Mutex::new(None);
// Tekne dinamik durumu (vy, roll_deg, prop_deg) — araç kimliğine göre bellek içi tablo.
static BOAT_DYN: Mutex<Option<HashMap<u32, (f32, f32, f32)>>> = Mutex::new(None);
// Helikopter ve uçak dinamik durumu — araç kimliğine göre bellek içi tablo.
static HELI_DYN: Mutex<Option<HashMap<u32, HeliState>>> = Mutex::new(None);
static PLANE_DYN: Mutex<Option<HashMap<u32, PlaneState>>> = Mutex::new(None);
static AIRSHIP_DYN: Mutex<Option<HashMap<u32, AirshipState>>> = Mutex::new(None);

/// Uçak mancınığı fırlatması: uçağa kalkış hızı, tam gaz ve hafif burun yukarı eğim verir.
pub(crate) fn catapult_launch(car_id: u32, yaw_deg: f32, launch_speed: f32) {
    let rad = yaw_deg.to_radians();
    let vx = -rad.sin() * launch_speed;
    let vz = rad.cos() * launch_speed;
    let mut map = PLANE_DYN.lock().unwrap();
    let entry = map.get_or_insert_with(HashMap::new).entry(car_id).or_default();
    entry.yaw_deg = yaw_deg;
    entry.pitch_deg = -12.0;
    entry.roll_deg = 0.0;
    entry.throttle = 1.0;
    entry.speed = entry.speed.max(launch_speed);
    entry.vx = vx;
    entry.vy = 0.28;
    entry.vz = vz;
}
/// FPV Dron uzaktan kontrolünde pilotun orijinal konumu (çıkınca buraya geri döner, dron son yerinde kalır).
static DRONE_PILOT_HOME: Mutex<Option<HashMap<u128, Vec3>>> = Mutex::new(None);

fn set_pilot_home(uuid: u128, at: Vec3) {
    DRONE_PILOT_HOME.lock().unwrap().get_or_insert_with(HashMap::new).insert(uuid, at);
}

fn take_pilot_home(uuid: u128) -> Option<Vec3> {
    DRONE_PILOT_HOME.lock().unwrap().as_mut()?.remove(&uuid)
}

/// Kamera dronu (sunucu): dron id -> (sahip oyuncu, döneceği araç id, sağ tık bırakıldı mı). Silahsız;
/// sağ tık (bırakıldıktan sonra yeni basış) / Shift ile araca dönülür.
static CAMERA_DRONES: Mutex<Option<HashMap<u32, (u128, u32, bool)>>> = Mutex::new(None);

pub fn is_camera_drone(id: u32) -> bool {
    CAMERA_DRONES.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(&id))
}

/// Sunucu: araç yok olunca tüm sürüş/dinamik tablolarını temizle (bellek sızıntısını önler).
pub(super) fn forget_vehicle(id: u32) {
    if let Some(m) = EXTRA_TURRETS.lock().unwrap().as_mut() { m.remove(&id); }
    if let Some(m) = BOAT_DYN.lock().unwrap().as_mut() { m.remove(&id); }
    if let Some(m) = HELI_DYN.lock().unwrap().as_mut() { m.remove(&id); }
    if let Some(m) = PLANE_DYN.lock().unwrap().as_mut() { m.remove(&id); }
    if let Some(m) = AIRSHIP_DYN.lock().unwrap().as_mut() { m.remove(&id); }
    if let Some(s) = HOVER_LOCK.lock().unwrap().as_mut() { s.remove(&id); }
    if let Some(m) = IDLE_FALL.lock().unwrap().as_mut() { m.remove(&id); }
    if let Some(m) = CAMERA_DRONES.lock().unwrap().as_mut() {
        m.retain(|&drone_id, &mut (_, veh_id, _)| drone_id != id && veh_id != id);
    }
}

/// Sunucu: oyuncu çıkınca dron pilot evi ve kamera dronu kayıtlarını temizle.
pub(super) fn forget_player(uuid: u128) {
    let _ = take_pilot_home(uuid);
    if let Some(m) = CAMERA_DRONES.lock().unwrap().as_mut() {
        m.retain(|_, &mut (owner, _, _)| owner != uuid);
    }
}

/// Sunucu: araçtan kamera dronuna geçiş. Dron aracın 3 blok üstünde doğar; oyuncu drona biner.
fn launch_camera_drone(game: &mut Game<'_>, index: usize, uuid: u128) -> bool {
    let car = &game.mobs[index];
    let (vehicle_id, yaw) = (car.id, car.yaw);
    let at = car.position.add_vector(Vec3::new(0.0, 3.0, 0.0));
    let dim = game.dim.id().to_owned();
    let mut nbt = horizon_world::nbt::Compound::new();
    nbt.insert(
        "Rotation".into(),
        horizon_world::nbt::Tag::List(vec![horizon_world::nbt::Tag::Float(yaw.to_bits()), horizon_world::nbt::Tag::Float(0)]),
    );
    let Some(id) = game.native_summon(&dim, "sbw:drone", [at.x, at.y, at.z], nbt) else { return false };
    if !game.mobs.iter().any(|m| m.id == id && !m.removed) {
        return false;
    }
    game.dismount_mount();
    if game.riding.is_some() {
        let _ = game.native_remove_mob(&dim, id);
        return false;
    }
    CAMERA_DRONES.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, (uuid, vehicle_id, false));
    sbw_world::clear_feed(uuid);
    if let Some(p) = game.player.as_mut() {
        p.position = at;
        p.velocity = Vec3::ZERO;
    }
    game.start_riding(id);
    true
}

/// Sunucu: kamera dronundan araca dönüş. Dron kaldırılır; araç boşsa yeniden binilir, değilse yanına inilir.
fn return_from_camera(game: &mut Game<'_>, uuid: u128, drone_id: u32, vehicle_id: u32) {
    let dim = game.dim.id().to_owned();
    game.dismount_mount();
    sbw_world::clear_feed(uuid);
    if let Some(m) = CAMERA_DRONES.lock().unwrap().as_mut() {
        m.remove(&drone_id);
    }
    let _ = game.native_remove_mob(&dim, drone_id);
    let Some(vi) = game.mobs.iter().position(|m| m.id == vehicle_id && !m.removed && m.alive()) else { return };
    let Some(def) = vehicle(&game.mobs[vi].kind.id) else { return };
    if !vehicle_occupied(game, vehicle_id) {
        let at = game.mobs[vi].position;
        if let Some(p) = game.player.as_mut() {
            p.position = at;
            p.velocity = Vec3::ZERO;
        }
        game.start_riding(vehicle_id);
        if game.riding == Some(vehicle_id) {
            return;
        }
    }
    if let Some(at) = dismount_spot(game, def, &game.mobs[vi])
        && let Some(p) = game.player.as_mut()
    {
        p.position = at;
        p.velocity = Vec3::ZERO;
    }
}

/// Araçta başka binici var mı (LAN konukları dahil).
fn vehicle_occupied(game: &Game<'_>, id: u32) -> bool {
    let guest = if game.lan_acting.is_some() {
        GUEST_VEHICLES.with_borrow(|vehicles| vehicles.contains(&id))
    } else {
        game.ridden_by_guest(id)
    };
    guest || game.mobs.iter().any(|p| p.extra.mount == Some(id) && !p.removed && p.alive())
}

/// Sunucuda sürüş/biniş hook'unu tetikleyen oyuncu (`as_guest`; sahip de konuk). 0 = bilinmiyor.
fn acting_uuid(game: &Game<'_>) -> u128 {
    game.lan_acting_uuid.unwrap_or(0)
}

/// Sunucu: oyuncunun istediği koltuk (araç koltuk sayısıyla sınırlı).
fn server_seat(uuid: u128, def: &VehicleDef) -> usize {
    usize::from(sbw_world::input(uuid).seat).min(def.seats.len().saturating_sub(1))
}
/// Askı kilitli helikopterler (H): sürücüsüz de olduğu yerde sabit kalır.
static HOVER_LOCK: Mutex<Option<std::collections::HashSet<u32>>> = Mutex::new(None);
/// Sürülmeyen aracın düşme hızı (blok/tick).
static IDLE_FALL: Mutex<Option<HashMap<u32, f64>>> = Mutex::new(None);

pub fn hover_locked(id: u32) -> bool {
    HOVER_LOCK.lock().unwrap().as_ref().is_some_and(|s| s.contains(&id))
}

fn toggle_hover(id: u32) {
    let mut g = HOVER_LOCK.lock().unwrap();
    let set = g.get_or_insert_with(Default::default);
    if !set.remove(&id) {
        set.insert(id);
    }
}

/// Sürülmeyen araçlar: şablon yerçekimsiz (sbw_car_join) olduğundan inen sürücü aracı havada bırakmasın.
/// Askı kilitli helikopter ve suda duran araç düşmez; düşen araç yere oturunca hız sıfırlanır.
pub(super) fn idle_fall(game: &mut Game<'_>) {
    let mut ridden: Vec<u32> = game.riding.into_iter().collect();
    if let Some(host) = game.lan.as_ref() {
        ridden.extend(host.hub.guests.iter().filter_map(|g| g.vehicle));
    }
    for index in 0..game.mobs.len() {
        let car = &game.mobs[index];
        if car.removed || !car.alive() || ridden.contains(&car.id) || hover_locked(car.id) {
            continue;
        }
        let Some(def) = vehicle(&car.kind.id) else { continue };
        // Zeplin (havadan hafif) ve FPV dron bırakıldığı yerde süzülür.
        if matches!(def.motor, Motor::Airship(_)) || def.id == "sbw:drone" {
            continue;
        }
        let id = car.id;
        if car.on_ground && !can_drive_to(game, def, car, car.position.add_vector(Vec3::new(0.0, -PROBE, 0.0)), car.yaw) {
            continue;
        }
        if sample_water_surface(game, def, car.position).is_some_and(|sy| car.position.y <= sy + 0.35) {
            continue;
        }
        let v = {
            let mut g = IDLE_FALL.lock().unwrap();
            let e = g.get_or_insert_with(HashMap::new).entry(id).or_insert(0.0);
            *e = (*e + 0.06).min(2.5);
            *e
        };
        let target = car.position.add_vector(Vec3::new(0.0, -v, 0.0));
        let (position, landed) = if can_drive_to(game, def, car, target, car.yaw) {
            (target, false)
        } else {
            let (p, g) = settle_ground(game, def, car, car.position, car.yaw);
            (p, g || p == car.position)
        };
        if landed && let Some(m) = IDLE_FALL.lock().unwrap().as_mut() {
            m.remove(&id);
        }
        let car = &mut game.mobs[index];
        car.position = position;
        car.on_ground = landed;
        car.velocity = Vec3::ZERO;
        car.extra.scratch[SPEED_SLOT] = 0;
        car.needs_sync = true;
    }
}

const AMPHIBIOUS_BOAT: BoatParams = BoatParams {
    max_forward_speed: 0.30,
    max_reverse_speed: 0.14,
    forward_accel: 0.018,
    reverse_accel: 0.014,
    brake_decel: 0.04,
    water_drag: 0.06,
    land_drag: 0.25,
    land_thrust_scale: 0.25,
    steer_rate: 0.14,
    max_turn_degrees: 2.2,
    min_turn_factor: 0.5,
    high_speed_loss: 0.2,
    buoyancy: 0.16,
    gravity: 0.04,
    water_draft: 0.35,
    vertical_damping: 0.20,
    body_roll_rate: 0.15,
    max_roll_degrees: 4.0,
    prop_spin_per_speed: 0.0,
};
// İstemci: Alt basılı mı (Alt+1..9 koltuk). Koltuğun kendisi girdi paketinde (sbw_world::VehicleInput.seat).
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

/// Koltuk `seat` için dünya konumu; taret koltukları taret yaw'ıyla (`angles`, taret başına [yaw, pitch]) döner.
fn seat_position(def: &VehicleDef, position: Vec3, yaw: f32, seat: usize, angles: &[[f32; 2]]) -> Vec3 {
    let seat = def.seats.get(seat).unwrap_or(&def.seats[0]);
    let local = match seat.turret {
        Some(i) if usize::from(i) < def.turrets.len() => {
            let (pivot, turret_yaw) = turret_frame(def, angles, usize::from(i));
            pivot.add_vector(seat.pos.rotate_y(-turret_yaw.to_radians()))
        }
        _ => seat.pos,
    };
    position.add_vector(local.rotate_y(-yaw.to_radians()))
}

/// Taret başına [yaw (ebeveyne göre), pitch yukarı pozitif], derece.
/// Sunucu: bu boyuttaki araçların yayın durumları (`all` = hepsi, değilse yalnız son sürülenler).
pub(super) fn vehicle_states(game: &Game<'_>, all: bool) -> Vec<sbw_world::VehicleState> {
    game.mobs
        .iter()
        .filter(|m| !m.removed && vehicle(&m.kind.id).is_some())
        .filter_map(|m| {
            sbw_world::vehicle_state(m.id, [m.position.x, m.position.y, m.position.z], turret_angles(m), !all)
        })
        .collect()
}

pub fn turret_angles(car: &Mob) -> [[f32; 2]; MAX_TURRETS] {
    let mut angles = EXTRA_TURRETS.lock().unwrap().as_ref().and_then(|m| m.get(&car.id).copied()).unwrap_or_default();
    let packed = car.extra.scratch[TURRET_SLOT] as u32;
    angles[0] = [f32::from((packed >> 16) as u16 as i16) / 100.0, f32::from(packed as u16 as i16) / 100.0];
    angles
}

fn set_turret_angles(car: &mut Mob, angles: &[[f32; 2]; MAX_TURRETS]) {
    let (y, p) = ((angles[0][0] * 100.0).round() as i16, (angles[0][1] * 100.0).round() as i16);
    car.extra.scratch[TURRET_SLOT] = ((u32::from(y as u16) << 16) | u32::from(p as u16)) as i32;
    let mut extra = EXTRA_TURRETS.lock().unwrap();
    let map = extra.get_or_insert_with(HashMap::new);
    if angles[1..].iter().any(|a| *a != [0.0; 2]) || map.contains_key(&car.id) {
        map.insert(car.id, *angles);
    }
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
/// İstemci: bu pencerenin oyuncusunun oturduğu koltuk (sunucunun beslemesinden; yoksa istenen koltuk).
pub fn local_seat() -> usize {
    sbw_world::feed().map_or(usize::from(sbw_world::client_input().seat), |f| usize::from(f.seat))
}

pub(super) fn on_key(game: &mut Game<'_>, key: &str, pressed: bool) {
    match key {
        "key.keyboard.left.alt" | "key.keyboard.right.alt" => ALT_DOWN.store(pressed, Ordering::Relaxed),
        "key.mouse.left" => {
            let on = pressed && matches!(game.screen, Screen::Playing);
            sbw_world::with_client_input(|i| i.fire = on);
        }
        "key.mouse.right" => {
            let on = pressed && matches!(game.screen, Screen::Playing);
            sbw_world::with_client_input(|i| i.aim = on);
        }
        // H: helikopter askı kilidi (yalnız sürücü); kilitliyken sürücüsüz de havada sabit kalır.
        "key.keyboard.h" if pressed && matches!(game.screen, Screen::Playing) && local_seat() == 0 => {
            if let Some(index) = game.mount_index()
                && vehicle(&game.mobs[index].kind.id).is_some_and(|d| matches!(d.motor, Motor::Heli(_)))
            {
                sbw_world::with_client_input(|i| i.hover_n = i.hover_n.wrapping_add(1));
            }
        }
        // N: seçili silahın sonraki mermi türü. V: duman yelpazesi (def.smoke olan araçta).
        "key.keyboard.n" | "key.keyboard.v" if pressed && matches!(game.screen, Screen::Playing) => {
            let Some(index) = game.mount_index() else { return };
            let Some(def) = vehicle(&game.mobs[index].kind.id) else { return };
            if key == "key.keyboard.v" {
                if def.smoke.is_some() || def.has_flare() {
                    sbw_world::with_client_input(|i| i.smoke_n = i.smoke_n.wrapping_add(1));
                }
            } else if let Some((i, w)) = selected_weapon(def, local_seat(), &sbw_world::client_input()) {
                let next = next_ammo(w, sbw_world::client_input().ammo_for(i));
                sbw_world::with_client_input(|input| input.ammo[i.min(7)] = next as u8);
            }
        }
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
            // Araç başına tek binici (board dolu aracı reddeder): koltuk çakışması yok; sunucu da sınırlar.
            if n <= def.seats.len() {
                sbw_world::reset_client_selection();
                sbw_world::with_client_input(|i| i.seat = (n - 1) as u8);
            }
        }
    }
}

/// Koltuğun seçili silahı: (listedeki sırası, tanım).
fn selected_weapon(def: &VehicleDef, seat: usize, input: &sbw_world::VehicleInput) -> Option<(usize, &'static WeaponDef)> {
    let weapons = def.seats.get(seat)?.weapons;
    let index = usize::from(input.weapon).min(weapons.len().checked_sub(1)?);
    Some((index, weapon(weapons[index])?))
}

/// Fare tekerleği (`hook = "wheel"`): silahlı koltukta tekerleği yutar (hotbar kaymasın) ve birden çok silah varsa
/// sıradakine geçer.
pub(super) fn on_wheel(game: &mut Game<'_>, steps: f32, claimed: &mut bool) {
    let Some(index) = game.mount_index() else { return };
    let Some(def) = vehicle(&game.mobs[index].kind.id) else { return };
    let seat = local_seat();
    let count = def.seats.get(seat).map_or(0, |s| s.weapons.len());
    if count == 0 {
        return;
    }
    *claimed = true;
    if count > 1 && steps != 0.0 {
        let cur = usize::from(sbw_world::client_input().weapon).min(count - 1);
        let next = (cur + if steps > 0.0 { 1 } else { count - 1 }) % count;
        sbw_world::with_client_input(|i| i.weapon = next as u8);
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
    if vehicle_occupied(game, id) {
        return;
    }
    let Some(index) = game.mobs.iter().position(|car| {
        car.id == id && car.kind.id == def.id && !car.removed && car.alive()
    }) else {
        return;
    };
    let car = &game.mobs[index];
    let Some(bounds) = player_bounds_at(game, seat_position(def, car.position, car.yaw, 0, &[[0.0; 2]; MAX_TURRETS])) else {
        return;
    };
    if def.id == "sbw:drone" {
        let holding_ctrl = game
            .inventory
            .get(game.selected)
            .and_then(|s| s.as_ref())
            .is_some_and(|s| &*s.item == "sbw:drone_controller")
            || game.offhand.as_ref().is_some_and(|s| &*s.item == "sbw:drone_controller");
        if !holding_ctrl {
            return;
        }
        let uuid = acting_uuid(game);
        sbw_world::set_linked_drone(uuid, id);
        if let Some(p) = game.player.as_ref() {
            set_pilot_home(uuid, p.position);
        }
        game.mobs[index].extra.scratch[SPEED_SLOT] = 0;
        game.mobs[index].extra.scratch[STEER_SLOT] = 0;
        sbw_world::reset_input(uuid);
        game.start_riding(id);
        return;
    }
    if game.sbw_car_space_clear(bounds, Some(id)) && game.native_may_board(id) {
        game.mobs[index].extra.scratch[SPEED_SLOT] = 0;
        game.mobs[index].extra.scratch[STEER_SLOT] = 0;
        sbw_world::reset_input(acting_uuid(game));
        game.start_riding(id);
    }
}

fn can_drive_to(game: &Game<'_>, def: &VehicleDef, car: &Mob, position: Vec3, yaw: f32) -> bool {
    // Yalnız gövde: koltuktaki oyuncu kutusu alçak tavanda aracı durdurmasın.
    game.sbw_car_space_clear(car_bounds(def, position, yaw), Some(car.id))
}

// Aracın şablonu yerçekimsiz. Her tick zemine doğru kısa adımlarla ilerle;
// ilk çarpışmada konumu blok şeklinin üst yüzeyine yaklaştır.
/// Tekne gövdesi altındaki su yüzeyini (en yüksek Y) örnekler.
fn sample_water_surface(game: &Game<'_>, def: &VehicleDef, pos: Vec3) -> Option<f64> {
    let base_y = pos.y.floor() as i32;
    let hw = (def.half_width * 0.6) as f64;
    let hl = (def.half_length * 0.5) as f64;
    let offsets = [
        (0.0, 0.0),
        (hw, hl),
        (-hw, hl),
        (hw, -hl),
        (-hw, -hl),
    ];
    let mut best: Option<f64> = None;
    for (ox, oz) in offsets {
        let bx = (pos.x + ox).floor() as i32;
        let bz = (pos.z + oz).floor() as i32;
        for dy in [1, 0, -1] {
            if let Some((h, _)) = game.fluid_height_of(bx, base_y + dy, bz, Some(Fluid::Water)) {
                let sy = f64::from(base_y + dy) + f64::from(h);
                best = Some(best.map_or(sy, |b| b.max(sy)));
                break;
            }
        }
    }
    best
}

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
    let uuid = acting_uuid(game);
    let Some(index) = game.mount_index() else {
        if game.remote.is_none() && sbw_world::take_drone_toggle(uuid) {
            let lid = sbw_world::linked_drone(uuid);
            if lid != 0
                && game.mobs.iter().any(|m| m.id == lid && m.kind.id == "sbw:drone" && !m.removed && m.alive())
            {
                if let Some(p) = game.player.as_ref() {
                    set_pilot_home(uuid, p.position);
                }
                sbw_world::reset_input(uuid);
                game.start_riding(lid);
                return ControlFlow::Break(true);
            }
        }
        return ControlFlow::Continue(());
    };
    let car = &game.mobs[index];
    let Some(def) = vehicle(&car.kind.id) else {
        return ControlFlow::Continue(());
    };
    let is_drone = def.id == "sbw:drone";
    // Kamera dronu: sağ tık, Shift veya dronun düşmesi araca döndürür.
    let aim = sbw_world::input(uuid).aim;
    let camera = CAMERA_DRONES.lock().unwrap().as_mut().and_then(|m| m.get_mut(&car.id)).map(|e| {
        let ready = e.2;
        e.2 |= !aim;
        (e.1, ready)
    });
    if let Some((vehicle_id, ready)) = camera
        && (keys.shift || (ready && aim) || !car.alive() || car.removed)
    {
        let drone_id = car.id;
        return_from_camera(game, uuid, drone_id, vehicle_id);
        return ControlFlow::Break(true);
    }
    if camera.is_none() && sbw_world::take_camera_drone(uuid) && launch_camera_drone(game, index, uuid) {
        return ControlFlow::Break(true);
    }
    let car = &game.mobs[index];
    if !car.alive() || car.removed {
        game.mobs[index].extra.scratch[SPEED_SLOT] = 0;
        game.dismount_mount();
        sbw_world::clear_feed(uuid);
        sbw_world::reset_input(uuid);
        if is_drone
            && let Some(home) = take_pilot_home(uuid)
            && let Some(player) = game.player.as_mut()
        {
            player.position = home;
            player.velocity = Vec3::ZERO;
        }
        return ControlFlow::Break(true);
    }
    let drone_exit = is_drone && sbw_world::take_drone_toggle(uuid);
    if keys.shift || drone_exit {
        let target_pos = if is_drone {
            take_pilot_home(uuid).or_else(|| dismount_spot(game, def, car))
        } else {
            dismount_spot(game, def, car)
        };
        if let Some(position) = target_pos {
            game.dismount_mount();
            sbw_world::clear_feed(uuid);
            sbw_world::reset_input(uuid);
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

    // Yalnız koltuk 0'dayken ve araç broken (enkaz) değilken sürülür.
    let broken = sbw_world::is_broken(car.id);
    let mut keys = keys;
    let seat = server_seat(uuid, def);
    if seat == 0 && sbw_world::take_hover(uuid) && matches!(def.motor, Motor::Heli(_)) {
        toggle_hover(car.id);
    }
    if seat != 0 || broken {
        keys.forward = false;
        keys.backward = false;
        keys.left = false;
        keys.right = false;
    }
    let mut throttle = i32::from(keys.forward) as f32 - i32::from(keys.backward) as f32;
    if throttle != 0.0 && !has_fuel(game, car) {
        throttle = 0.0;
    }
    let steering = i32::from(keys.right) as f32 - i32::from(keys.left) as f32;
    let mut boat_dy: Option<f32> = None;
    let mut boat_roll = 0.0f32;
    let mut boat_pitch = 0.0f32;
    let mut boat_prop = 0.0f32;
    let mut heli_main_rotor = 0.0f32;
    let mut heli_tail_rotor = 0.0f32;
    let mut boat_in_water = false;
    let mut is_airborne_heli = false;
    let (movement, tracks) = if broken {
        (
            CarStep { steer_angle: steer_angle(car), yaw_deg: car.yaw, speed: 0.0, vx: 0.0, vz: 0.0 },
            [0.0; 2],
        )
    } else {
        match &def.motor {
            Motor::Wheel => {
                let surface_y = if def.is_amphibious() { sample_water_surface(game, def, car.position) } else { None };
                if let Some(sy) = surface_y.filter(|&sy| car.position.y <= sy + 0.35) {
                    boat_in_water = true;
                    let (vy, roll_deg, prop_deg) = BOAT_DYN.lock().unwrap().as_ref().and_then(|m| m.get(&car.id).copied()).unwrap_or((0.0, 0.0, 0.0));
                    let st = BoatState { yaw_deg: car.yaw, speed: speed(car), vy, steer_angle: steer_angle(car), roll_deg, prop_deg };
                    let b = sbw_boat::step(st, throttle, steering, BoatWater { in_water: true, surface_y: Some(sy), current_y: car.position.y }, &AMPHIBIOUS_BOAT);
                    BOAT_DYN.lock().unwrap().get_or_insert_with(HashMap::new).insert(car.id, (b.state.vy, b.state.roll_deg, b.state.prop_deg));
                    boat_dy = Some(b.dy);
                    boat_roll = b.state.roll_deg;
                    (CarStep { steer_angle: b.state.steer_angle, yaw_deg: b.state.yaw_deg, speed: b.state.speed, vx: b.vx, vz: b.vz }, [0.0; 2])
                } else {
                    (
                        step(car.yaw, speed(car), steer_angle(car), CarInput { throttle, steering }, &def.drive, &def.steer),
                        [0.0; 2],
                    )
                }
            }
            Motor::Track(params) => {
                let surface_y = if def.is_amphibious() { sample_water_surface(game, def, car.position) } else { None };
                if let Some(sy) = surface_y.filter(|&sy| car.position.y <= sy + 0.35) {
                    boat_in_water = true;
                    let (vy, roll_deg, prop_deg) = BOAT_DYN.lock().unwrap().as_ref().and_then(|m| m.get(&car.id).copied()).unwrap_or((0.0, 0.0, 0.0));
                    let st = BoatState { yaw_deg: car.yaw, speed: speed(car), vy, steer_angle: steer_angle(car), roll_deg, prop_deg };
                    let b = sbw_boat::step(st, throttle, steering, BoatWater { in_water: true, surface_y: Some(sy), current_y: car.position.y }, &AMPHIBIOUS_BOAT);
                    BOAT_DYN.lock().unwrap().get_or_insert_with(HashMap::new).insert(car.id, (b.state.vy, b.state.roll_deg, b.state.prop_deg));
                    boat_dy = Some(b.dy);
                    boat_roll = b.state.roll_deg;
                    (CarStep { steer_angle: b.state.steer_angle, yaw_deg: b.state.yaw_deg, speed: b.state.speed, vx: b.vx, vz: b.vz }, [b.state.speed, b.state.speed])
                } else {
                    let t = sbw_track::step(car.yaw, speed(car), steer_angle(car), throttle, steering, params);
                    (
                        CarStep { steer_angle: t.steer_angle, yaw_deg: t.yaw_deg, speed: t.speed, vx: t.vx, vz: t.vz },
                        [t.left, t.right],
                    )
                }
            }
            Motor::Boat(params) => {
                let surface_y = sample_water_surface(game, def, car.position);
                let in_water = surface_y.is_some_and(|sy| car.position.y <= sy + 0.35);
                boat_in_water = in_water;
                let (vy, roll_deg, prop_deg) = BOAT_DYN
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|m| m.get(&car.id).copied())
                    .unwrap_or((0.0, 0.0, 0.0));
                let st = BoatState {
                    yaw_deg: car.yaw,
                    speed: speed(car),
                    vy,
                    steer_angle: steer_angle(car),
                    roll_deg,
                    prop_deg,
                };
                let b = sbw_boat::step(
                    st,
                    throttle,
                    steering,
                    BoatWater { in_water, surface_y, current_y: car.position.y },
                    params,
                );
                BOAT_DYN
                    .lock()
                    .unwrap()
                    .get_or_insert_with(HashMap::new)
                    .insert(car.id, (b.state.vy, b.state.roll_deg, b.state.prop_deg));
                boat_dy = Some(b.dy);
                boat_roll = b.state.roll_deg;
                boat_prop = b.state.prop_deg;
                (
                    CarStep {
                        steer_angle: b.state.steer_angle,
                        yaw_deg: b.state.yaw_deg,
                        speed: b.state.speed,
                        vx: b.vx,
                        vz: b.vz,
                    },
                    [0.0; 2],
                )
            }
            Motor::Heli(params) => {
                let on_ground = !can_drive_to(
                    game, def, car, car.position.add_vector(Vec3::new(0.0, -0.05, 0.0)), car.yaw,
                );
                let mut prev = HELI_DYN
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|m| m.get(&car.id).copied())
                    .unwrap_or_else(|| HeliState { yaw_deg: car.yaw, ..Default::default() });
                prev.yaw_deg = car.yaw;
                let collective = i32::from(keys.jump) as f32 - i32::from(keys.sprint) as f32;
                let yaw_err = if seat == 0 { wrap_deg(game.yaw - car.yaw) } else { 0.0 };
                let yaw_in = (yaw_err / 24.0).clamp(-1.0, 1.0);
                let h = sbw_aircraft::step_heli(
                    prev,
                    HeliInput {
                        collective: if seat == 0 { collective } else { 0.0 },
                        pitch: throttle,
                        roll: steering,
                        yaw: yaw_in,
                        engine_on: seat == 0 && has_fuel(game, car),
                        on_ground,
                    },
                    params,
                );
                let mut h = h;
                if hover_locked(car.id) {
                    // Askı kilidi: konum sabit; rotor döner, gövde düzleşir.
                    h.vx = 0.0;
                    h.vz = 0.0;
                    h.vy = 0.0;
                    h.pitch_deg *= 0.85;
                    h.roll_deg *= 0.85;
                }
                HELI_DYN.lock().unwrap().get_or_insert_with(HashMap::new).insert(car.id, h);
                boat_dy = Some(h.vy);
                boat_roll = h.roll_deg;
                boat_pitch = h.pitch_deg;
                heli_main_rotor = h.main_rotor_deg;
                heli_tail_rotor = h.tail_rotor_deg;
                if is_drone {
                    // G7: FPV / kamera dronunun 4 pervanesi (`AirProp`) `view.prop_deg` ile döner.
                    boat_prop = h.main_rotor_deg;
                }
                is_airborne_heli = true;
                let spd = (h.vx * h.vx + h.vz * h.vz).sqrt();
                (
                    CarStep { steer_angle: steering, yaw_deg: h.yaw_deg, speed: spd, vx: h.vx, vz: h.vz },
                    [0.0; 2],
                )
            }
            Motor::Plane(params) => {
                let on_ground = !can_drive_to(
                    game, def, car, car.position.add_vector(Vec3::new(0.0, -0.05, 0.0)), car.yaw,
                );
                let mut prev = PLANE_DYN
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|m| m.get(&car.id).copied())
                    .unwrap_or_else(|| PlaneState { yaw_deg: car.yaw, ..Default::default() });
                prev.yaw_deg = car.yaw;
                let key_pitch = i32::from(keys.jump) as f32 - i32::from(keys.sprint) as f32;
                let pitch_in = if key_pitch.abs() > 0.05 {
                    key_pitch
                } else if !on_ground && seat == 0 {
                    // Yumuşak fare burun takibi: Space/Shift basılı değilken fare eğimini nazikçe izler.
                    ((-game.pitch - prev.pitch_deg) / 32.0).clamp(-0.65, 0.65)
                } else {
                    0.0
                };
                let yaw_err = if seat == 0 { wrap_deg(game.yaw - car.yaw) } else { 0.0 };
                let yaw_in = (yaw_err / 28.0).clamp(-1.0, 1.0);
                let pl = sbw_aircraft::step_plane(
                    prev,
                    PlaneInput {
                        throttle_delta: if seat == 0 && has_fuel(game, car) { throttle } else { -1.0 },
                        pitch: if seat == 0 { pitch_in } else { 0.0 },
                        roll: steering,
                        yaw: yaw_in,
                        on_ground,
                    },
                    params,
                );
                PLANE_DYN.lock().unwrap().get_or_insert_with(HashMap::new).insert(car.id, pl);
                // Pervane / turbofan dönüşü: rölantide yavaş, gazla hızlanır (motor açıkken).
                if seat == 0 && has_fuel(game, car) {
                    boat_prop = (sbw_world::server_view(car.id).prop_deg + 22.0 + pl.throttle.clamp(0.0, 1.0) * 58.0) % 360.0;
                }
                boat_dy = Some(pl.vy);
                boat_roll = pl.roll_deg;
                boat_pitch = pl.pitch_deg;
                is_airborne_heli = true;
                (
                    CarStep { steer_angle: steering, yaw_deg: pl.yaw_deg, speed: pl.speed, vx: pl.vx, vz: pl.vz },
                    [0.0; 2],
                )
            }
            Motor::Airship(params) => {
                let mut prev = AIRSHIP_DYN
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|m| m.get(&car.id).copied())
                    .unwrap_or_else(|| AirshipState { yaw_deg: car.yaw, ..Default::default() });
                prev.yaw_deg = car.yaw;
                let vert = i32::from(keys.jump) as f32 - i32::from(keys.sprint) as f32;
                let powered = seat == 0 && has_fuel(game, car);
                let air = sbw_aircraft::step_airship(
                    prev,
                    AirshipInput {
                        forward: if powered { throttle } else { 0.0 },
                        yaw: if powered { -steering } else { 0.0 },
                        vertical: if powered { vert } else { 0.0 },
                    },
                    params,
                );
                AIRSHIP_DYN.lock().unwrap().get_or_insert_with(HashMap::new).insert(car.id, air);
                if powered {
                    let spd = (air.vx * air.vx + air.vz * air.vz).sqrt();
                    boat_prop = (sbw_world::server_view(car.id).prop_deg + 14.0 + spd * 40.0) % 360.0;
                }
                boat_dy = Some(air.vy);
                is_airborne_heli = true;
                let spd = (air.vx * air.vx + air.vz * air.vz).sqrt();
                (
                    CarStep { steer_angle: steering, yaw_deg: air.yaw_deg, speed: spd, vx: air.vx, vz: air.vz },
                    [0.0; 2],
                )
            }
            Motor::Static => (
                CarStep { steer_angle: 0.0, yaw_deg: car.yaw, speed: 0.0, vx: 0.0, vz: 0.0 },
                [0.0; 2],
            ),
        }
    };
    let (mut position, mut yaw) = (car.position, car.yaw);
    let yaw_delta = (movement.yaw_deg - car.yaw + 180.0).rem_euclid(360.0) - 180.0;
    let mut next_speed = movement.speed;
    // Paletli araç, suda tekne ve hava araçları hız sıfırken de döner: en az bir adım.
    let in_place_turn = (matches!(def.motor, Motor::Track(_) | Motor::Heli(_) | Motor::Plane(_) | Motor::Airship(_)) || boat_in_water) && yaw_delta.abs() > 1e-4;
    let subdivisions = ((f64::from(movement.speed.abs()) / PROBE).ceil() as u32).max(u32::from(in_place_turn));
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

    let (position, on_ground) = if let Some(dy) = boat_dy && (boat_in_water || is_airborne_heli) {
        let next_pos = position.add_vector(Vec3::new(0.0, f64::from(dy), 0.0));
        if can_drive_to(game, def, car, next_pos, yaw) {
            (next_pos, false)
        } else {
            (position, dy <= 0.0)
        }
    } else {
        settle_ground(game, def, car, position, yaw)
    };
    let car = &mut game.mobs[index];
    car.extra.scratch[SPEED_SLOT] = next_speed.to_bits() as i32;
    // Tekerlek dönüş açısı (derece, yarıçap 0.5 blok), render için (sbw_car_render.rs).
    let wheel = (f32::from_bits(car.extra.scratch[1] as u32) + next_speed / 0.5 * 57.29578) % 360.0;
    car.extra.scratch[1] = wheel.to_bits() as i32;
    // Palet makaraları: yarıçap 0.5 blok; çarpışmada durduysa hareket etmez.
    let blocked = if movement.speed.abs() > 1e-6 { next_speed / movement.speed } else { 1.0 };
    let before = sbw_world::server_view(car.id).tracks;
    let tracks = [0, 1].map(|i| (before[i] + tracks[i] * blocked / 0.5 * 57.29578) % 360.0);
    sbw_world::set_server_view(car.id, VehicleView {
        turrets: turret_angles(car),
        wheel,
        steer: movement.steer_angle,
        speed: next_speed,
        tracks,
        roll_deg: boat_roll,
        pitch_deg: boat_pitch,
        prop_deg: boat_prop,
        main_rotor_deg: heli_main_rotor,
        tail_rotor_deg: heli_tail_rotor,
    });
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
    update_turret(game, index, def, seat, uuid);
    ControlFlow::Break(true)
}

// Taretler, kontrolcü koltuktaki oyuncunun bakışını (hız sınırlı) izler; sbw_world besleme durumunu yazar.
fn update_turret(game: &mut Game<'_>, index: usize, def: &VehicleDef, seat: usize, uuid: u128) {
    let broken = sbw_world::is_broken(game.mobs[index].id);
    let mut angles = turret_angles(&game.mobs[index]);
    let hull_yaw = game.mobs[index].yaw;
    if !broken {
        for (i, t) in def.turrets.iter().enumerate().take(MAX_TURRETS).filter(|(_, t)| t.controller == seat) {
            let pitch_up = (-game.pitch).clamp(t.pitch_min, t.pitch_max);
            game.pitch = -pitch_up;
            // İç içe taret (komutan kupolası): hedef yaw ebeveynin toplam yaw'ına göre.
            let parent_yaw = t.parent.map_or(0.0, |p| turret_frame(def, &angles, p).1);
            let want_yaw = wrap_deg(game.yaw - hull_yaw - parent_yaw);
            let [turret_yaw, turret_pitch] = angles[i];
            let yaw = wrap_deg(turret_yaw + wrap_deg(want_yaw - turret_yaw).clamp(-t.yaw_speed, t.yaw_speed));
            let pitch = turret_pitch + (pitch_up - turret_pitch).clamp(-t.pitch_speed, t.pitch_speed);
            angles[i] = [yaw, pitch];
        }
        set_turret_angles(&mut game.mobs[index], &angles);
    }
    let car = &game.mobs[index];
    // Koltuğun seçili silahı ve onu taşıyan taret (namlu ucu ve yön).
    let weapons = def.seats.get(seat).map_or(&[][..], |s| s.weapons);
    let input = sbw_world::input(uuid);
    let camera = is_camera_drone(game.mobs[index].id);
    let selected = selected_weapon(def, seat, &input).filter(|_| !camera);
    let weapon_idx = selected.map_or(0, |(i, _)| i);
    let ammo_idx = selected.map_or(0, |(i, w)| input.ammo_for(i).min(w.ammo.len().saturating_sub(1)));
    let turret = seat_turret(def, seat).filter(|&i| i < MAX_TURRETS);
    let (mut muzzle, mut dir) = ([0.0; 3], look_vector(car.yaw, 0.0));
    if let Some(i) = turret {
        let t = &def.turrets[i];
        let (pivot, turret_yaw) = turret_frame(def, &angles, i);
        let world_yaw = car.yaw + turret_yaw;
        dir = look_vector(world_yaw, -angles[i][1]);
        let base = car.position.add_vector(pivot.rotate_y(-car.yaw.to_radians()))
            .add_vector(t.barrel.rotate_y(-world_yaw.to_radians()));
        muzzle = [base.x + dir[0] * t.muzzle_len, base.y + dir[1] * t.muzzle_len, base.z + dir[2] * t.muzzle_len];
    } else if selected.is_some() {
        // Sabit silahlı araç (uçak, helikopter, AC-130H, havan): mermi tam oyuncunun baktığı göz çizgisinden çıkar.
        dir = look_vector(game.yaw, game.pitch);
        if let Some(p) = game.player.as_ref() {
            let eye_y = p.position.y + 1.62;
            muzzle = [
                p.position.x + dir[0] * 1.8,
                eye_y + dir[1] * 1.8,
                p.position.z + dir[2] * 1.8,
            ];
        } else {
            let fwd = Vec3::new(0.0, 1.2, 2.2).rotate_y(-car.yaw.to_radians());
            let base = car.position.add_vector(fwd);
            muzzle = [base.x, base.y, base.z];
        }
    }
    let smoke = if let Some(p) = def.smoke {
        let at = car.position.add_vector(p.rotate_y(-car.yaw.to_radians()));
        [at.x, at.y, at.z]
    } else if def.has_flare() {
        [car.position.x, car.position.y + 0.5, car.position.z]
    } else {
        [0.0; 3]
    };
    let vehicle = car.id;
    let Some(feet) = game.player.as_ref().map(|p| p.position) else { return };
    let armed_mask = def.seats.iter().enumerate().fold(0u16, |m, (i, s)| m | (u16::from(!s.weapons.is_empty()) << i));
    let ammo_item = selected.map_or("", |(_, w)| {
        if matches!(w.kind, horizon_client::mobs::sbw_vehicle_weapon::WeaponKind::Gun) {
            "sbw:heavy_ammo"
        } else if matches!(w.kind, horizon_client::mobs::sbw_vehicle_weapon::WeaponKind::WireMissile) {
            "sbw:javelin_missile"
        } else {
            w.ammo.get(ammo_idx).map_or("", |a| a.item)
        }
    });
    let vehicle_creative_box = super::sbw_car_inventory::has_creative_box(game, vehicle);
    let vehicle_ammo_count = super::sbw_car_inventory::count_item(game, vehicle, ammo_item);
    let feed = VehicleFeed {
        stamp_ms: 0,
        uuid,
        vehicle,
        weapon: selected.map_or(0, |(_, w)| w.id),
        weapon_idx: weapon_idx as u8,
        weapon_count: weapons.len() as u8,
        ammo_idx: ammo_idx as u8,
        turret_idx: turret.unwrap_or(0) as u8,
        smoke_origin: smoke,
        hull_yaw: car.yaw,
        armed_seat: selected.is_some(),
        seat: seat as u8,
        seat_count: def.seats.len() as u8,
        armed_mask,
        muzzle,
        dir,
        eye: [feet.x, feet.y + 1.62, feet.z],
        look: look_vector(game.yaw, game.pitch),
        health: car.health,
        max_health: car.attrs.max_health,
        broken,
        vehicle_pos: [car.position.x, car.position.y, car.position.z],
        is_aircraft: def.is_air(),
        altitude: car.position.y as f32,
        fuel_ratio: fuel_ratio(game, vehicle),
        is_drone: def.id == "sbw:drone",
        hover_locked: hover_locked(vehicle),
        camera_drone: camera,
        vehicle_creative_box,
        vehicle_ammo_count,
        no_avionics: !def.has_avionics(),
    };
    sbw_world::set_feed(feed);
}

pub(super) fn position_rider(game: &mut Game<'_>) -> ControlFlow<()> {
    let Some(index) = game.mount_index() else {
        return ControlFlow::Continue(());
    };
    let car = &game.mobs[index];
    let Some(def) = vehicle(&car.kind.id) else {
        return ControlFlow::Continue(());
    };
    let first = game.posed_rider != game.riding;
    // Sunucu: oyuncunun girdisindeki koltuk. İstemci (remote_ride): kendi koltuğu; Alt+sayı hotbar'ını geri al.
    let seat = if game.remote.is_some() {
        if first {
            sbw_world::reset_client_selection();
            if let Some(s) = sbw_world::restore_client_seat(car.id) {
                sbw_world::with_client_input(|i| i.seat = s);
            }
        } else if !def.id.ends_with(":drone") {
            sbw_world::remember_client_seat(car.id, local_seat() as u8);
        }
        if let Some(name) = game.options.player_name.as_deref() {
            sbw_world::set_player_name(name);
        }
        if let slot @ 0..=8 = RESTORE_HOTBAR.swap(NO_SLOT, Ordering::Relaxed) {
            game.selected = slot;
        }
        if first { usize::from(sbw_world::client_input().seat) } else { local_seat() }
    } else {
        server_seat(acting_uuid(game), def)
    };
    let at = seat_position(def, car.position, car.yaw, seat, &turret_angles(car));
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
