use horizon_core::geometry::{Aabb, Vec3};

use crate::mobs::sbw_aircraft::{AirshipParams, HeliParams, PlaneParams};
use crate::mobs::sbw_boat::BoatParams;
use crate::mobs::sbw_car_drive_engine::{DriveParams, SteerParams};
use crate::mobs::sbw_track::TrackParams;
use crate::mobs::sbw_vehicle_weapon::{
    ArmorTier, W_AH6_MINIGUN, W_ANNIHILATOR_CANNON, W_AUTOCANNON_20MM, W_AUTOCANNON_25MM,
    W_AUTOCANNON_25MM_AA, W_AUTOCANNON_30MM, W_BOFORS_40MM, W_BOMB_MK82, W_BOMB_MK84,
    W_CANNON_M1A2, W_CANNON_T90, W_CANNON_YX100, W_CANNON_ZTZ99A, W_COAX_MG, W_COMMANDER_MG,
    W_GAU8_30MM, W_HMG, W_HOWITZER_155MM, W_LOCK_AGM65, W_LOCK_FIM92, W_M102_105MM, W_MORTAR_SHELL,
    W_MLRS, W_PORT_MG, W_PRISM_LASER, W_ROCKET, W_SWARM_DRONE, W_TOW, W_WAVEFORCE_BEAM,
};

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
    /// Taretler (silahlı araçlar). `parent` ile iç içe (komutan kupolası ana taretin çocuğu).
    pub turrets: &'static [TurretDef],
    /// Hareketli görsel parçalar (tekerlek, direksiyon, palet makarası); pivotlar model pikseli.
    pub parts: &'static [PartDef],
    pub motor: Motor,
    /// V tuşu duman yelpazesinin gövde uzayındaki çıkış noktası; None = duman yok.
    pub smoke: Option<Vec3>,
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

/// Sürüş motoru: tekerlekli, paletli, su aracı, helikopter, uçak, zeplin ya da sabit kule/topçu.
pub enum Motor {
    Wheel,
    Track(TrackParams),
    Boat(BoatParams),
    Heli(HeliParams),
    Plane(PlaneParams),
    Airship(AirshipParams),
    Static,
}

impl VehicleDef {
    /// Amfibi kara araçları suda yüzebilir (BMP-2, Bradley, LAV-25, LAV-150, LAV-AD).
    pub fn is_amphibious(&self) -> bool {
        matches!(self.id, "sbw:bmp_2" | "sbw:bradley" | "sbw:lav_25" | "sbw:lav_150" | "sbw:lav_ad")
    }

    /// Hava aracı mı (helikopter, uçak, zeplin).
    pub fn is_air(&self) -> bool {
        matches!(self.motor, Motor::Heli(_) | Motor::Plane(_) | Motor::Airship(_))
    }

    /// Hava aracı karşı tedbiri (Flare/Chaff, [V] tuşu) var mı.
    pub fn has_flare(&self) -> bool {
        matches!(self.motor, Motor::Heli(_) | Motor::Plane(_))
            && !matches!(self.id, "sbw:drone" | "sbw:tom_6")
    }

    /// Gece görüşü / termal ve radar aviyonikleri var mı (JU-87 Stuka hariç).
    pub fn has_avionics(&self) -> bool {
        self.id != "sbw:ju_87"
    }
}

/// Orijinal SBW `Seats` girdisi (Transform: Vehicle | Turret).
pub struct Seat {
    pub pos: Vec3,
    /// Some(i): `pos` i. taret ekseninde (taret yaw'ıyla döner); taret ofseti araç ofsetine eklenir.
    pub turret: Option<u8>,
    /// Bu koltuğun silahları (`sbw_vehicle_weapon` kimlikleri; fare tekerleği ile geçiş). Boş = silahsız.
    pub weapons: &'static [u8],
    /// Kapalı kabin / zırhlı iç koltuk: 3. şahıs oyuncu modeli araçtan dışarı taşmasın diye gizlenir.
    pub hide_rider: bool,
}

pub enum PartKind {
    /// Tekerlek; `front` ise direksiyonla da döner.
    Wheel { front: bool },
    /// Direksiyon simidi.
    Steer,
    /// Palet makarası (sol/sağ palet hızıyla döner).
    Track { left: bool },
    /// Tekne dümeni (Y ekseni dönüş).
    Rudder,
    /// Tekne pervanesi (Z ekseni dönüş).
    Propeller { invert: bool },
    /// Helikopter ana rotoru (Y ekseni dönüş).
    MainRotor,
    /// Helikopter kuyruk rotoru (X ekseni dönüş).
    TailRotor,
    /// Uçak/zeplin pervanesi ya da turbofan fanı (`axis_y`: Y, yoksa Z ekseni).
    AirProp { axis_y: bool },
}

/// Gövde modelinden ayrılmış hareketli parça: eşya `{model}_{name}`.
pub struct PartDef {
    pub name: &'static str,
    /// Model pikseli (tools/build_vehicle_content.py çıktısı).
    pub pivot_px: [f32; 3],
    pub kind: PartKind,
}

/// Orijinal SBW `TurretPos`, `BarrelPos`, `TurretTurnSpeed`, `TurretPitchRange`, `TurretControllerIndex`.
pub struct TurretDef {
    /// Yaw kemiğinin parça adı (kendi modeli yoksa None; HMG'de taretin dışında küp yok).
    pub yaw_part: Option<&'static str>,
    /// Pitch (namlu) kemiği parça adı.
    pub pitch_part: Option<&'static str>,
    /// Yaw / pitch pivotları (model pikseli).
    pub yaw_px: [f32; 3],
    pub pitch_px: [f32; 3],
    /// Üst taret (yaw'ını miras alır); None = gövde.
    pub parent: Option<usize>,
    /// Namlu ucu, namlu eksenine uzaklık (blok); varsayılan 1 (T-90A topu `ShootPos` 7.15).
    pub muzzle_len: f64,
    /// Taret ekseni, gövde uzayında (taret yaw 0 iken).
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
}

const fn seat(x: f64, y: f64, z: f64) -> Seat {
    Seat { pos: Vec3::new(x, y, z), turret: None, weapons: &[], hide_rider: false }
}

const fn cabin_seat(x: f64, y: f64, z: f64) -> Seat {
    Seat { pos: Vec3::new(x, y, z), turret: None, weapons: &[], hide_rider: true }
}

// Orijinal sodayo_pick_up.json (8 koltuk) ve silahlı alt modellerin Seats listeleri.
static BASE_SEATS: [Seat; 8] = [
    cabin_seat(0.61, 0.11, 0.81), cabin_seat(-0.61, 0.11, 0.81), seat(1.05, 0.75, -0.7), seat(-1.05, 0.75, -0.7),
    seat(0.42, 0.125, -2.18), seat(-0.42, 0.125, -2.18), seat(0.0, 1.2, 0.0), seat(0.0, 0.75, -2.75),
];
// Roketatarda nişancı koltuğu yok: ilk sürümde sürücü (0) kullanır.
static ROCKET_SEATS: [Seat; 2] = [
    Seat { pos: Vec3::new(0.61, 0.11, 0.81), turret: None, weapons: &[W_ROCKET], hide_rider: true },
    Seat { pos: Vec3::new(-0.61, 0.11, 0.81), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
];
static HMG_SEATS: [Seat; 3] = [
    cabin_seat(0.61, 0.11, 0.81), cabin_seat(-0.61, 0.11, 0.81),
    Seat { pos: Vec3::new(0.0, -1.4, -1.0), turret: Some(0), weapons: &[W_HMG, W_SWARM_DRONE], hide_rider: false },
];
static TOW_SEATS: [Seat; 3] = [
    cabin_seat(0.61, 0.11, 0.81), cabin_seat(-0.61, 0.11, 0.81),
    Seat { pos: Vec3::new(0.3, -1.3689, -0.6), turret: Some(0), weapons: &[W_TOW, W_SWARM_DRONE], hide_rider: false },
];
// Taret/namlu pivotları model pikseli (tools/build_vehicle_content.py çıktısı).
static HMG_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: None, pitch_part: Some("barrel"), yaw_px: [8.0, 22.20328, 14.98578], pitch_px: [8.0, 22.20327, 14.98577],
    parent: None, muzzle_len: 1.0,
    pos: Vec3::new(0.0, 2.4257, -1.198), barrel: Vec3::new(0.0, 0.2, 0.0),
    yaw_speed: 12.0, pitch_speed: 12.0, pitch_min: -45.0, pitch_max: 85.0, controller: 2,
}];
static TOW_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"), yaw_px: [8.0, 18.3551, 16.74694], pitch_px: [8.0, 19.55557, 16.74694],
    parent: None, muzzle_len: 1.0,
    pos: Vec3::new(0.0, 1.766, -1.5), barrel: Vec3::new(0.0, 0.206, 0.0),
    yaw_speed: 10.0, pitch_speed: 10.0, pitch_min: -20.0, pitch_max: 40.0, controller: 2,
}];
static ROCKET_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"), yaw_px: [8.0, 18.83254, 15.50779], pitch_px: [8.0, 22.62288, 16.69227],
    parent: None, muzzle_len: 1.0,
    pos: Vec3::new(0.0, 1.85, -1.288), barrel: Vec3::new(0.0, 0.65, -0.203),
    yaw_speed: 4.0, pitch_speed: 4.0, pitch_min: -10.0, pitch_max: 60.0, controller: 0,
}];
// Sodayo ailesinin parça pivotları (model pikseli).
static SODAYO_PARTS: [PartDef; 5] = [
    PartDef { name: "wheel_fl", pivot_px: [2.91229, 10.98149, -8.59971], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_fr", pivot_px: [13.08771, 10.98149, -8.59971], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_rl", pivot_px: [2.18337, 10.98149, 15.38849], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_rr", pivot_px: [13.81663, 10.98149, 15.38849], kind: PartKind::Wheel { front: false } },
    PartDef { name: "steer", pivot_px: [4.57026, 15.56711, -0.51538], kind: PartKind::Steer },
];

// --- Tanklar (T-90A, M1A2, ZTZ-99A) ---

const TANK_STEP: f64 = 2.25;
const TANK_TRACK_STD: TrackParams = TrackParams {
    max_forward_speed: 0.232,
    max_reverse_speed: 0.149,
    forward_acceleration: 0.015,
    reverse_acceleration: 0.012,
    brake_deceleration: 0.045,
    coast_deceleration: 0.012,
    steer_rate: 0.16,
    turn_degrees: 2.2,
    high_speed_loss: 0.35,
    differential: 0.6,
};
const TANK_TRACK_ZTZ: TrackParams = TrackParams { differential: 1.7, ..TANK_TRACK_STD };

static T90_SEATS: [Seat; 3] = [
    Seat { pos: Vec3::new(0.653125, -0.5451, 1.16875), turret: Some(0), weapons: &[W_CANNON_T90, W_COAX_MG], hide_rider: true },
    Seat { pos: Vec3::new(-0.7788, 0.15, -0.3157), turret: Some(0), weapons: &[W_COMMANDER_MG, W_SWARM_DRONE], hide_rider: true },
    Seat { pos: Vec3::new(0.5863, -0.1, -0.426), turret: Some(0), weapons: &[W_SWARM_DRONE], hide_rider: true },
];
static T90_TURRETS: [TurretDef; 2] = [
    TurretDef {
        yaw_part: Some("turret"), pitch_part: Some("barrel"),
        yaw_px: [8.0, 13.08842, 8.0], pitch_px: [8.0, 14.24445, 4.7246],
        parent: None, muzzle_len: 7.15,
        pos: Vec3::new(0.0, 1.8051, 0.0), barrel: Vec3::new(0.0, 0.4125, 1.16875),
        yaw_speed: 3.3, pitch_speed: 3.3, pitch_min: -5.0, pitch_max: 20.0, controller: 0,
    },
    TurretDef {
        yaw_part: Some("cmd_yaw"), pitch_part: Some("cmd_pitch"),
        yaw_px: [10.18103, 16.02711, 8.88436], pitch_px: [10.22836, 16.97073, 8.0377],
        parent: Some(0), muzzle_len: 2.2473,
        pos: Vec3::new(-0.7788, 2.8534, -0.3157), barrel: Vec3::new(-0.01683, 0.3366, 0.3025),
        yaw_speed: 15.0, pitch_speed: 15.0, pitch_min: -10.0, pitch_max: 66.0, controller: 1,
    },
];
static T90_PARTS: [PartDef; 16] = [
    PartDef { name: "wheel_l0", pivot_px: [2.73239, 11.0685, -3.5267], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [13.26761, 11.0685, -3.5267], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [2.73702, 9.73403, -1.08055], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [13.26298, 9.73403, -1.08055], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [2.73702, 9.73403, 2.18714], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [13.26298, 9.73403, 2.18714], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [2.73702, 9.73403, 5.30069], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [13.26298, 9.73403, 5.30069], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [2.73702, 9.73403, 8.42195], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [13.26298, 9.73403, 8.42195], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [2.73702, 9.73403, 11.6511], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [13.26298, 9.73403, 11.6511], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l6", pivot_px: [2.73702, 9.73403, 14.8109], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r6", pivot_px: [13.26298, 9.73403, 14.8109], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l7", pivot_px: [3.27488, 10.64652, 17.87127], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r7", pivot_px: [12.72512, 10.64652, 17.87127], kind: PartKind::Track { left: false } },
];

static M1A2_SEATS: [Seat; 5] = [
    Seat { pos: Vec3::new(0.858, -0.5, 0.28), turret: Some(0), weapons: &[W_CANNON_M1A2, W_COAX_MG], hide_rider: true },
    Seat { pos: Vec3::new(-0.881, 0.30, 0.43), turret: Some(0), weapons: &[W_COMMANDER_MG, W_SWARM_DRONE], hide_rider: true },
    Seat { pos: Vec3::new(0.61, -0.2, -0.783), turret: Some(0), weapons: &[W_SWARM_DRONE], hide_rider: true },
    seat(1.75, 0.587, -5.625),
    seat(-1.75, 0.587, -5.625),
];
static M1A2_TURRETS: [TurretDef; 2] = [
    TurretDef {
        yaw_part: Some("turret"), pitch_part: Some("barrel"),
        yaw_px: [8.0, 14.59743, 8.0], pitch_px: [8.0, 15.66842, 1.61959],
        parent: None, muzzle_len: 4.7,
        pos: Vec3::new(0.0, 1.89, 0.0), barrel: Vec3::new(0.0, 0.308, 1.838),
        yaw_speed: 3.3, pitch_speed: 3.3, pitch_min: -9.0, pitch_max: 20.0, controller: 0,
    },
    TurretDef {
        yaw_part: Some("cmd_yaw"), pitch_part: Some("cmd_pitch"),
        yaw_px: [11.06172, 19.56469, 6.50562], pitch_px: [11.71895, 21.27449, 6.44076],
        parent: Some(0), muzzle_len: 2.675,
        pos: Vec3::new(-0.881, 3.32, 0.43), barrel: Vec3::new(0.0, 0.492, 0.018),
        yaw_speed: 15.0, pitch_speed: 15.0, pitch_min: -10.0, pitch_max: 66.0, controller: 1,
    },
];
static M1A2_PARTS: [PartDef; 18] = [
    PartDef { name: "wheel_l0", pivot_px: [1.48406, 11.65207, -4.33515], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [14.51594, 11.65207, -4.33515], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [1.48332, 9.68286, 0.19968], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [14.51668, 9.68286, 0.19968], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [1.48332, 9.68286, 4.14277], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [14.51668, 9.68286, 4.14277], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [1.48332, 9.68286, 7.35098], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [14.51668, 9.68286, 7.35098], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [1.48332, 9.68286, 10.55952], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [14.51668, 9.68286, 10.55952], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [1.48406, 9.68326, 13.73621], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [14.51594, 9.68326, 13.73621], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l6", pivot_px: [1.48332, 9.68286, 16.97593], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r6", pivot_px: [14.51668, 9.68286, 16.97593], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l7", pivot_px: [1.48332, 9.68286, 20.18448], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r7", pivot_px: [14.51668, 9.68286, 20.18448], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l8", pivot_px: [1.84544, 11.78613, 23.62429], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r8", pivot_px: [14.15456, 11.78613, 23.62429], kind: PartKind::Track { left: false } },
];

static ZTZ99A_SEATS: [Seat; 5] = [
    Seat { pos: Vec3::new(0.625, -0.413, 1.063), turret: Some(0), weapons: &[W_CANNON_ZTZ99A, W_COAX_MG], hide_rider: true },
    Seat { pos: Vec3::new(-0.918, 0.35, -0.9), turret: Some(0), weapons: &[W_COMMANDER_MG, W_SWARM_DRONE], hide_rider: true },
    Seat { pos: Vec3::new(0.75, 0.15, -0.5), turret: Some(0), weapons: &[W_SWARM_DRONE], hide_rider: true },
    seat(1.75, 0.6, -4.98),
    seat(-1.75, 0.6, -4.98),
];
static ZTZ99A_TURRETS: [TurretDef; 2] = [
    TurretDef {
        yaw_part: Some("turret"), pitch_part: Some("barrel"),
        yaw_px: [8.0, 13.22042, 7.30764], pitch_px: [8.0, 14.51862, 3.57234],
        parent: None, muzzle_len: 7.15,
        pos: Vec3::new(0.0, 1.875, 0.25), barrel: Vec3::new(0.0, 0.47, 1.35),
        yaw_speed: 3.3, pitch_speed: 3.3, pitch_min: -5.0, pitch_max: 20.0, controller: 0,
    },
    TurretDef {
        yaw_part: Some("cmd_yaw"), pitch_part: Some("cmd_pitch"),
        yaw_px: [10.54289, 18.24929, 11.00857], pitch_px: [10.52622, 18.23686, 11.15865],
        parent: Some(0), muzzle_len: 1.523,
        pos: Vec3::new(-0.918, 3.691, -1.086), barrel: Vec3::new(0.0, 0.0, 0.0),
        yaw_speed: 15.0, pitch_speed: 15.0, pitch_min: -10.0, pitch_max: 66.0, controller: 1,
    },
];
static ZTZ99A_PARTS: [PartDef; 16] = [
    PartDef { name: "wheel_l0", pivot_px: [2.90194, 11.11087, -2.64811], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [13.09806, 11.11087, -2.64811], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [2.30694, 9.65042, 0.08348], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [13.69306, 9.65042, 0.08348], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [2.30694, 9.65042, 3.22075], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [13.69306, 9.65042, 3.22075], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [2.30694, 9.65042, 6.35802], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [13.69306, 9.65042, 6.35802], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [2.30694, 9.65042, 9.4412], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [13.69306, 9.65042, 9.4412], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [2.30694, 9.65042, 12.57847], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [13.69306, 9.65042, 12.57847], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l6", pivot_px: [2.30694, 9.65042, 15.71574], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r6", pivot_px: [13.69306, 9.65042, 15.71574], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l7", pivot_px: [2.90194, 11.11087, 18.55551], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r7", pivot_px: [13.09806, 11.11087, 18.55551], kind: PartKind::Track { left: false } },
];

const SPEEDBOAT_PARAMS: BoatParams = BoatParams {
    max_forward_speed: 0.48,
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
    max_roll_degrees: 16.0,
    prop_spin_per_speed: 90.0,
};
const TINY_SPEEDBOAT_PARAMS: BoatParams = BoatParams {
    max_forward_speed: 0.44,
    max_reverse_speed: 0.18,
    forward_accel: 0.028,
    reverse_accel: 0.018,
    brake_decel: 0.035,
    water_drag: 0.009,
    land_drag: 0.08,
    land_thrust_scale: 0.08,
    steer_rate: 0.18,
    max_turn_degrees: 4.5,
    min_turn_factor: 0.35,
    high_speed_loss: 0.30,
    buoyancy: 0.18,
    gravity: 0.04,
    water_draft: 0.22,
    vertical_damping: 0.75,
    body_roll_rate: 1.3,
    max_roll_degrees: 18.0,
    prop_spin_per_speed: 110.0,
};

static SPEEDBOAT_SEATS: [Seat; 5] = [
    seat(0.0, 0.5875, 0.0),
    Seat { pos: Vec3::new(0.0, 0.5875, -0.842), turret: Some(0), weapons: &[W_HMG], hide_rider: false },
    seat(-0.875, 0.5625, -2.1875),
    seat(0.875, 0.5625, -2.1875),
    seat(0.0, 0.688, -3.188),
];
static SPEEDBOAT_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 20.25181, 9.43072], pitch_px: [8.0, 22.576, 9.35744],
    parent: None, muzzle_len: 1.0,
    pos: Vec3::new(0.0, 3.112, -0.365), barrel: Vec3::new(0.0, 0.592, 0.019),
    yaw_speed: 15.0, pitch_speed: 15.0, pitch_min: -20.0, pitch_max: 60.0, controller: 1,
}];
static SPEEDBOAT_PARTS: [PartDef; 4] = [
    PartDef { name: "steer", pivot_px: [8.00388, 14.07255, 4.24662], kind: PartKind::Steer },
    PartDef { name: "rudder", pivot_px: [8.0, 10.40997, 20.57376], kind: PartKind::Rudder },
    PartDef { name: "prop_l", pivot_px: [6.04303, 8.79407, 19.29454], kind: PartKind::Propeller { invert: false } },
    PartDef { name: "prop_r", pivot_px: [9.95697, 8.79407, 19.29454], kind: PartKind::Propeller { invert: true } },
];

static TINY_SPEEDBOAT_SEATS: [Seat; 1] = [seat(0.0, -0.3, -0.0625)];
static TINY_SPEEDBOAT_PARTS: [PartDef; 2] = [
    PartDef { name: "steer", pivot_px: [8.0, 15.24774, -2.67231], kind: PartKind::Steer },
    PartDef { name: "rudder", pivot_px: [8.0, 10.185, 23.2], kind: PartKind::Rudder },
];

static BMP2_SEATS: [Seat; 7] = [
    Seat { pos: Vec3::new(0.324, -0.385, 0.504), turret: Some(0), weapons: &[W_AUTOCANNON_30MM, W_COAX_MG, W_TOW], hide_rider: true },
    Seat { pos: Vec3::new(1.623, 0.45, -0.731), turret: None, weapons: &[W_PORT_MG], hide_rider: true },
    Seat { pos: Vec3::new(-1.623, 0.45, -0.731), turret: None, weapons: &[W_PORT_MG, W_SWARM_DRONE], hide_rider: true },
    Seat { pos: Vec3::new(1.634, 0.45, -1.969), turret: None, weapons: &[W_PORT_MG], hide_rider: true },
    Seat { pos: Vec3::new(-1.634, 0.45, -1.969), turret: None, weapons: &[W_PORT_MG], hide_rider: true },
    cabin_seat(0.619, 0.45, -3.69),
    cabin_seat(-1.356, 0.45, -2.756),
];
static BMP2_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 17.94337, 11.09355], pitch_px: [8.0, 19.28132, 7.51033],
    parent: None, muzzle_len: 3.2,
    pos: Vec3::new(0.0, 2.025, -0.633), barrel: Vec3::new(0.326, 0.264, 1.063),
    yaw_speed: 11.25, pitch_speed: 9.0, pitch_min: -6.75, pitch_max: 66.6, controller: 0,
}];
static BMP2_PARTS: [PartDef; 16] = [
    PartDef { name: "wheel_l0", pivot_px: [0.41048, 12.96618, -6.95905], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [15.58952, 12.96618, -6.95905], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [0.1905, 10.32635, -2.44933], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [15.8095, 10.32635, -2.44933], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [0.1905, 10.32635, 1.6754], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [15.8095, 10.32635, 1.6754], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [0.1905, 10.32635, 5.80014], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [15.8095, 10.32635, 5.80014], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [0.1905, 10.32635, 9.92488], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [15.8095, 10.32635, 9.92488], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [0.1905, 10.32635, 14.3246], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [15.8095, 10.32635, 14.3246], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l6", pivot_px: [0.1905, 10.32635, 18.72432], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r6", pivot_px: [15.8095, 10.32635, 18.72432], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l7", pivot_px: [0.1905, 12.7462, 22.95905], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r7", pivot_px: [15.8095, 12.7462, 22.95905], kind: PartKind::Track { left: false } },
];

static BRADLEY_SEATS: [Seat; 7] = [
    Seat { pos: Vec3::new(0.774, -0.43, 0.0), turret: Some(0), weapons: &[W_AUTOCANNON_25MM, W_COAX_MG, W_TOW], hide_rider: true },
    Seat { pos: Vec3::new(0.453, 0.157, -3.3), turret: None, weapons: &[W_PORT_MG], hide_rider: true },
    Seat { pos: Vec3::new(-0.453, 0.157, -3.3), turret: None, weapons: &[W_PORT_MG, W_SWARM_DRONE], hide_rider: true },
    Seat { pos: Vec3::new(0.9, 1.0, -1.2), turret: None, weapons: &[W_PORT_MG], hide_rider: true },
    Seat { pos: Vec3::new(-0.9, 1.0, -1.2), turret: None, weapons: &[W_PORT_MG], hide_rider: true },
    cabin_seat(0.0, 1.0, 0.0),
    cabin_seat(0.0, 1.0, 0.0),
];
static BRADLEY_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.66371, 17.81716, 8.55864], pitch_px: [8.66371, 19.72487, 5.93254],
    parent: None, muzzle_len: 3.0,
    pos: Vec3::new(-0.152, 2.236, -0.128), barrel: Vec3::new(0.0, 0.437, 0.601),
    yaw_speed: 12.5, pitch_speed: 10.0, pitch_min: -10.0, pitch_max: 60.0, controller: 0,
}];
static BRADLEY_PARTS: [PartDef; 16] = [
    PartDef { name: "wheel_l0", pivot_px: [2.20978, 11.29919, -8.40456], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [13.79022, 11.29919, -8.40456], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [2.21112, 10.13899, -3.93582], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [13.78888, 10.13899, -3.93582], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [2.21112, 10.13899, -0.13639], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [13.78888, 10.13899, -0.13639], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [2.21112, 10.13899, 3.62827], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [13.78888, 10.13899, 3.62827], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [2.21112, 10.13899, 8.83639], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [13.78888, 10.13899, 8.83639], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [2.21112, 10.13899, 12.64804], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [13.78888, 10.13899, 12.64804], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l6", pivot_px: [2.21112, 10.13899, 16.4127], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r6", pivot_px: [13.78888, 10.13899, 16.4127], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l7", pivot_px: [2.43025, 11.71666, 21.38211], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r7", pivot_px: [13.56975, 11.71666, 21.38211], kind: PartKind::Track { left: false } },
];

static LAV25_SEATS: [Seat; 5] = [
    Seat { pos: Vec3::new(0.554, -0.5, -0.09), turret: Some(0), weapons: &[W_AUTOCANNON_25MM, W_COAX_MG, W_TOW], hide_rider: true },
    cabin_seat(0.0, 1.0, 0.0),
    Seat { pos: Vec3::new(0.0, 1.0, 0.0), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
    cabin_seat(0.0, 1.0, 0.0),
    cabin_seat(0.0, 1.0, 0.0),
];
static LAV25_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [7.49566, 18.51292, 12.83489], pitch_px: [8.19405, 20.00752, 8.59478],
    parent: None, muzzle_len: 2.8,
    pos: Vec3::new(0.12, 2.51, -1.159), barrel: Vec3::new(-0.167, 0.358, 1.017),
    yaw_speed: 15.0, pitch_speed: 15.0, pitch_min: -6.0, pitch_max: 27.0, controller: 0,
}];
static LAV25_PARTS: [PartDef; 8] = [
    PartDef { name: "wheel_l0", pivot_px: [2.29415, 10.63769, -1.24399], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_r0", pivot_px: [13.70585, 10.63769, -1.24399], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_l1", pivot_px: [2.29415, 10.63769, 4.45101], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_r1", pivot_px: [13.70585, 10.63769, 4.45101], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_l2", pivot_px: [2.29415, 10.63769, 11.65773], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r2", pivot_px: [13.70585, 10.63769, 11.65773], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_l3", pivot_px: [2.29415, 10.63769, 17.17028], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r3", pivot_px: [13.70585, 10.63769, 17.17028], kind: PartKind::Wheel { front: false } },
];

static LAV150_SEATS: [Seat; 5] = [
    Seat { pos: Vec3::new(0.36, -0.5, 0.56), turret: Some(0), weapons: &[W_AUTOCANNON_20MM, W_COAX_MG], hide_rider: true },
    cabin_seat(0.0, 1.0, 0.0),
    Seat { pos: Vec3::new(0.0, 1.0, 0.0), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
    cabin_seat(0.0, 1.0, 0.0),
    cabin_seat(0.0, 1.0, 0.0),
];
static LAV150_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 19.4802, 8.0], pitch_px: [7.88837, 21.08842, 4.07054],
    parent: None, muzzle_len: 2.4,
    pos: Vec3::new(0.0, 2.4003, 0.0), barrel: Vec3::new(0.0234375, 0.33795, 0.825),
    yaw_speed: 12.5, pitch_speed: 10.0, pitch_min: -15.0, pitch_max: 32.5, controller: 0,
}];
static LAV150_PARTS: [PartDef; 4] = [
    PartDef { name: "wheel_l0", pivot_px: [3.38888, 11.61986, 0.47004], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_r0", pivot_px: [12.61112, 11.61986, 0.47004], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_l1", pivot_px: [3.38888, 11.61986, 15.47341], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r1", pivot_px: [12.61112, 11.61986, 15.47341], kind: PartKind::Wheel { front: false } },
];

static TRUCK_SEATS: [Seat; 2] = [
    cabin_seat(0.6625, 1.025, 3.6375),
    cabin_seat(-0.6625, 1.025, 3.6375),
];
static TRUCK_PARTS: [PartDef; 7] = [
    PartDef { name: "wheel_l0", pivot_px: [3.35915, 10.50242, -6.55954], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_r0", pivot_px: [12.64085, 10.50242, -6.55954], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_l1", pivot_px: [3.35915, 10.50242, 12.83422], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r1", pivot_px: [12.64085, 10.50242, 12.83422], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_l2", pivot_px: [3.35915, 10.50242, 18.29405], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r2", pivot_px: [12.64085, 10.50242, 18.29405], kind: PartKind::Wheel { front: false } },
    PartDef { name: "steer", pivot_px: [4.98572, 17.22852, -12.12003], kind: PartKind::Steer },
];

static LAVAD_SEATS: [Seat; 5] = [
    Seat { pos: Vec3::new(0.63, -0.5, 0.56), turret: Some(0), weapons: &[W_AUTOCANNON_25MM_AA, W_LOCK_FIM92], hide_rider: true },
    cabin_seat(0.0, 1.0, 0.0),
    Seat { pos: Vec3::new(0.0, 1.0, 0.0), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
    cabin_seat(0.0, 1.0, 0.0),
    cabin_seat(0.0, 1.0, 0.0),
];
static LAVAD_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [7.51306, 18.15014, 12.66804], pitch_px: [7.07281, 19.94063, 14.00177],
    parent: None, muzzle_len: 2.6,
    pos: Vec3::new(0.12, 2.51, -1.159), barrel: Vec3::new(0.109, 0.445, -0.33),
    yaw_speed: 15.0, pitch_speed: 15.0, pitch_min: -8.0, pitch_max: 60.0, controller: 0,
}];
static LAVAD_PARTS: [PartDef; 8] = [
    PartDef { name: "wheel_l0", pivot_px: [2.49105, 10.54666, -0.925], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_r0", pivot_px: [13.50895, 10.54666, -0.925], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_l1", pivot_px: [2.49105, 10.54666, 4.57348], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_r1", pivot_px: [13.50895, 10.54666, 4.57348], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_l2", pivot_px: [2.49105, 10.54666, 11.53151], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r2", pivot_px: [13.50895, 10.54666, 11.53151], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_l3", pivot_px: [2.49105, 10.54666, 16.85383], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r3", pivot_px: [13.50895, 10.54666, 16.85383], kind: PartKind::Wheel { front: false } },
];

static YX100_SEATS: [Seat; 5] = [
    Seat { pos: Vec3::new(1.016, -0.17, 1.164), turret: Some(0), weapons: &[W_CANNON_YX100, W_COMMANDER_MG], hide_rider: true },
    Seat { pos: Vec3::new(-0.948, 0.775, -0.716), turret: Some(0), weapons: &[W_AUTOCANNON_30MM], hide_rider: true },
    Seat { pos: Vec3::new(1.078, 0.488, -0.712), turret: Some(0), weapons: &[W_SWARM_DRONE], hide_rider: true },
    seat(1.406, 1.14, -6.2),
    seat(-1.406, 1.14, -6.2),
];
static YX100_TURRETS: [TurretDef; 2] = [
    TurretDef {
        yaw_part: Some("turret"), pitch_part: Some("barrel"),
        yaw_px: [8.0, 11.28382, 8.66928], pitch_px: [7.98582, 12.15827, 7.66406],
        parent: None, muzzle_len: 7.5,
        pos: Vec3::new(0.0, 2.632, -0.539), barrel: Vec3::new(0.0, 0.704, 0.81),
        yaw_speed: 3.0, pitch_speed: 3.0, pitch_min: -4.0, pitch_max: 30.0, controller: 0,
    },
    TurretDef {
        yaw_part: Some("cmd_yaw"), pitch_part: Some("cmd_pitch"),
        yaw_px: [9.17646, 13.06024, 9.55816], pitch_px: [9.17414, 13.61878, 9.47313],
        parent: Some(0), muzzle_len: 2.4,
        pos: Vec3::new(-0.948, 3.8, -0.716), barrel: Vec3::new(0.0, 0.3, 0.3),
        yaw_speed: 14.0, pitch_speed: 14.0, pitch_min: -10.0, pitch_max: 60.0, controller: 1,
    },
];
static YX100_PARTS: [PartDef; 18] = [
    PartDef { name: "wheel_l0", pivot_px: [5.13689, 8.97484, 3.11584], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [10.86311, 8.97484, 3.11584], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [5.13689, 8.97484, 4.67923], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [10.86311, 8.97484, 4.67923], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [5.13689, 8.97484, 6.23739], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [10.86311, 8.97484, 6.23739], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [5.13689, 8.97484, 9.30142], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [10.77945, 8.97484, 9.30142], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [5.13689, 8.97484, 10.85958], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [10.77945, 8.97484, 10.85958], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [5.13689, 8.97484, 12.41775], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [10.77945, 8.97484, 12.41775], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l6", pivot_px: [5.2415, 10.01062, 1.62564], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r6", pivot_px: [10.7585, 10.01062, 1.62564], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l7", pivot_px: [5.39313, 9.95834, 13.7563], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r7", pivot_px: [10.60687, 9.95834, 13.338], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l8", pivot_px: [5.13689, 8.97484, 7.74326], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r8", pivot_px: [10.86311, 8.97484, 7.74326], kind: PartKind::Track { left: false } },
];

const AH6_HELI: HeliParams = HeliParams {
    max_speed: 1.05,
    lift_power: 0.06,
    gravity: 0.04,
    pitch_speed: 1.0,
    roll_speed: 0.75,
    yaw_speed: 1.0,
    max_tilt_deg: 28.0,
    air_drag: 0.04,
    spool_rate: 0.05,
};
static AH6_SEATS: [Seat; 4] = [
    Seat { pos: Vec3::new(0.338, 0.638, 0.75), turret: None, weapons: &[W_AH6_MINIGUN, W_ROCKET], hide_rider: true },
    Seat { pos: Vec3::new(-0.3375, 0.638, 0.75), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
    seat(-1.05, 0.3, 0.0),
    seat(1.05, 0.3, 0.0),
];
static A10_PARTS: [PartDef; 2] = [
    PartDef { name: "fan_l", pivot_px: [12.37422, 16.9603, 16.65096], kind: PartKind::AirProp { axis_y: false } },
    PartDef { name: "fan_r", pivot_px: [3.62578, 16.9603, 16.65096], kind: PartKind::AirProp { axis_y: false } },
];
static AC130_PARTS: [PartDef; 4] = [
    PartDef { name: "prop1", pivot_px: [2.12358, 12.43867, 3.78286], kind: PartKind::AirProp { axis_y: false } },
    PartDef { name: "prop2", pivot_px: [13.87642, 12.43867, 3.78286], kind: PartKind::AirProp { axis_y: false } },
    PartDef { name: "prop3", pivot_px: [19.77476, 12.66838, 3.78286], kind: PartKind::AirProp { axis_y: false } },
    PartDef { name: "prop4", pivot_px: [-3.77476, 12.66838, 3.78286], kind: PartKind::AirProp { axis_y: false } },
];
static JU87_PARTS: [PartDef; 1] = [
    PartDef { name: "prop", pivot_px: [8.0, 13.95803, -9.35394], kind: PartKind::AirProp { axis_y: false } },
];
static KIROV_PARTS: [PartDef; 5] = [
    PartDef { name: "prop1", pivot_px: [8.0, 29.0477, 16.02923], kind: PartKind::AirProp { axis_y: false } },
    PartDef { name: "prop2", pivot_px: [0.50283, 21.55053, 16.02923], kind: PartKind::AirProp { axis_y: false } },
    PartDef { name: "prop3", pivot_px: [15.49717, 21.55053, 16.02923], kind: PartKind::AirProp { axis_y: false } },
    PartDef { name: "prop4", pivot_px: [0.45446, 22.88067, 8.38695], kind: PartKind::AirProp { axis_y: true } },
    PartDef { name: "prop5", pivot_px: [15.54554, 22.88067, 8.38695], kind: PartKind::AirProp { axis_y: true } },
];
static AH6_PARTS: [PartDef; 2] = [
    PartDef { name: "main_rotor", pivot_px: [8.0, 8.42313, 8.0], kind: PartKind::MainRotor },
    PartDef { name: "tail_rotor", pivot_px: [6.54684, 14.61403, 27.24768], kind: PartKind::TailRotor },
];

const MI28_HELI: HeliParams = HeliParams {
    max_speed: 0.97,
    lift_power: 0.058,
    gravity: 0.04,
    pitch_speed: 0.75,
    roll_speed: 0.6,
    yaw_speed: 0.85,
    max_tilt_deg: 24.0,
    air_drag: 0.04,
    spool_rate: 0.045,
};
static MI28_SEATS: [Seat; 2] = [
    Seat { pos: Vec3::new(0.0, 1.472, 1.69), turret: None, weapons: &[W_ROCKET, W_LOCK_AGM65], hide_rider: true },
    Seat { pos: Vec3::new(0.0, 1.003, 2.859), turret: Some(0), weapons: &[W_AUTOCANNON_30MM, W_LOCK_AGM65, W_SWARM_DRONE], hide_rider: true },
];
static MI28_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 9.93112, 0.74132], pitch_px: [8.0, 8.98383, 0.82938],
    parent: None, muzzle_len: 2.0,
    pos: Vec3::new(0.0, 0.83, 3.16), barrel: Vec3::new(0.0, -0.413, -0.038),
    yaw_speed: 14.0, pitch_speed: 14.0, pitch_min: -45.0, pitch_max: 15.0, controller: 1,
}];
static MI28_PARTS: [PartDef; 2] = [
    PartDef { name: "main_rotor", pivot_px: [8.0, 14.58585, 7.27519], kind: PartKind::MainRotor },
    PartDef { name: "tail_rotor", pivot_px: [8.0, 15.43867, 28.58535], kind: PartKind::TailRotor },
];

const A10_PLANE: PlaneParams = PlaneParams {
    max_speed: 1.75,
    stall_speed: 0.50,
    thrust_accel: 0.045,
    air_drag: 0.025,
    gravity: 0.04,
    pitch_speed: 1.0,
    roll_speed: 1.0,
    yaw_speed: 1.0,
};
const J16_PLANE: PlaneParams = PlaneParams {
    max_speed: 2.10,
    stall_speed: 0.55,
    thrust_accel: 0.055,
    air_drag: 0.024,
    gravity: 0.04,
    pitch_speed: 1.15,
    roll_speed: 1.25,
    yaw_speed: 1.1,
};
static A10_SEATS: [Seat; 1] = [
    Seat { pos: Vec3::new(0.0, 1.85, 1.8), turret: None, weapons: &[W_GAU8_30MM, W_ROCKET, W_BOMB_MK82, W_LOCK_AGM65], hide_rider: true },
];
static J16_SEATS: [Seat; 2] = [
    Seat { pos: Vec3::new(0.0, 1.9, 2.2), turret: None, weapons: &[W_GAU8_30MM, W_BOMB_MK82, W_LOCK_AGM65, W_LOCK_FIM92], hide_rider: true },
    cabin_seat(0.0, 1.9, 0.8),
];

static PLZ05_SEATS: [Seat; 4] = [
    cabin_seat(1.0, 0.8375, 2.656),
    Seat { pos: Vec3::new(1.152, 0.234, 1.214), turret: Some(0), weapons: &[W_HOWITZER_155MM], hide_rider: true },
    Seat { pos: Vec3::new(1.1525, 0.75, -0.51145), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
    cabin_seat(-1.1525, 0.75, -0.51145),
];
static PLZ05_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 12.37931, 9.98034], pitch_px: [8.0, 14.35965, 7.80197],
    parent: None, muzzle_len: 7.5,
    pos: Vec3::new(0.0, 1.93, -0.878), barrel: Vec3::new(0.0, 0.878, 0.965),
    yaw_speed: 3.0, pitch_speed: 3.0, pitch_min: -3.0, pitch_max: 65.0, controller: 1,
}];
static PLZ05_PARTS: [PartDef; 12] = [
    PartDef { name: "wheel_l0", pivot_px: [3.92051, 10.06892, -2.98427], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [12.07949, 10.06892, -2.98427], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [3.92051, 9.05234, 0.3427], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [12.07949, 9.05234, 0.3427], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [3.92051, 9.05234, 3.11517], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [12.07949, 9.05234, 3.11517], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [3.92051, 9.05234, 5.49157], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [12.07949, 9.05234, 5.49157], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [3.92051, 9.05234, 7.86798], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [12.07949, 9.05234, 7.86798], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [3.92051, 9.05234, 10.11236], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [12.07949, 9.05234, 10.11236], kind: PartKind::Track { left: false } },
];

static FH77_SEATS: [Seat; 5] = [
    cabin_seat(0.0, 2.275, 5.3125),
    Seat { pos: Vec3::new(0.0, 1.0, 0.0), turret: Some(0), weapons: &[W_HOWITZER_155MM], hide_rider: true },
    Seat { pos: Vec3::new(0.0, 2.275, 4.195), turret: None, weapons: &[W_COMMANDER_MG, W_SWARM_DRONE], hide_rider: true },
    cabin_seat(0.797, 2.275, 4.195),
    cabin_seat(-0.797, 2.275, 4.195),
];
static FH77_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 12.50084, 22.35565], pitch_px: [8.0, 13.23891, 24.06048],
    parent: None, muzzle_len: 7.0,
    pos: Vec3::new(0.0, 1.991, -6.382), barrel: Vec3::new(0.0, 0.328, -0.758),
    yaw_speed: 3.5, pitch_speed: 3.5, pitch_min: 0.0, pitch_max: 55.0, controller: 1,
}];
static FH77_PARTS: [PartDef; 7] = [
    PartDef { name: "wheel_l0", pivot_px: [3.19532, 10.18757, -4.87206], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_r0", pivot_px: [12.80468, 10.18757, -4.87206], kind: PartKind::Wheel { front: true } },
    PartDef { name: "wheel_l1", pivot_px: [3.19532, 10.18757, 13.79028], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r1", pivot_px: [12.80468, 10.18757, 13.79028], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_l2", pivot_px: [3.19532, 10.18757, 18.4295], kind: PartKind::Wheel { front: false } },
    PartDef { name: "wheel_r2", pivot_px: [12.80468, 10.18757, 18.4295], kind: PartKind::Wheel { front: false } },
    PartDef { name: "steer", pivot_px: [8.0, 15.32152, -6.14351], kind: PartKind::Steer },
];

static PRISM_SEATS: [Seat; 2] = [
    Seat { pos: Vec3::new(0.0, -0.5, 0.0), turret: Some(0), weapons: &[W_PRISM_LASER], hide_rider: true },
    Seat { pos: Vec3::new(-0.59375, 1.0, 3.0625), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
];
static PRISM_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 16.69489, 5.02264], pitch_px: [8.0, 22.67483, 5.98145],
    parent: None, muzzle_len: 2.0,
    pos: Vec3::new(0.0, 2.144, 0.738), barrel: Vec3::new(0.0, 1.484, -0.238),
    yaw_speed: 6.0, pitch_speed: 6.0, pitch_min: -15.0, pitch_max: 32.5, controller: 0,
}];
static PRISM_PARTS: [PartDef; 14] = [
    PartDef { name: "wheel_l0", pivot_px: [-0.65452, 12.55687, -5.72612], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r0", pivot_px: [16.65452, 12.55687, -5.72612], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l1", pivot_px: [-0.85637, 10.51309, -1.43671], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r1", pivot_px: [16.85637, 10.51309, -1.43671], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l2", pivot_px: [-0.85637, 10.51309, 3.30688], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r2", pivot_px: [16.85637, 10.51309, 3.30688], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l3", pivot_px: [-0.85637, 10.51309, 8.05046], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r3", pivot_px: [16.85637, 10.51309, 8.05046], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l4", pivot_px: [-0.85637, 10.51309, 12.79405], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r4", pivot_px: [16.85637, 10.51309, 12.79405], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l5", pivot_px: [-0.85637, 10.51309, 17.56286], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r5", pivot_px: [16.85637, 10.51309, 17.56286], kind: PartKind::Track { left: false } },
    PartDef { name: "wheel_l6", pivot_px: [-0.85637, 12.35501, 21.72612], kind: PartKind::Track { left: true } },
    PartDef { name: "wheel_r6", pivot_px: [16.85637, 12.35501, 21.72612], kind: PartKind::Track { left: false } },
];

static STATIC_TOW_SEATS: [Seat; 1] = [Seat { pos: Vec3::new(0.0, -0.4, -0.7), turret: Some(0), weapons: &[W_TOW], hide_rider: false }];
static STATIC_TOW_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 20.80546, 8.0], pitch_px: [8.0, 23.4985, 8.0],
    parent: None, muzzle_len: 1.4,
    pos: Vec3::new(0.0, 0.969, 0.0), barrel: Vec3::new(0.0, 0.206, 0.0),
    yaw_speed: 12.0, pitch_speed: 12.0, pitch_min: -40.0, pitch_max: 40.0, controller: 0,
}];
static MK42_SEATS: [Seat; 1] = [Seat { pos: Vec3::new(0.0, 0.8, 0.0), turret: Some(0), weapons: &[W_HOWITZER_155MM], hide_rider: true }];
static MK42_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 9.88853, 8.0], pitch_px: [8.0, 17.68536, 5.69024],
    parent: None, muzzle_len: 5.5,
    pos: Vec3::new(0.0, 0.413, 0.0), barrel: Vec3::new(0.0, 1.747, 0.518),
    yaw_speed: 5.0, pitch_speed: 5.0, pitch_min: -15.0, pitch_max: 85.0, controller: 0,
}];
static MLE1934_SEATS: [Seat; 1] = [Seat { pos: Vec3::new(0.0, 0.6, 0.0), turret: Some(0), weapons: &[W_CANNON_YX100], hide_rider: true }];
static MLE1934_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 8.60321, 8.0], pitch_px: [8.0, 12.39968, 3.56711],
    parent: None, muzzle_len: 6.5,
    pos: Vec3::new(0.0, 0.197, 0.0), barrel: Vec3::new(0.0, 1.302, 1.521),
    yaw_speed: 4.0, pitch_speed: 4.0, pitch_min: -5.0, pitch_max: 30.0, controller: 0,
}];
static BL132_SEATS: [Seat; 1] = [Seat { pos: Vec3::new(0.0, 0.9, 0.0), turret: Some(0), weapons: &[W_HOWITZER_155MM], hide_rider: true }];
static BL132_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 9.26649, 8.0], pitch_px: [7.99815, 16.66807, 9.29528],
    parent: None, muzzle_len: 6.0,
    pos: Vec3::new(0.0, 0.375, 0.0), barrel: Vec3::new(0.0, 2.25, -0.394),
    yaw_speed: 4.5, pitch_speed: 4.5, pitch_min: -5.0, pitch_max: 85.0, controller: 0,
}];
static HPJ11_SEATS: [Seat; 1] = [Seat { pos: Vec3::new(0.0, 0.6, 0.0), turret: Some(0), weapons: &[W_GAU8_30MM], hide_rider: true }];
static HPJ11_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 8.06265, 8.0], pitch_px: [8.0, 16.6769, 6.43377],
    parent: None, muzzle_len: 2.5,
    pos: Vec3::new(0.0, 0.25, 0.0), barrel: Vec3::new(0.0, 1.125, 0.25),
    yaw_speed: 18.0, pitch_speed: 18.0, pitch_min: -32.5, pitch_max: 90.0, controller: 0,
}];
static TYPE63_SEATS: [Seat; 1] = [Seat { pos: Vec3::new(0.0, -0.3, -0.9), turret: Some(0), weapons: &[W_MLRS], hide_rider: false }];
static TYPE63_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 12.35204, 9.51426], pitch_px: [8.0, 18.40907, 11.40708],
    parent: None, muzzle_len: 1.5,
    pos: Vec3::new(0.0, 0.457, -0.163), barrel: Vec3::new(0.0, 0.65, -0.203),
    yaw_speed: 10.0, pitch_speed: 10.0, pitch_min: -5.0, pitch_max: 60.0, controller: 0,
}];
static LASER_TOWER_SEATS: [Seat; 1] = [Seat { pos: Vec3::new(0.0, 0.2, 0.0), turret: Some(0), weapons: &[W_PRISM_LASER], hide_rider: true }];
static LASER_TOWER_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 16.57988, 8.0], pitch_px: [8.0, 26.03707, 8.0],
    parent: None, muzzle_len: 1.6,
    pos: Vec3::new(0.0, 0.656, 0.0), barrel: Vec3::new(0.0, 0.734, 0.0),
    yaw_speed: 14.0, pitch_speed: 14.0, pitch_min: -42.5, pitch_max: 90.0, controller: 0,
}];

static VEHICLES: [VehicleDef; 43] = [VehicleDef {
    id: "sbw:sodayo_pick_up",
    half_width: 1.25,
    half_length: 3.375,
    center_z: 0.563,
    height: 2.25,
    seats: &BASE_SEATS,
    turrets: &[],
    parts: &SODAYO_PARTS,
    motor: Motor::Wheel,
    smoke: None,
    model: "sbw:sodayo_pick_up",
    texture: "sbw:item/sodayo_pick_up_model",
    engine_sound: "sbw:sodayo_pick_up_engine",
    world_scale: 2.74379,
    step_height: SODAYO_STEP,
    // Orijinal SBW: SteeringSpeed 0.075, InertiaRotateRate 0.6 (burada yumuşatılmış).
    steer: SODAYO_STEER,
    drive: SODAYO_DRIVE,
},
    sodayo_variant("sbw:sodayo_pick_up_hmg", "sbw:item/sodayo_pick_up_hmg_model", &HMG_SEATS, &HMG_TURRETS),
    sodayo_variant("sbw:sodayo_pick_up_rocket", "sbw:item/sodayo_pick_up_rocket_model", &ROCKET_SEATS, &ROCKET_TURRETS),
    sodayo_variant("sbw:sodayo_pick_up_tow", "sbw:item/sodayo_pick_up_tow_model", &TOW_SEATS, &TOW_TURRETS),
    VehicleDef {
        id: "sbw:t_90a",
        half_width: 2.15,
        half_length: 4.55,
        center_z: 0.156,
        height: 2.55,
        seats: &T90_SEATS,
        turrets: &T90_TURRETS,
        parts: &T90_PARTS,
        motor: Motor::Track(TANK_TRACK_STD),
        smoke: Some(Vec3::new(0.0, 2.2, 0.0)),
        model: "sbw:t_90a",
        texture: "sbw:item/t_90a_model",
        engine_sound: "sbw:t_90a_engine",
        world_scale: 5.19022,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:m_1a_2",
        half_width: 2.25,
        half_length: 4.97,
        center_z: -0.531,
        height: 2.65,
        seats: &M1A2_SEATS,
        turrets: &M1A2_TURRETS,
        parts: &M1A2_PARTS,
        motor: Motor::Track(TANK_TRACK_STD),
        smoke: Some(Vec3::new(0.0, 2.75, -0.21)),
        model: "sbw:m_1a_2",
        texture: "sbw:item/m_1a_2_model",
        engine_sound: "sbw:yx_100_engine",
        world_scale: 4.60787,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:ztz_99a",
        half_width: 2.25,
        half_length: 4.41,
        center_z: -0.094,
        height: 2.65,
        seats: &ZTZ99A_SEATS,
        turrets: &ZTZ99A_TURRETS,
        parts: &ZTZ99A_PARTS,
        motor: Motor::Track(TANK_TRACK_ZTZ),
        smoke: Some(Vec3::new(0.0, 2.6, 0.0)),
        model: "sbw:ztz_99a",
        texture: "sbw:item/ztz_99a_model",
        engine_sound: "sbw:ztz_99a_engine",
        world_scale: 5.77734,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:speedboat",
        half_width: 1.15,
        half_length: 4.87,
        center_z: 1.063,
        height: 1.85,
        seats: &SPEEDBOAT_SEATS,
        turrets: &SPEEDBOAT_TURRETS,
        parts: &SPEEDBOAT_PARTS,
        motor: Motor::Boat(SPEEDBOAT_PARAMS),
        smoke: Some(Vec3::new(0.0, 1.2, -2.5)),
        model: "sbw:speedboat",
        texture: "sbw:item/speedboat_model",
        engine_sound: "sbw:speedboat_engine",
        world_scale: 4.07780,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:tiny_speedboat",
        half_width: 0.75,
        half_length: 1.375,
        center_z: 0.0,
        height: 0.9,
        seats: &TINY_SPEEDBOAT_SEATS,
        turrets: &[],
        parts: &TINY_SPEEDBOAT_PARTS,
        motor: Motor::Boat(TINY_SPEEDBOAT_PARAMS),
        smoke: None,
        model: "sbw:tiny_speedboat",
        texture: "sbw:item/tiny_speedboat_model",
        engine_sound: "sbw:tiny_speedboat_engine",
        world_scale: 1.0,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:bmp_2",
        half_width: 2.06,
        half_length: 4.19,
        center_z: 0.375,
        height: 2.35,
        seats: &BMP2_SEATS,
        turrets: &BMP2_TURRETS,
        parts: &BMP2_PARTS,
        motor: Motor::Track(TANK_TRACK_STD),
        smoke: Some(Vec3::new(0.0, 2.2, -0.6)),
        model: "sbw:bmp_2",
        texture: "sbw:item/bmp_2_model",
        engine_sound: "sbw:bmp_2_engine",
        world_scale: 3.63663,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:bradley",
        half_width: 1.75,
        half_length: 3.88,
        center_z: 0.25,
        height: 2.55,
        seats: &BRADLEY_SEATS,
        turrets: &BRADLEY_TURRETS,
        parts: &BRADLEY_PARTS,
        motor: Motor::Track(TANK_TRACK_STD),
        smoke: Some(Vec3::new(0.0, 2.4, -0.1)),
        model: "sbw:bradley",
        texture: "sbw:item/bradley_model",
        engine_sound: "sbw:bradley_engine",
        world_scale: 3.66059,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:lav_25",
        half_width: 1.56,
        half_length: 3.94,
        center_z: 0.25,
        height: 2.65,
        seats: &LAV25_SEATS,
        turrets: &LAV25_TURRETS,
        parts: &LAV25_PARTS,
        motor: Motor::Wheel,
        smoke: Some(Vec3::new(0.0, 2.5, -1.1)),
        model: "sbw:lav_25",
        texture: "sbw:item/lav_25_model",
        engine_sound: "sbw:lav_150_engine",
        world_scale: 3.83671,
        step_height: SODAYO_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:lav_150",
        half_width: 1.38,
        half_length: 3.19,
        center_z: -0.125,
        height: 2.55,
        seats: &LAV150_SEATS,
        turrets: &LAV150_TURRETS,
        parts: &LAV150_PARTS,
        motor: Motor::Wheel,
        smoke: Some(Vec3::new(0.0, 2.4, 0.0)),
        model: "sbw:lav_150",
        texture: "sbw:item/lav_150_model",
        engine_sound: "sbw:lav_150_engine",
        world_scale: 3.35920,
        step_height: SODAYO_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:truck",
        half_width: 1.38,
        half_length: 4.41,
        center_z: 0.72,
        height: 2.85,
        seats: &TRUCK_SEATS,
        turrets: &[],
        parts: &TRUCK_PARTS,
        motor: Motor::Wheel,
        smoke: None,
        model: "sbw:truck",
        texture: "sbw:item/truck_model",
        engine_sound: "sbw:truck_engine",
        world_scale: 3.51655,
        step_height: SODAYO_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:lav_ad",
        half_width: 1.56,
        half_length: 3.94,
        center_z: 0.25,
        height: 2.65,
        seats: &LAVAD_SEATS,
        turrets: &LAVAD_TURRETS,
        parts: &LAVAD_PARTS,
        motor: Motor::Wheel,
        smoke: Some(Vec3::new(0.0, 2.5, -1.1)),
        model: "sbw:lav_ad",
        texture: "sbw:item/lav_ad_model",
        engine_sound: "sbw:lav_150_engine",
        world_scale: 3.97377,
        step_height: SODAYO_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:yx_100",
        half_width: 2.85,
        half_length: 5.85,
        center_z: 0.28,
        height: 3.10,
        seats: &YX100_SEATS,
        turrets: &YX100_TURRETS,
        parts: &YX100_PARTS,
        motor: Motor::Track(TANK_TRACK_STD),
        smoke: Some(Vec3::new(0.0, 2.8, -0.5)),
        model: "sbw:yx_100",
        texture: "sbw:item/yx_100_model",
        engine_sound: "sbw:yx_100_engine",
        world_scale: 10.30928,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:ah_6",
        half_width: 1.35,
        half_length: 3.25,
        center_z: 0.0,
        height: 2.45,
        seats: &AH6_SEATS,
        turrets: &[],
        parts: &AH6_PARTS,
        motor: Motor::Heli(AH6_HELI),
        smoke: None,
        model: "sbw:ah_6",
        texture: "sbw:item/ah_6_model",
        engine_sound: "sbw:ah_6_engine",
        world_scale: 3.83450,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:mi_28",
        half_width: 1.85,
        half_length: 5.5,
        center_z: -0.42,
        height: 3.1,
        seats: &MI28_SEATS,
        turrets: &MI28_TURRETS,
        parts: &MI28_PARTS,
        motor: Motor::Heli(MI28_HELI),
        smoke: None,
        model: "sbw:mi_28",
        texture: "sbw:item/mi_28_model",
        engine_sound: "sbw:mi_28_engine",
        world_scale: 6.96427,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:a_10a",
        half_width: 2.2,
        half_length: 4.5,
        center_z: 0.5,
        height: 2.8,
        seats: &A10_SEATS,
        turrets: &[],
        parts: &A10_PARTS,
        motor: Motor::Plane(A10_PLANE),
        smoke: None,
        model: "sbw:a_10a",
        texture: "sbw:item/a_10a_model",
        engine_sound: "sbw:a_10a_engine",
        world_scale: 4.53124,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:j_16",
        half_width: 2.2,
        half_length: 5.2,
        center_z: 0.0,
        height: 2.8,
        seats: &J16_SEATS,
        turrets: &[],
        parts: &[],
        motor: Motor::Plane(J16_PLANE),
        smoke: None,
        model: "sbw:j_16",
        texture: "sbw:item/j_16_model",
        engine_sound: "sbw:a_10a_engine",
        world_scale: 7.37735,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:plz_05",
        half_width: 2.19,
        half_length: 4.47,
        center_z: 0.906,
        height: 2.85,
        seats: &PLZ05_SEATS,
        turrets: &PLZ05_TURRETS,
        parts: &PLZ05_PARTS,
        motor: Motor::Track(TANK_TRACK_STD),
        smoke: Some(Vec3::new(0.0, 2.5, -0.8)),
        model: "sbw:plz_05",
        texture: "sbw:item/plz_05_model",
        engine_sound: "sbw:plz_05_engine",
        world_scale: 7.08968,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:fh_77bw",
        half_width: 2.2,
        half_length: 6.5,
        center_z: 1.0,
        height: 3.1,
        seats: &FH77_SEATS,
        turrets: &FH77_TURRETS,
        parts: &FH77_PARTS,
        motor: Motor::Wheel,
        smoke: Some(Vec3::new(0.0, 2.5, 0.0)),
        model: "sbw:fh_77bw",
        texture: "sbw:item/fh_77bw_model",
        engine_sound: "sbw:truck_engine",
        world_scale: 7.11339,
        step_height: SODAYO_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:prism_tank",
        half_width: 2.62,
        half_length: 4.28,
        center_z: 0.344,
        height: 3.1,
        seats: &PRISM_SEATS,
        turrets: &PRISM_TURRETS,
        parts: &PRISM_PARTS,
        motor: Motor::Track(TANK_TRACK_STD),
        smoke: Some(Vec3::new(0.0, 2.5, 0.5)),
        model: "sbw:prism_tank",
        texture: "sbw:item/prism_tank_model",
        engine_sound: "sbw:prism_tank_engine",
        world_scale: 3.96322,
        step_height: TANK_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:tow",
        half_width: 0.75,
        half_length: 0.9,
        center_z: 0.0,
        height: 1.6,
        seats: &STATIC_TOW_SEATS,
        turrets: &STATIC_TOW_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:tow",
        texture: "sbw:item/tow_model",
        engine_sound: "",
        world_scale: 1.22311,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:mk_42",
        half_width: 1.8,
        half_length: 2.2,
        center_z: 0.0,
        height: 2.9,
        seats: &MK42_SEATS,
        turrets: &MK42_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:mk_42",
        texture: "sbw:item/mk_42_model",
        engine_sound: "",
        world_scale: 3.58474,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:mle_1934",
        half_width: 2.2,
        half_length: 2.8,
        center_z: 0.0,
        height: 2.8,
        seats: &MLE1934_SEATS,
        turrets: &MLE1934_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:mle_1934",
        texture: "sbw:item/mle_1934_model",
        engine_sound: "",
        world_scale: 5.48847,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:bl_132",
        half_width: 2.0,
        half_length: 2.5,
        center_z: 0.0,
        height: 3.2,
        seats: &BL132_SEATS,
        turrets: &BL132_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:bl_132",
        texture: "sbw:item/bl_132_model",
        engine_sound: "",
        world_scale: 4.86381,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:hpj_11",
        half_width: 1.3,
        half_length: 1.5,
        center_z: 0.0,
        height: 2.8,
        seats: &HPJ11_SEATS,
        turrets: &HPJ11_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:hpj_11",
        texture: "sbw:item/hpj_11_model",
        engine_sound: "",
        world_scale: 2.55389,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:type_63",
        half_width: 0.95,
        half_length: 1.2,
        center_z: 0.0,
        height: 1.5,
        seats: &TYPE63_SEATS,
        turrets: &TYPE63_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:type_63",
        texture: "sbw:item/type_63_model",
        engine_sound: "",
        world_scale: 1.71700,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:laser_tower",
        half_width: 0.8,
        half_length: 0.8,
        center_z: 0.0,
        height: 2.2,
        seats: &LASER_TOWER_SEATS,
        turrets: &LASER_TOWER_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:laser_tower",
        texture: "sbw:item/laser_tower_model",
        engine_sound: "",
        world_scale: 1.24244,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:ac_130h",
        half_width: 4.5,
        half_length: 12.0,
        center_z: 0.0,
        height: 5.5,
        seats: &AC130H_SEATS,
        turrets: &[],
        parts: &AC130_PARTS,
        motor: Motor::Plane(AC130H_PLANE),
        smoke: None,
        model: "sbw:ac_130h",
        texture: "sbw:item/ac_130h_model",
        engine_sound: "sbw:ac_130h_engine",
        world_scale: 19.62709,
        step_height: 1.0,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:ju_87",
        half_width: 2.2,
        half_length: 4.2,
        center_z: 0.0,
        height: 2.8,
        seats: &JU87_SEATS,
        turrets: &JU87_TURRETS,
        parts: &JU87_PARTS,
        motor: Motor::Plane(JU87_PLANE),
        smoke: None,
        model: "sbw:ju_87",
        texture: "sbw:item/ju_87_model",
        engine_sound: "sbw:ju_87_engine",
        world_scale: 4.41638,
        step_height: 1.0,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:kirov",
        half_width: 5.0,
        half_length: 14.0,
        center_z: 0.0,
        height: 9.0,
        seats: &KIROV_SEATS,
        turrets: &[],
        parts: &KIROV_PARTS,
        motor: Motor::Airship(KIROV_AIRSHIP),
        smoke: None,
        model: "sbw:kirov",
        texture: "sbw:item/kirov_model",
        engine_sound: "sbw:kirov_engine",
        world_scale: 22.05072,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:drone",
        half_width: 0.4,
        half_length: 0.4,
        center_z: 0.0,
        height: 0.45,
        seats: &DRONE_SEATS,
        turrets: &[],
        parts: &DRONE_PARTS,
        motor: Motor::Heli(DRONE_HELI),
        smoke: None,
        model: "sbw:drone",
        texture: "sbw:item/drone_model",
        engine_sound: "sbw:drone_engine",
        world_scale: 1.00000,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:air_sheep",
        half_width: 1.5,
        half_length: 2.2,
        center_z: 0.0,
        height: 4.8,
        seats: &AIR_SHEEP_SEATS,
        turrets: &[],
        parts: &[],
        motor: Motor::Airship(AIR_SHEEP_AIRSHIP),
        smoke: None,
        model: "sbw:air_sheep",
        texture: "sbw:item/air_sheep_model",
        engine_sound: "",
        world_scale: 3.58128,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:happiest_ghast",
        half_width: 2.2,
        half_length: 2.2,
        center_z: 0.0,
        height: 4.2,
        seats: &HAPPIEST_GHAST_SEATS,
        turrets: &HAPPIEST_GHAST_TURRETS,
        parts: &[],
        motor: Motor::Airship(GHAST_AIRSHIP),
        smoke: None,
        model: "sbw:happiest_ghast",
        texture: "sbw:item/happiest_ghast_model",
        engine_sound: "",
        world_scale: 3.18340,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:kv_16",
        half_width: 1.4,
        half_length: 2.2,
        center_z: 0.0,
        height: 1.6,
        seats: &KV16_SEATS,
        turrets: &[],
        parts: &[],
        motor: Motor::Plane(KV16_PLANE),
        smoke: None,
        model: "sbw:kv_16",
        texture: "sbw:item/kv_16_model",
        engine_sound: "sbw:kv_16_engine",
        world_scale: 1.00000,
        step_height: 0.8,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:wheel_chair",
        half_width: 0.55,
        half_length: 0.65,
        center_z: 0.0,
        height: 1.2,
        seats: &WHEELCHAIR_SEATS,
        turrets: &[],
        parts: &[],
        motor: Motor::Wheel,
        smoke: None,
        model: "sbw:wheel_chair",
        texture: "sbw:item/wheel_chair_model",
        engine_sound: "sbw:wheel_chair_engine",
        world_scale: 1.09843,
        step_height: 1.0,
        steer: WHEELCHAIR_STEER,
        drive: WHEELCHAIR_DRIVE,
    },
    VehicleDef {
        id: "sbw:mortar",
        half_width: 0.65,
        half_length: 0.75,
        center_z: 0.0,
        height: 1.25,
        seats: &MORTAR_SEATS,
        turrets: &[],
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:mortar",
        texture: "sbw:item/mortar_model",
        engine_sound: "",
        world_scale: 1.45896,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:annihilator",
        half_width: 4.5,
        half_length: 6.5,
        center_z: 0.0,
        height: 5.0,
        seats: &ANNIHILATOR_SEATS,
        turrets: &ANNIHILATOR_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:annihilator",
        texture: "sbw:item/annihilator_model",
        engine_sound: "",
        world_scale: 15.61280,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:waveforce_tower",
        half_width: 1.1,
        half_length: 1.1,
        center_z: 0.0,
        height: 3.4,
        seats: &WAVEFORCE_SEATS,
        turrets: &WAVEFORCE_TURRETS,
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:waveforce_tower",
        texture: "sbw:item/waveforce_tower_model",
        engine_sound: "",
        world_scale: 3.23405,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:tom_6",
        half_width: 0.9,
        half_length: 1.4,
        center_z: 0.0,
        height: 1.1,
        seats: &TOM6_SEATS,
        turrets: &[],
        parts: &[],
        motor: Motor::Plane(TOM6_PLANE),
        smoke: None,
        model: "sbw:tom_6",
        texture: "sbw:item/tom_6_model",
        engine_sound: "sbw:tom_6_engine",
        world_scale: 1.05041,
        step_height: 0.6,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
    VehicleDef {
        id: "sbw:vehicle_assembling_table",
        half_width: 1.0,
        half_length: 1.0,
        center_z: 0.0,
        height: 1.2,
        seats: &ASSEMBLING_TABLE_SEATS,
        turrets: &[],
        parts: &[],
        motor: Motor::Static,
        smoke: None,
        model: "sbw:vehicle_assembling_table",
        texture: "sbw:item/vehicle_assembling_table_model",
        engine_sound: "",
        world_scale: 1.41105,
        step_height: 0.5,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    },
];

// --- Yeni 13 aracın koltuk / taret / motor tanımları ---

const AC130H_PLANE: PlaneParams = PlaneParams {
    max_speed: 1.35, stall_speed: 0.42, thrust_accel: 0.032, air_drag: 0.022,
    gravity: 0.035, pitch_speed: 0.65, roll_speed: 0.55, yaw_speed: 0.65,
};
static AC130H_SEATS: [Seat; 7] = [
    cabin_seat(0.84, 3.38, 14.06),
    Seat { pos: Vec3::new(2.0, 2.4, 8.4), turret: None, weapons: &[W_GAU8_30MM], hide_rider: true },
    Seat { pos: Vec3::new(2.0, 2.4, -3.34), turret: None, weapons: &[W_BOFORS_40MM], hide_rider: true },
    Seat { pos: Vec3::new(2.0, 2.4, -4.77), turret: None, weapons: &[W_M102_105MM], hide_rider: true },
    Seat { pos: Vec3::new(-0.84, 3.38, 14.06), turret: None, weapons: &[W_ROCKET, W_MLRS], hide_rider: true },
    Seat { pos: Vec3::new(0.0, 3.22, 12.96), turret: None, weapons: &[W_LOCK_AGM65, W_LOCK_FIM92], hide_rider: true },
    Seat { pos: Vec3::new(0.0, 3.22, 11.2), turret: None, weapons: &[W_SWARM_DRONE], hide_rider: true },
];

const JU87_PLANE: PlaneParams = PlaneParams {
    max_speed: 1.65, stall_speed: 0.45, thrust_accel: 0.048, air_drag: 0.024,
    gravity: 0.04, pitch_speed: 1.1, roll_speed: 1.15, yaw_speed: 1.0,
};
static JU87_SEATS: [Seat; 2] = [
    Seat { pos: Vec3::new(0.0, 1.4, 1.25), turret: None, weapons: &[W_HMG, W_BOMB_MK84, W_BOMB_MK82], hide_rider: true },
    Seat { pos: Vec3::new(0.0, 1.4, 0.375), turret: Some(0), weapons: &[W_COAX_MG], hide_rider: true },
];
static JU87_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 16.56654, 8.75907], pitch_px: [8.0, 16.56654, 8.75907],
    parent: None, muzzle_len: 1.5,
    pos: Vec3::new(0.0, 2.355, -0.21), barrel: Vec3::new(0.0, 0.0, 0.0),
    yaw_speed: 20.0, pitch_speed: 20.0, pitch_min: -20.0, pitch_max: 60.0, controller: 1,
}];

const KIROV_AIRSHIP: AirshipParams = AirshipParams {
    max_speed: 0.42, max_vertical_speed: 0.20, accel: 0.022, vertical_accel: 0.018, turn_speed: 1.1, drag: 0.05,
};
static KIROV_SEATS: [Seat; 4] = [
    Seat { pos: Vec3::new(0.0, 7.71, 14.69), turret: None, weapons: &[W_BOMB_MK84], hide_rider: false },
    seat(0.0, 7.71, 13.69),
    seat(1.0, 7.71, 13.69),
    seat(-1.0, 7.71, 13.69),
];

const DRONE_HELI: HeliParams = HeliParams {
    max_speed: 1.25, lift_power: 0.075, gravity: 0.035,
    pitch_speed: 1.6, roll_speed: 1.6, yaw_speed: 1.8, max_tilt_deg: 38.0, air_drag: 0.05, spool_rate: 0.25,
};
static DRONE_SEATS: [Seat; 1] = [
    Seat { pos: Vec3::new(0.0, 0.2, 0.0), turret: None, weapons: &[W_BOMB_MK82], hide_rider: true },
];
static DRONE_PARTS: [PartDef; 4] = [
    PartDef { name: "wing_fl", kind: PartKind::MainRotor, pivot_px: [3.12578, 11.16, 5.03359] },
    PartDef { name: "wing_fr", kind: PartKind::MainRotor, pivot_px: [12.87422, 11.16, 5.03359] },
    PartDef { name: "wing_br", kind: PartKind::MainRotor, pivot_px: [12.10859, 11.16, 11.93984] },
    PartDef { name: "wing_bl", kind: PartKind::MainRotor, pivot_px: [3.89141, 11.16, 11.93984] },
];

const AIR_SHEEP_AIRSHIP: AirshipParams = AirshipParams {
    max_speed: 0.55, max_vertical_speed: 0.28, accel: 0.035, vertical_accel: 0.025, turn_speed: 2.4, drag: 0.07,
};
static AIR_SHEEP_SEATS: [Seat; 2] = [
    seat(0.0, 0.25, -0.3),
    seat(0.0, 4.7, -0.3),
];

const GHAST_AIRSHIP: AirshipParams = AirshipParams {
    max_speed: 0.65, max_vertical_speed: 0.30, accel: 0.04, vertical_accel: 0.028, turn_speed: 2.2, drag: 0.06,
};
static HAPPIEST_GHAST_SEATS: [Seat; 5] = [
    Seat { pos: Vec3::new(0.0, 3.5, 0.94), turret: Some(0), weapons: &[W_AUTOCANNON_30MM, W_ROCKET, W_LOCK_FIM92], hide_rider: false },
    seat(-0.75, 3.5, 0.21),
    seat(0.75, 3.5, 0.21),
    seat(-0.75, 3.5, -0.79),
    seat(0.75, 3.5, -0.79),
];
static HAPPIEST_GHAST_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [-5.47764, 16.6945, 8.2378], pitch_px: [8.0, 18.10286, 7.99946],
    parent: None, muzzle_len: 2.0,
    pos: Vec3::new(0.0, 2.0, 0.0), barrel: Vec3::new(0.0, 0.0, 0.0),
    yaw_speed: 10.0, pitch_speed: 10.0, pitch_min: -80.0, pitch_max: 80.0, controller: 0,
}];

const KV16_PLANE: PlaneParams = PlaneParams {
    max_speed: 1.55, stall_speed: 0.40, thrust_accel: 0.055, air_drag: 0.028,
    gravity: 0.038, pitch_speed: 1.35, roll_speed: 1.4, yaw_speed: 1.25,
};
static KV16_SEATS: [Seat; 1] = [
    Seat { pos: Vec3::new(0.0, 0.2, -0.44), turret: None, weapons: &[W_HMG, W_BOMB_MK82], hide_rider: false },
];

const WHEELCHAIR_STEER: SteerParams = SteerParams { steer_rate: 0.25, full_steering_speed: 0.12, max_turn_degrees: 5.5, high_speed_loss: 0.2 };
const WHEELCHAIR_DRIVE: DriveParams = DriveParams {
    max_forward_speed: 0.32, max_reverse_speed: 0.16,
    forward_acceleration: 0.035, reverse_acceleration: 0.025,
    brake_deceleration: 0.08, coast_deceleration: 0.02,
};
static WHEELCHAIR_SEATS: [Seat; 1] = [seat(0.0, 0.35, 0.0)];

static MORTAR_SEATS: [Seat; 1] = [
    Seat { pos: Vec3::new(0.0, 0.4, -0.75), turret: None, weapons: &[W_MORTAR_SHELL], hide_rider: false },
];

static ANNIHILATOR_SEATS: [Seat; 1] = [
    Seat { pos: Vec3::new(0.0, 3.3, 1.5), turret: Some(0), weapons: &[W_ANNIHILATOR_CANNON], hide_rider: true },
];
static ANNIHILATOR_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 8.47461, 8.0], pitch_px: [8.0, 10.31605, 2.92723],
    parent: None, muzzle_len: 9.0,
    pos: Vec3::new(0.0, 0.453, 0.0), barrel: Vec3::new(0.0, 1.797, 4.95),
    yaw_speed: 1.2, pitch_speed: 1.2, pitch_min: -5.0, pitch_max: 45.0, controller: 0,
}];

static WAVEFORCE_SEATS: [Seat; 1] = [
    Seat { pos: Vec3::new(0.0, 1.2, -1.2), turret: Some(0), weapons: &[W_WAVEFORCE_BEAM], hide_rider: false },
];
static WAVEFORCE_TURRETS: [TurretDef; 1] = [TurretDef {
    yaw_part: Some("turret"), pitch_part: Some("barrel"),
    yaw_px: [8.0, 18.20147, 7.7034], pitch_px: [8.0, 20.31388, 7.83305],
    parent: None, muzzle_len: 2.2,
    pos: Vec3::new(0.0, 2.052, -0.06), barrel: Vec3::new(0.0, 0.427, -0.026),
    yaw_speed: 10.0, pitch_speed: 10.0, pitch_min: -30.0, pitch_max: 30.0, controller: 0,
}];

const TOM6_PLANE: PlaneParams = PlaneParams {
    max_speed: 1.15, stall_speed: 0.28, thrust_accel: 0.032, air_drag: 0.018,
    gravity: 0.025, pitch_speed: 1.3, roll_speed: 1.3, yaw_speed: 1.2,
};
static TOM6_SEATS: [Seat; 1] = [
    Seat { pos: Vec3::new(0.0, 0.6, -0.4), turret: None, weapons: &[W_BOMB_MK82], hide_rider: false },
];

static ASSEMBLING_TABLE_SEATS: [Seat; 1] = [seat(-0.4, 0.3, 0.2)];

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
    turrets: &'static [TurretDef],
) -> VehicleDef {
    VehicleDef {
        id,
        half_width: 1.25,
        half_length: 3.375,
        center_z: 0.563,
        height: 2.25,
        seats,
        turrets,
        parts: &SODAYO_PARTS,
        motor: Motor::Wheel,
        smoke: None,
        model: id,
        texture,
        engine_sound: "sbw:sodayo_pick_up_engine",
        world_scale: 2.74379,
        step_height: SODAYO_STEP,
        steer: SODAYO_STEER,
        drive: SODAYO_DRIVE,
    }
}

/// Tüm araç tanımları (istemci model ön-bake listesi için).
pub fn all_vehicles() -> &'static [VehicleDef] {
    &VEHICLES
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

/// Taret `i`'nin ekseni (gövde uzayı, ebeveyn yaw'ları uygulanmış) ve gövdeye göre toplam yaw'ı (derece).
/// `angles[i]` = [yaw (ebeveyne göre), pitch].
pub fn turret_frame(def: &VehicleDef, angles: &[[f32; 2]], i: usize) -> (Vec3, f32) {
    let turret = &def.turrets[i];
    let own = angles.get(i).map_or(0.0, |a| a[0]);
    match turret.parent {
        None => (turret.pos, own),
        Some(parent) => {
            let (pivot, yaw) = turret_frame(def, angles, parent);
            let rest = def.turrets[parent].pos;
            let offset = Vec3::new(turret.pos.x - rest.x, turret.pos.y - rest.y, turret.pos.z - rest.z);
            (pivot.add_vector(offset.rotate_y(-yaw.to_radians())), yaw + own)
        }
    }
}

/// Bu koltuğun silahı olan tareti (ilk eşleşen `controller`).
pub fn seat_turret(def: &VehicleDef, seat: usize) -> Option<usize> {
    def.turrets.iter().position(|t| t.controller == seat)
}

/// Araç zırh seviyesi: Taşıyıcı/hafif = Low, Hava savunma/ZMA/uçak/heli/obüs = Medium, Tank = High.
pub fn vehicle_armor_tier(id: &str) -> ArmorTier {
    match id {
        "sbw:t_90a" | "sbw:m_1a_2" | "sbw:ztz_99a" | "sbw:yx_100" | "sbw:prism_tank" => {
            ArmorTier::High
        }
        "sbw:lav_ad" | "sbw:hpj_11" | "sbw:bmp_2" | "sbw:bradley" | "sbw:lav_25" | "sbw:lav_150"
        | "sbw:ah_6" | "sbw:mi_28" | "sbw:a_10a" | "sbw:j_16" | "sbw:ac_130h" | "sbw:ju_87"
        | "sbw:kv_16" | "sbw:kirov" | "sbw:happiest_ghast" | "sbw:plz_05" | "sbw:fh_77bw"
        | "sbw:mk_42" | "sbw:mle_1934" | "sbw:bl_132" | "sbw:laser_tower"
        | "sbw:waveforce_tower" | "sbw:annihilator" => ArmorTier::Medium,
        _ => ArmorTier::Low,
    }
}
