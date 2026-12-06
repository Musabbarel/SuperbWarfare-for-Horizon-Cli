use horizon_core::geometry::{Aabb, Vec3};

use crate::mobs::sbw_car_drive_engine::{DriveParams, SteerParams};

/// Bir kara aracının tüm sayıları ve varlık yolları. Yeni araç = tabloya bir satır.
pub struct VehicleDef {
    /// Hem mob türü hem eşya kimliği.
    pub id: &'static str,
    pub half_width: f64,
    pub half_length: f64,
    pub center_z: f64,
    pub height: f64,
    /// Koltuklar (0 = sürücü). Araç yerel ofseti; `turret` koltukları taret uzayındadır.
    pub seats: &'static [Seat],
    /// Silahlı alt modellerde taret.
    pub turret: Option<TurretDef>,
    /// Çizimde `native_draw_item` ile çizilen eşya (3B model oradan gelir).
    pub model: &'static str,
    /// Eşya modelinin doku kimliği (bilgi amaçlı; model json'u kendisi başvurur).
    pub texture: &'static str,
    pub engine_sound: &'static str,
    /// Çizimde dünya ölçeği.
    pub world_scale: f32,
    pub step_height: f64,
    pub steer: SteerParams,
    pub drive: DriveParams,
}

/// Orijinal SBW `Seats` girdisi (Transform: Vehicle | Turret).
pub struct Seat {
    pub pos: Vec3,
    /// true: `pos` taret ekseninde (taret yaw'ıyla döner); taret ofseti araç ofsetine eklenir.
    pub turret: bool,
}

/// Silah kodları (`sbw_world::VehicleFeed::weapon`).
pub const WEAPON_HMG: u8 = 1;
pub const WEAPON_TOW: u8 = 2;
pub const WEAPON_ROCKET: u8 = 3;

/// Orijinal SBW `TurretPos`, `BarrelPos`, `TurretTurnSpeed`, `TurretPitchRange`, `TurretControllerIndex`.
#[derive(Clone, Copy)]
pub struct TurretDef {
    pub pos: Vec3,
    pub barrel: Vec3,
    /// Tick başına en çok dönüş (derece).
    pub yaw_speed: f32,
    pub pitch_speed: f32,
    /// Yukarı pozitif (derece).
    pub pitch_min: f32,
    pub pitch_max: f32,
    /// Taretin yönünü ve ateşini kullanan koltuk.
    pub controller: usize,
    pub weapon: u8,
}

const fn seat(x: f64, y: f64, z: f64) -> Seat {
    Seat { pos: Vec3::new(x, y, z), turret: false }
}

// Orijinal sodayo_pick_up.json (8 koltuk) ve silahlı alt modellerin Seats listeleri.
static BASE_SEATS: [Seat; 8] = [
    seat(0.61, 0.11, 0.81), seat(-0.61, 0.11, 0.81), seat(1.05, 0.75, -0.7), seat(-1.05, 0.75, -0.7),
    seat(0.42, 0.125, -2.18), seat(-0.42, 0.125, -2.18), seat(0.0, 1.2, 0.0), seat(0.0, 0.75, -2.75),
];
static ROCKET_SEATS: [Seat; 2] = [seat(0.61, 0.11, 0.81), seat(-0.61, 0.11, 0.81)];
static HMG_SEATS: [Seat; 3] = [
    seat(0.61, 0.11, 0.81), seat(-0.61, 0.11, 0.81),
    Seat { pos: Vec3::new(0.0, -1.4, -1.0), turret: true },
];
static TOW_SEATS: [Seat; 3] = [
    seat(0.61, 0.11, 0.81), seat(-0.61, 0.11, 0.81),
    Seat { pos: Vec3::new(0.3, -1.3689, -0.6), turret: true },
];
const HMG_TURRET: TurretDef = TurretDef {
    pos: Vec3::new(0.0, 2.4257, -1.198), barrel: Vec3::new(0.0, 0.2, 0.0),
    yaw_speed: 12.0, pitch_speed: 12.0, pitch_min: -45.0, pitch_max: 85.0, controller: 2, weapon: WEAPON_HMG,
};
const TOW_TURRET: TurretDef = TurretDef {
    pos: Vec3::new(0.0, 1.766, -1.5), barrel: Vec3::new(0.0, 0.206, 0.0),
    yaw_speed: 10.0, pitch_speed: 10.0, pitch_min: -20.0, pitch_max: 40.0, controller: 2, weapon: WEAPON_TOW,
};
// Roketatarda nişancı koltuğu yok (controller 2 yok): ilk sürümde sürücü (0) kullanır.
const ROCKET_TURRET: TurretDef = TurretDef {
    pos: Vec3::new(0.0, 1.85, -1.288), barrel: Vec3::new(0.0, 0.65, -0.203),
    yaw_speed: 4.0, pitch_speed: 4.0, pitch_min: -10.0, pitch_max: 60.0, controller: 0, weapon: WEAPON_ROCKET,
};

static VEHICLES: [VehicleDef; 4] = [VehicleDef {
    id: "sbw:sodayo_pick_up",
    half_width: 1.25,
    half_length: 3.375,
    center_z: 0.563,
    height: 2.25,
    seats: &BASE_SEATS,
    turret: None,
    model: "sbw:sodayo_pick_up",
    texture: "sbw:item/sodayo_pick_up_model",
    engine_sound: "sbw:sodayo_pick_up_engine",
    world_scale: 2.74379,
    step_height: SODAYO_STEP,
    // Orijinal SBW: SteeringSpeed 0.075, InertiaRotateRate 0.6 (burada yumuşatılmış).
    steer: SODAYO_STEER,
    drive: SODAYO_DRIVE,
},
    sodayo_variant("sbw:sodayo_pick_up_hmg", "sbw:item/sodayo_pick_up_hmg_model", &HMG_SEATS, Some(HMG_TURRET)),
    sodayo_variant("sbw:sodayo_pick_up_rocket", "sbw:item/sodayo_pick_up_rocket_model", &ROCKET_SEATS, Some(ROCKET_TURRET)),
    sodayo_variant("sbw:sodayo_pick_up_tow", "sbw:item/sodayo_pick_up_tow_model", &TOW_SEATS, Some(TOW_TURRET)),
];

/// Silahlı Sodayo alt modelleri: gövde, koltuk, ses ve sürüş Sodayo (VEHICLES[0]) ile aynı.
const SODAYO_STEP: f64 = 1.5;
const SODAYO_STEER: SteerParams = SteerParams { steer_rate: 0.15, full_steering_speed: 0.20, max_turn_degrees: 3.0, high_speed_loss: 0.5 };
const SODAYO_DRIVE: DriveParams = DriveParams {
    max_forward_speed: 0.44,
    max_reverse_speed: 0.17,
    forward_acceleration: 0.028,
    reverse_acceleration: 0.020,
    brake_deceleration: 0.065,
    coast_deceleration: 0.014,
};

// Model ve eşya kimliği araç kimliğiyle aynı.
const fn sodayo_variant(
    id: &'static str,
    texture: &'static str,
    seats: &'static [Seat],
    turret: Option<TurretDef>,
) -> VehicleDef {
    VehicleDef {
        id,
        half_width: 1.25,
        half_length: 3.375,
        center_z: 0.563,
        height: 2.25,
        seats,
        turret,
        model: id,
        texture,
        engine_sound: "sbw:sodayo_pick_up_engine",
        world_scale: 2.74379,
        step_height: SODAYO_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    }
}

pub fn vehicle(id: &str) -> Option<&'static VehicleDef> {
    VEHICLES.iter().find(|def| def.id == id)
}

/// (genişlik, yükseklik, göz/ek ölçü) — `Mob::dims` için.
pub fn car_dimensions(def: &VehicleDef) -> (f64, f64, f64) {
    (2.0 * def.half_width, def.height, 1.6)
}

// The original collision box, enveloped by an AABB at the current yaw.
// The vertical bounds run from the tires to the top of the cab.
pub fn car_bounds(def: &VehicleDef, position: Vec3, yaw: f32) -> Aabb {
    let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
    let center_x = position.x - sin * def.center_z;
    let center_z = position.z + cos * def.center_z;
    let extent_x = cos.abs() * def.half_width + sin.abs() * def.half_length;
    let extent_z = sin.abs() * def.half_width + cos.abs() * def.half_length;
    Aabb::new(
        Vec3::new(center_x - extent_x, position.y, center_z - extent_z),
        Vec3::new(center_x + extent_x, position.y + def.height, center_z + extent_z),
    )
}
