//! Superb Warfare -> Horizon: 34 mermili silah + hello_gun, balistik, mekanikler, mermi/kutu, seviye/XP, takilar, durbun, HUD.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

#[allow(dead_code, unused_imports)]
mod engine;

pub mod world_bridge;
mod guns;
mod hud_draw;

use engine::ballistics::{
    Aabb, BallisticWorld, Bullet, DEFAULT_HEADSHOT, HitZone, Rng, StepResult, Vec3, first_solid_block,
};
use engine::ordnance::{
    OrdnanceEntity, OrdnanceKind, OrdnanceParams, OrdnanceStep, TargetLockState, block_blast_radius,
    explosion_damage_at,
};
use engine::progression::{Attachments, GunProgression};
use engine::proto::{
    self, BlastMsg, CH_BLAST, CH_LOCK, CH_META, CH_ORDNANCE, CH_TRACER, EXTRA_ITER_FINISH,
    EXTRA_ITER_LOAD, EXTRA_SILENCED, FLAG_BOLT, FLAG_OVERHEAT, FLAG_RELOAD_EMPTY, Input, LockMsg,
    MetaMsg, ORDNANCE_FLAG_SMOKING, OrdnanceSnap, State, TRACER_FIRST, TRACER_SELF, TRACER_SPECIAL, TracerMsg,
    decode_ordnance_batch, encode_ordnance_batch,
};
use engine::recoil::{Pose, RecoilCamera};
use engine::spread::{SpreadInputs, apply_calibrated_spread, effective_spread_deg, fire_spread_frame};
use engine::viewmodel::ViewModelState;
use engine::{FireMode, GunData, GunState, Persisted};
use guns::{GunDef, gun_table};
use world_bridge::{self as wb, HitKind};

use horizon_client::mod_api::{
    CameraShakeEvent, ComponentTypesEvent, Corner, Flow, FrameEvent, GuiLayerPostEvent, GuiLayerPreEvent,
    Hand, Hooks, Host, HudEvent, InteractionKeyEvent, InventoryTickEvent, ItemBarEvent,
    ItemModelPropertyEvent, ItemStack, KeyEvent, LevelTickPostEvent, MovementInputEvent, NativeZoom,
    NetFromClientEvent, NetFromServerEvent, ParticleOptions, ParticleType, PlayerLoggedInEvent, PlayerTickEvent, RenderHandEvent,
    RenderHandPoseEvent, Tag, Text, TickEvent, TooltipEvent, UseItemEvent, UseItemOnEvent, WheelEvent,
    WorldPrimitivesEvent, ZoomEvent,
};

const COMPONENT: &str = "sbw:gun_state";
const COMPONENT_BOX: &str = "sbw:ammo_box";
const CH_HIT: &str = "sbw:hit";
const CH_SOUND: &str = "sbw:sound";

const SND_FIRE: &str = "minecraft:entity.firework_rocket.blast";
const SND_DRY: &str = "minecraft:block.dispenser.fail";
const SND_RELOAD_START: &str = "minecraft:item.crossbow.loading_start";
const SND_RELOAD_END: &str = "minecraft:item.crossbow.loading_end";
const SND_HIT: &str = "minecraft:entity.arrow.hit_player";
const SND_KILL: &str = "minecraft:entity.experience_orb.pickup";

const MAX_FLIGHTS: usize = 1024;
const MAX_ORDNANCES: usize = 64;
const GRENADE_COOLDOWN_TICKS: u64 = 12;
const GRENADE_CHARGE_TICKS: u64 = 24;
const BOW_DRAW_TICKS: u64 = 20;
const CH_GRENADE_INPUT: &str = "sbw:grenade_input";

#[derive(Clone, Copy, PartialEq, Eq)]
enum GrenadeInput {
    Start,
    Release,
    Cancel,
}

impl GrenadeInput {
    fn encode(self) -> [u8; 1] {
        [match self {
            Self::Start => 0,
            Self::Release => 1,
            Self::Cancel => 2,
        }]
    }

    fn decode(data: &[u8]) -> Option<Self> {
        match data {
            [0] => Some(Self::Start),
            [1] => Some(Self::Release),
            [2] => Some(Self::Cancel),
            _ => None,
        }
    }
}

struct GrenadeCharge {
    kind: OrdnanceKind,
    slot: i32,
    dimension: String,
    started: u64,
}
const QUERY_PAD: f64 = 1.5;
const MAX_TRACERS_PER_PLAYER_TICK: u8 = 12;
const MAX_CLIENT_TRACERS: usize = 128;
const MAX_CLIENT_FLASHES: usize = 32;
const TRACER_TTL_SECS: f32 = 0.09;
const FLASH_TTL_SECS: f32 = 0.045;

static SERVER_TICKS: AtomicU64 = AtomicU64::new(0);

const AMMO_KINDS: [(&str, &str, &str, u32); 5] = [
    ("@HandgunAmmo", "sbw:handgun_ammo", "handgun", 30),
    ("@RifleAmmo", "sbw:rifle_ammo", "rifle", 30),
    ("@ShotgunAmmo", "sbw:shotgun_ammo", "shotgun", 16),
    ("@SniperAmmo", "sbw:sniper_ammo", "sniper", 10),
    ("@HeavyAmmo", "sbw:heavy_ammo", "heavy", 20),
];

#[derive(Clone, Copy)]
enum AmmoLookup {
    Boxed { item: &'static str, key: &'static str },
    Direct { item: &'static str, per_item: u32 },
}

fn ammo_lookup_for(ammo_type: &str) -> Option<AmmoLookup> {
    if let Some((_, item, key, _)) = AMMO_KINDS.iter().find(|(at, _, _, _)| *at == ammo_type) {
        return Some(AmmoLookup::Boxed { item, key });
    }
    match ammo_type {
        "superbwarfare:rpg_rocket_tbg" => Some(AmmoLookup::Direct { item: "sbw:rpg_rocket_tbg", per_item: 1 }),
        "superbwarfare:rpg_rocket_standard" => {
            Some(AmmoLookup::Direct { item: "sbw:rpg_rocket_standard", per_item: 1 })
        }
        "superbwarfare:grenade_40mm" => Some(AmmoLookup::Direct { item: "sbw:grenade_40mm", per_item: 1 }),
        "superbwarfare:javelin_missile" => Some(AmmoLookup::Direct { item: "sbw:javelin_missile", per_item: 1 }),
        "superbwarfare:medium_anti_air_missile" => {
            Some(AmmoLookup::Direct { item: "sbw:medium_anti_air_missile", per_item: 1 })
        }
        "100 minecraft:nether_star" => Some(AmmoLookup::Direct { item: "minecraft:nether_star", per_item: 100 }),
        "minecraft:arrow" => Some(AmmoLookup::Direct { item: "minecraft:arrow", per_item: 1 }),
        "superbwarfare:taser_electrode" => Some(AmmoLookup::Direct { item: "sbw:taser_electrode", per_item: 1 }),
        _ => None,
    }
}

fn grenade_kind_for(item: &str) -> Option<OrdnanceKind> {
    match item {
        "sbw:hand_grenade" => Some(OrdnanceKind::HandGrenade),
        "sbw:rgo_grenade" => Some(OrdnanceKind::RgoGrenade),
        "sbw:m18_smoke_grenade" => Some(OrdnanceKind::SmokeGrenade),
        _ => None,
    }
}

fn read_box_counts(host: &dyn Host, stack: &ItemStack) -> [u32; 5] {
    let mut out = [0u32; 5];
    if let Ok(Some(tag)) = host.component(stack, COMPONENT_BOX) {
        for (i, (_, _, key, _)) in AMMO_KINDS.iter().enumerate() {
            if let Some(v) = tag.get(key).and_then(tag_int) {
                out[i] = v.max(0) as u32;
            }
        }
    }
    out
}

fn write_box_counts(host: &dyn Host, stack: &mut ItemStack, counts: [u32; 5]) -> bool {
    let value = Tag::compound([
        ("handgun", Tag::Int(counts[0] as i32)),
        ("rifle", Tag::Int(counts[1] as i32)),
        ("shotgun", Tag::Int(counts[2] as i32)),
        ("sniper", Tag::Int(counts[3] as i32)),
        ("heavy", Tag::Int(counts[4] as i32)),
    ]);
    host.set_component(stack, COMPONENT_BOX, value).is_ok()
}

fn all_inv_slots() -> impl Iterator<Item = i32> {
    (0..36).chain(std::iter::once(-106))
}

fn count_reserve(host: &mut dyn Host, ammo_item: &str, box_key: &str) -> u32 {
    let mut total = host.count_items(ammo_item);
    let idx = AMMO_KINDS.iter().position(|(_, _, k, _)| *k == box_key);
    if let Some(ki) = idx {
        for slot in all_inv_slots() {
            let Some(st) = host.carried_stack(slot).map(|s| s.clone()) else { continue };
            if &*st.item == "sbw:ammo_box" {
                total = total.saturating_add(read_box_counts(host, &st)[ki]);
            }
        }
    }
    total
}

fn consume_reserve(host: &mut dyn Host, ammo_item: &str, box_key: &str, need: u32) -> u32 {
    if need == 0 {
        return 0;
    }
    let mut got = host.take_items(ammo_item, need);
    if got >= need {
        return got;
    }
    let Some(ki) = AMMO_KINDS.iter().position(|(_, _, k, _)| *k == box_key) else {
        return got;
    };
    for slot in all_inv_slots() {
        if got >= need {
            break;
        }
        let Some(mut st) = host.carried_stack(slot).map(|s| s.clone()) else { continue };
        if &*st.item != "sbw:ammo_box" {
            continue;
        }
        let mut counts = read_box_counts(host, &st);
        if counts[ki] == 0 {
            continue;
        }
        let take = (need - got).min(counts[ki]);
        counts[ki] -= take;
        got += take;
        if write_box_counts(host, &mut st, counts)
            && let Some(slot_st) = host.carried_stack(slot)
        {
            *slot_st = st;
        }
    }
    got
}

fn count_reserve_for(host: &mut dyn Host, lookup: AmmoLookup) -> u32 {
    match lookup {
        AmmoLookup::Boxed { item, key } => count_reserve(host, item, key),
        AmmoLookup::Direct { item, per_item } => host.count_items(item).saturating_mul(per_item),
    }
}

fn consume_reserve_for(host: &mut dyn Host, lookup: AmmoLookup, need: u32) -> u32 {
    if need == 0 {
        return 0;
    }
    match lookup {
        AmmoLookup::Boxed { item, key } => consume_reserve(host, item, key, need),
        AmmoLookup::Direct { item, per_item } => {
            if per_item <= 1 {
                host.take_items(item, need)
            } else {
                let want_items = need.div_ceil(per_item);
                let taken = host.take_items(item, want_items);
                taken.saturating_mul(per_item).min(need)
            }
        }
    }
}

fn mode_id(m: FireMode) -> i32 {
    match m {
        FireMode::Semi => 0,
        FireMode::Burst => 1,
        FireMode::Auto => 2,
    }
}
fn mode_from(id: i64) -> FireMode {
    match id {
        1 => FireMode::Burst,
        2 => FireMode::Auto,
        _ => FireMode::Semi,
    }
}
fn tag_int(tag: &Tag) -> Option<i64> {
    match tag {
        Tag::Byte(v) => Some(i64::from(*v)),
        Tag::Short(v) => Some(i64::from(*v)),
        Tag::Int(v) => Some(i64::from(*v)),
        Tag::Long(v) => Some(*v),
        _ => None,
    }
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}
fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}
fn view_vector(yaw: f32, pitch: f32) -> Vec3 {
    let (y, p) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    Vec3::new(-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos())
}
fn camera_basis(yaw: f32, pitch: f32) -> (Vec3, Vec3, Vec3) {
    let yr = f64::from(yaw).to_radians();
    let pr = f64::from(pitch).to_radians();
    let fwd = Vec3::new(-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos());
    let right = Vec3::new(-yr.cos(), 0.0, -yr.sin());
    let up = right.cross(fwd);
    (fwd, right, up)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SavedState {
    persisted: Persisted,
    mode_idx: usize,
    prog: GunProgression,
    att: Attachments,
}

struct Tracked {
    gun_idx: usize,
    gun: GunState,
    prog: GunProgression,
    att: Attachments,
    last_tick: u64,
    slot: i32,
    last_saved: SavedState,
    last_sent: Option<(u32, u32, bool, i32, usize, u8, bool, bool)>,
    last_meta_sent: Option<(GunProgression, Attachments)>,
    fire_spread: f64,
    rng: Rng,
    last_pos: Option<[f64; 3]>,
    aiming: bool,
    bow_draw_started: Option<u64>,
    zoom_time: f64,
    lock: TargetLockState,
    last_lock_sent: bool,
}

struct ServerOrdnance {
    dimension: String,
    owner: u128,
    ent: OrdnanceEntity,
    last_target_pos: Option<[f64; 3]>,
    /// Tel güdümlü (TOW): hedef noktası her tick sahibin nişancı koltuğundaki bakışından gelir.
    wire: bool,
}

/// Silahlı pikap taretinin sunucu durumu (tek oyunculu; sbw_world::VehicleFeed beslemesiyle sürülür).
struct TurretWeapon {
    hmg_acc: f64,
    was_fire: bool,
    tow_ready_at: u64,
    rocket_tubes: u8,
    rocket_next: u64,
    rocket_reload_until: u64,
    rng: Rng,
    /// Taretin son atıcısı (API oyuncu UUID'si); TOW tel güdümü bununla eşleşir.
    owner: u128,
}

const ROCKET_TUBES: u8 = 12;
const ROCKET_INTERVAL_TICKS: u64 = 6;
const ROCKET_RELOAD_TICKS: u64 = 100;
const TOW_RELOAD_TICKS: u64 = 150;

struct Flight {
    dimension: String,
    owner: u128,
    bullet: Bullet,
    first_segment: bool,
    hit_kind: HitKind,
    special: bool,
}

struct TracerSegment {
    owner: u128,
    from: [f64; 3],
    to: [f64; 3],
    first: bool,
    special: bool,
}

#[derive(Clone, Copy)]
struct Shooter {
    entity_id: u64,
    feet: [f64; 3],
}

#[derive(Default)]
struct ClientCam {
    cam: RecoilCamera,
    gun_idx: usize,
    active: bool,
}

#[derive(Clone, Copy)]
struct ClientTracer {
    from: [f64; 3],
    to: [f64; 3],
    first: bool,
    is_self: bool,
    special: bool,
    age: f32,
    ttl: f32,
}

#[derive(Clone, Copy)]
struct WorldFlash {
    pos: [f64; 3],
    age: f32,
    ttl: f32,
    seed: u32,
}

#[derive(Default)]
struct ClientVisuals {
    bow_draw_started: Option<Instant>,
    vm: ViewModelState,
    gun_idx: Option<usize>,
    zoom_target: Option<f32>,
    meta: MetaMsg,
    silenced: bool,
    fire_spread_hud: f64,
    att_menu_open: bool,
    att_cursor: u8,
    tracers: Vec<ClientTracer>,
    flashes: Vec<WorldFlash>,
    ordnance: Vec<OrdnanceSnap>,
    lock_msg: LockMsg,
    lock_pulse_t: f32,
}

struct Mod {
    guns_def: Vec<GunDef>,
    guns: Mutex<HashMap<u128, Tracked>>,
    pending: Mutex<HashMap<u128, Vec<Input>>>,
    pending_xp: Mutex<HashMap<u128, u32>>,
    selected_slots: Mutex<HashMap<u128, i32>>,
    flights: Mutex<Vec<Flight>>,
    ordnances: Mutex<Vec<ServerOrdnance>>,
    ord_queries: Mutex<HashMap<String, HashSet<u64>>>,
    lock_queries: Mutex<HashMap<u128, (String, u64)>>,
    ord_nonempty_dims: Mutex<HashSet<String>>,
    grenade_cooldowns: Mutex<HashMap<u128, u64>>,
    grenade_inputs: Mutex<HashMap<u128, Vec<(GrenadeInput, u64)>>>,
    grenade_charges: Mutex<HashMap<u128, GrenadeCharge>>,
    client_grenade: Mutex<Option<(OrdnanceKind, Instant)>>,
    next_ord_id: AtomicU32,
    shooters: Mutex<HashMap<u128, Shooter>>,
    turret: Mutex<TurretWeapon>,
    queries: Mutex<HashMap<String, HashSet<u64>>>,
    trigger_down: Mutex<bool>,
    aim_down: Mutex<bool>,
    hud: Mutex<Option<State>>,
    cam: Mutex<ClientCam>,
    hit_marker: Mutex<Option<(Instant, bool, bool)>>,
    visuals: Mutex<ClientVisuals>,
}

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Mod {
        guns_def: gun_table(),
        guns: Mutex::new(HashMap::new()),
        pending: Mutex::new(HashMap::new()),
        pending_xp: Mutex::new(HashMap::new()),
        selected_slots: Mutex::new(HashMap::new()),
        flights: Mutex::new(Vec::new()),
        ordnances: Mutex::new(Vec::new()),
        ord_queries: Mutex::new(HashMap::new()),
        lock_queries: Mutex::new(HashMap::new()),
        ord_nonempty_dims: Mutex::new(HashSet::new()),
        grenade_cooldowns: Mutex::new(HashMap::new()),
        grenade_inputs: Mutex::new(HashMap::new()),
        grenade_charges: Mutex::new(HashMap::new()),
        client_grenade: Mutex::new(None),
        next_ord_id: AtomicU32::new(1),
        shooters: Mutex::new(HashMap::new()),
        turret: Mutex::new(TurretWeapon {
            hmg_acc: 1.0,
            was_fire: false,
            tow_ready_at: 0,
            rocket_tubes: ROCKET_TUBES,
            rocket_next: 0,
            rocket_reload_until: 0,
            rng: Rng::new(0x7A57_0B0A),
            owner: 0,
        }),
        queries: Mutex::new(HashMap::new()),
        trigger_down: Mutex::new(false),
        aim_down: Mutex::new(false),
        hud: Mutex::new(None),
        cam: Mutex::new(ClientCam::default()),
        hit_marker: Mutex::new(None),
        visuals: Mutex::new(ClientVisuals::default()),
    })
}

fn query_id(owner: u128, dimension: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    owner.hash(&mut h);
    dimension.hash(&mut h);
    h.finish() | (1 << 63)
}

fn lock_query_id(owner: u128, dimension: &str) -> u64 {
    (query_id(owner, dimension) & !(1u64 << 63)) | (1u64 << 62)
}

fn ord_query_id(ord_id: u32) -> u64 {
    (1u64 << 61) | u64::from(ord_id)
}

fn ord_target_query_id(ord_id: u32) -> u64 {
    (1u64 << 60) | u64::from(ord_id)
}

struct ServerWorld<'a> {
    host: &'a dyn Host,
    dimension: &'a str,
    owner_player: u128,
    shooters: &'a HashMap<u64, [f64; 3]>,
    eyes: std::cell::RefCell<HashMap<u64, f64>>,
}

impl BallisticWorld for ServerWorld<'_> {
    fn entities_near(&self, aabb: &Aabb) -> Vec<(u64, Aabb)> {
        let list = wb::entities_in(self.dimension, arr(aabb.min), arr(aabb.max));
        let mut eyes = self.eyes.borrow_mut();
        // Taretin bağlı olduğu araç kendi mermisini/füzesini yutmasın.
        let own_vehicle = wb::feed_vehicle();
        list.into_iter()
            .filter(|e| e.player != Some(self.owner_player) && (own_vehicle == 0 || e.entity_id != own_vehicle))
            .map(|e| {
                let id = u64::from(e.entity_id);
                eyes.insert(id, e.eye_y);
                (id, Aabb::new(v3(e.min), v3(e.max)))
            })
            .collect()
    }
    fn block_solid(&self, x: i32, y: i32, z: i32) -> bool {
        !self.host.block_collision([x, y, z]).is_empty()
    }
    fn eye_y(&self, id: u64) -> Option<f64> {
        self.eyes.borrow().get(&id).copied()
    }
    fn in_liquid(&self, x: f64, y: f64, z: f64) -> bool {
        let name = self.host.block([x.floor() as i32, y.floor() as i32, z.floor() as i32]);
        name == "minecraft:water" || name == "minecraft:lava"
    }
    fn owner_pos(&self, owner: u64) -> Option<Vec3> {
        self.shooters.get(&owner).map(|p| v3(*p))
    }
}

enum Impact {
    Entity { entity_id: u32, normal: f32, absolute: f32, headshot: bool, owner: u128, from: [f64; 3], point: [f64; 3], kind: HitKind },
    Block { point: [f64; 3] },
}

fn read_gun_state(host: &dyn Host, stack: &ItemStack, base: &GunData) -> SavedState {
    let mut att = Attachments::default();
    let mut prog = GunProgression::default();
    let mut ammo_raw: Option<i64> = None;
    let mut mode = base.default_fire_mode;
    let mut midx = 0usize;
    if let Ok(Some(tag)) = host.component(stack, COMPONENT) {
        ammo_raw = tag.get("ammo").and_then(tag_int);
        if let Some(m) = tag.get("mode").and_then(tag_int) {
            mode = mode_from(m);
        }
        if let Some(i) = tag.get("mode_idx").and_then(tag_int) {
            midx = i.max(0) as usize;
        }
        if let Some(lv) = tag.get("level").and_then(tag_int) {
            prog.level = (lv.clamp(1, 100)) as u16;
        }
        if let Some(xp) = tag.get("xp").and_then(tag_int) {
            prog.xp = xp.max(0) as u32;
        }
        att = Attachments::from_array([
            tag.get("att_scope").and_then(tag_int).unwrap_or(0).max(0) as u8,
            tag.get("att_barrel").and_then(tag_int).unwrap_or(0).max(0) as u8,
            tag.get("att_mag").and_then(tag_int).unwrap_or(0).max(0) as u8,
            tag.get("att_stock").and_then(tag_int).unwrap_or(0).max(0) as u8,
            tag.get("att_grip").and_then(tag_int).unwrap_or(0).max(0) as u8,
        ]);
    }
    let mods = att.compute(base);
    let max_cap = mods.capacity.max(1);
    let ammo = ammo_raw
        .map(|a| a.clamp(0, i64::from(max_cap)) as u32)
        .unwrap_or(max_cap);
    SavedState {
        persisted: Persisted { ammo, mode },
        mode_idx: midx,
        prog,
        att,
    }
}

fn write_gun_state(host: &dyn Host, stack: &mut ItemStack, s: SavedState) -> bool {
    let value = Tag::compound([
        ("ammo", Tag::Int(s.persisted.ammo as i32)),
        ("mode", Tag::Int(mode_id(s.persisted.mode))),
        ("mode_idx", Tag::Int(s.mode_idx as i32)),
        ("level", Tag::Int(i32::from(s.prog.level))),
        ("xp", Tag::Int(s.prog.xp as i32)),
        ("att_scope", Tag::Int(i32::from(s.att.scope))),
        ("att_barrel", Tag::Int(i32::from(s.att.barrel))),
        ("att_mag", Tag::Int(i32::from(s.att.magazine))),
        ("att_stock", Tag::Int(i32::from(s.att.stock))),
        ("att_grip", Tag::Int(i32::from(s.att.grip))),
    ]);
    host.set_component(stack, COMPONENT, value).is_ok()
}

impl Mod {
    fn gun_index(&self, item: &str) -> Option<usize> {
        self.guns_def.iter().position(|g| g.item == item)
    }

    fn held_gun(&self, host: &dyn Host) -> Option<usize> {
        host.held().and_then(|(id, _, _)| self.gun_index(&id))
    }

    fn held_grenade(host: &dyn Host) -> Option<OrdnanceKind> {
        host.held().and_then(|(id, _, _)| grenade_kind_for(&id))
    }

    fn server_step(&self, host: &mut dyn Host, slot: i32) {
        let Some(player) = host.acting_player() else { return };
        let uuid = player.uuid;
        let Some(mut stack) = host.carried_stack(slot).map(|s| s.clone()) else { return };
        let Some(gun_idx) = self.gun_index(&stack.item) else { return };
        let def = &self.guns_def[gun_idx];
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let saved = read_gun_state(host, &stack, &def.data);
        let inputs: Vec<Input> = self.pending.lock().unwrap().remove(&uuid).unwrap_or_default();
        let gained_xp = self.pending_xp.lock().unwrap().remove(&uuid).unwrap_or(0);

        let me = u32::try_from(player.entity_id).ok().filter(|id| *id != 0).and_then(|id| host.entity(id));
        let on_ground = me.and_then(|e| host.entity_on_ground(e)).unwrap_or(true);
        let crouching = host.sneaking();
        self.shooters.lock().unwrap().insert(
            uuid,
            Shooter {
                entity_id: if player.entity_id > 0 { player.entity_id as u64 } else { u64::MAX },
                feet: player.position,
            },
        );

        let mut guns = self.guns.lock().unwrap();
        let stale = guns.get(&uuid).is_none_or(|t| {
            t.last_tick + 3 < now
                || t.slot != slot
                || t.gun_idx != gun_idx
                || t.last_saved != saved
        });
        if stale {
            let seed = (uuid as u64) ^ ((uuid >> 64) as u64) ^ now.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut gun = GunState::restore(def.data.clone(), saved.persisted);
            let mods = saved.att.compute(&def.data);
            gun.apply_attachment_mods(&def.data, &mods);
            gun.set_ammo_clamped(saved.persisted.ammo);
            gun.set_mode_idx(saved.mode_idx);
            guns.insert(
                uuid,
                Tracked {
                    gun_idx,
                    gun,
                    prog: saved.prog,
                    att: saved.att,
                    last_tick: now,
                    slot,
                    last_saved: saved,
                    last_sent: None,
                    last_meta_sent: None,
                    fire_spread: 0.0,
                    rng: Rng::new(seed),
                    last_pos: None,
                    aiming: false,
                    bow_draw_started: None,
                    zoom_time: 0.0,
                    lock: TargetLockState::default(),
                    last_lock_sent: false,
                },
            );
        }
        let mut t = guns.remove(&uuid).expect("az once eklendi");
        drop(guns);
        t.last_tick = now;

        if gained_xp > 0 {
            let lv_up = t.prog.add_xp(gained_xp);
            if lv_up > 0 {
                let _ = host.action_bar(uuid, Text::literal(format!("[sbw] Silah Seviye {} oldu!", t.prog.level)));
            }
        }

        let active_ammo_type = t.gun.active_params().ammo_type.to_owned();
        let ammo_lookup = ammo_lookup_for(&active_ammo_type);
        let unlimited = player.game_mode == 1
            || def.data.max_energy > 0
            || host.count_items("sbw:creative_ammo_box") > 0
            || ammo_lookup.is_none();
        let reserve_before = if unlimited {
            u32::MAX
        } else if let Some(lk) = ammo_lookup {
            count_reserve_for(host, lk)
        } else {
            u32::MAX
        };

        let mut manual_reload = false;
        let mut att_changed = false;
        let is_bow = def.id == "bocek";
        let is_taser = def.id == "taser";
        let mut bow_power = None;
        for input in inputs {
            match input {
                Input::TriggerDown if !is_bow => t.gun.pull_trigger(),
                Input::TriggerUp if !is_bow => t.gun.release_trigger(),
                Input::BowDraw if is_bow && reserve_before > 0 => {
                    t.bow_draw_started.get_or_insert(now);
                }
                Input::BowRelease if is_bow => {
                    if let Some(started) = t.bow_draw_started.take() {
                        let held = now.saturating_sub(started).min(BOW_DRAW_TICKS);
                        if held >= 3 && reserve_before > 0 {
                            let fraction = held as f64 / BOW_DRAW_TICKS as f64;
                            bow_power = Some((fraction * fraction + 2.0 * fraction) / 3.0);
                            t.gun.pull_trigger();
                        }
                    }
                }
                Input::BowCancel if is_bow => {
                    t.bow_draw_started = None;
                    bow_power = None;
                    t.gun.release_trigger();
                }
                Input::BowDraw | Input::BowRelease | Input::BowCancel | Input::TriggerDown | Input::TriggerUp => {}
                Input::Reload => {
                    manual_reload |= if unlimited {
                        t.gun.start_reload()
                    } else {
                        t.gun.start_reload_checked(reserve_before)
                    };
                }
                Input::CycleMode => {
                    t.gun.cycle_mode();
                }
                Input::AimDown => t.aiming = true,
                Input::AimUp => t.aiming = false,
                Input::CycleAttachment(att_slot) => {
                    let sup = &def.supported_att[(att_slot as usize).min(4)];
                    if t.att.cycle_slot_supported(att_slot, sup) {
                        let mods = t.att.compute(&def.data);
                        t.gun.apply_attachment_mods(&def.data, &mods);
                        att_changed = true;
                    }
                }
            }
        }
        let pos = player.position;
        let eye = me
            .and_then(|e| host.entity_eye_position(e))
            .map(v3)
            .unwrap_or_else(|| Vec3::new(pos[0], pos[1] + 1.62, pos[2]));
        let look = me
            .and_then(|e| host.entity_view_vector(e))
            .map(v3)
            .unwrap_or_else(|| view_vector(player.yaw, player.pitch));

        let mut lock_msg_to_send: Option<LockMsg> = None;
        if def.data.seek_time > 0 {
            let seeking = t.aiming && !t.gun.is_reloading();
            if seeking {
                let lqid = lock_query_id(uuid, &player.dimension);
                let sr = def.data.seek_range.clamp(16.0, 400.0);
                if wb::set_query_around(lqid, &player.dimension, arr(eye), sr) {
                    let mut lq = self.lock_queries.lock().unwrap();
                    if let Some((old_dim, old_id)) = lq.insert(uuid, (player.dimension.clone(), lqid))
                        && (old_dim != player.dimension || old_id != lqid)
                    {
                        wb::remove_query(old_id);
                    }
                }
                let cands: Vec<(u32, Vec3, [f32; 3])> = wb::snapshot(&player.dimension)
                    .map(|snap| {
                        snap.entities
                            .into_iter()
                            .filter(|e| e.player != Some(uuid))
                            .filter(|e| match def.item.as_str() {
                                "sbw:javelin" => !e.can_fly,
                                "sbw:igla_9k38" => e.can_fly,
                                _ => true,
                            })
                            .map(|e| {
                                let center = Vec3::new(
                                    (e.min[0] + e.max[0]) * 0.5,
                                    (e.min[1] + e.max[1]) * 0.5,
                                    (e.min[2] + e.max[2]) * 0.5,
                                );
                                let half = [
                                    ((e.max[0] - e.min[0]) * 0.5) as f32,
                                    ((e.max[1] - e.min[1]) * 0.5) as f32,
                                    ((e.max[2] - e.min[2]) * 0.5) as f32,
                                ];
                                (e.entity_id, center, half)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let (lstate, _lprog, tone_tick) = t.lock.update(
                    true,
                    def.data.seek_time,
                    def.data.seek_angle,
                    def.data.seek_range,
                    eye,
                    look,
                    &cands,
                );
                if tone_tick
                    && let Some(snd) = def.sounds.as_ref().and_then(|s| {
                        if lstate == 2 {
                            s.locked.as_deref()
                        } else {
                            s.locking.as_deref()
                        }
                    })
                {
                    let _ = host.play_sound(snd, arr(eye), 7, 0.85, 1.0);
                }
            } else {
                self.clear_player_lock_query(uuid);
                t.lock.reset();
            }
            if t.lock.state > 0 || t.last_lock_sent {
                t.last_lock_sent = t.lock.state > 0;
                lock_msg_to_send = Some(LockMsg {
                    state: t.lock.state,
                    progress: t.lock.progress,
                    has_target: t.lock.target_id.is_some(),
                    target_pos: t.lock.target_pos,
                    target_half: t.lock.target_half,
                });
            }
        } else if t.last_lock_sent {
            self.clear_player_lock_query(uuid);
            t.lock.reset();
            t.last_lock_sent = false;
            lock_msg_to_send = Some(LockMsg::default());
        }

        let guided = def.ordnance_kind(Some(t.gun.active_params().projectile)).is_some_and(OrdnanceKind::is_guided);
        let locked_target = if guided && t.lock.state == 2 {
            t.lock.target_id.map(|id| (id, t.lock.target_pos))
        } else {
            None
        };
        if guided && locked_target.is_none() {
            t.gun.release_trigger();
        }

        let ammo_before = t.gun.ammo();
        let out = t.gun.tick_survival(reserve_before, |need| {
            if unlimited {
                need
            } else if let Some(lk) = ammo_lookup {
                consume_reserve_for(host, lk, need)
            } else {
                need
            }
        });
        if is_bow {
            t.gun.release_trigger();
        }
        let reserve_after = if unlimited {
            u32::MAX
        } else if let Some(lk) = ammo_lookup {
            count_reserve_for(host, lk)
        } else {
            u32::MAX
        };
        let reload_started = manual_reload || out.reload_started;
        let reload_empty = (manual_reload && ammo_before == 0) || out.reload_started;
        if t.gun.is_reloading() || reload_started {
            t.aiming = false;
        }
        t.zoom_time = if t.aiming && !t.gun.is_reloading() {
            (t.zoom_time + 0.45).min(1.0)
        } else {
            (t.zoom_time - 0.40).max(0.0)
        };

        let (moving, sprinting) = match t.last_pos {
            Some(p) => {
                let h = ((pos[0] - p[0]).powi(2) + (pos[2] - p[2]).powi(2)).sqrt();
                (h > 0.05, h > 0.25)
            }
            None => (false, false),
        };
        t.last_pos = Some(pos);
        let inputs_now = SpreadInputs {
            moving,
            sprinting,
            crouching,
            on_ground,
            zoom_time: t.zoom_time,
            fire_spread: t.fire_spread,
            shotgun: def.data.is_shotgun(),
            ..Default::default()
        };
        for _ in 0..3 {
            t.fire_spread = fire_spread_frame(t.fire_spread, out.shot.is_some(), 1.25 / 3.0);
        }
        let silenced = t.att.barrel == 1;
        let mut fired_info: Option<([f64; 3], u8, f32, bool)> = None;
        let mut fired_guided = false;
        if let Some(shot) = out.shot {
            let data = t.gun.data().clone();
            let active_proj = t.gun.active_params().projectile.to_owned();
            let owner_eid = if player.entity_id > 0 { player.entity_id as u64 } else { u64::MAX };
            if let Some(ord_kind) = def.ordnance_kind(Some(&active_proj)) {
                let mut params = OrdnanceParams::for_gun(ord_kind, &data, &shot);
                if ord_kind == OrdnanceKind::JavelinMissile {
                    params.top_attack = t.gun.active_params().label == "TOP";
                }
                let locked_tid = if ord_kind.is_guided() && t.lock.state == 2 {
                    t.lock.target_id
                } else {
                    None
                };
                let last_tpos = locked_tid.map(|_| t.lock.target_pos);
                let dir = if locked_tid.is_some() {
                    look
                } else {
                    let spread_deg = effective_spread_deg(shot.spread, data.zoom_spread_rate, &inputs_now);
                    apply_calibrated_spread(look, spread_deg, &mut t.rng)
                };
                let oid = self.next_ord_id.fetch_add(1, Ordering::Relaxed);
                let ent = OrdnanceEntity::spawn(
                    oid,
                    ord_kind,
                    eye + look * 0.5,
                    dir,
                    Vec3::ZERO,
                    params,
                    owner_eid,
                    locked_tid,
                );
                let mut ords = self.ordnances.lock().unwrap();
                if ords.len() >= MAX_ORDNANCES {
                    ords.remove(0);
                }
                ords.push(ServerOrdnance {
                    dimension: player.dimension.clone(),
                    owner: uuid,
                    ent,
                    last_target_pos: last_tpos,
                    wire: false,
                });
                Self::refresh_ord_queries_locked(&ords, &self.ord_queries, &player.dimension);
                fired_guided = ord_kind.is_guided();
            } else {
                let mut flights = self.flights.lock().unwrap();
                for _ in 0..shot.pellets {
                    let spread_deg = effective_spread_deg(shot.spread, data.zoom_spread_rate, &inputs_now);
                    let dir = apply_calibrated_spread(look, spread_deg, &mut t.rng);
                    let mut bullet = Bullet::from_gun(&data, eye, dir, owner_eid);
                    let speed = shot.velocity * bow_power.unwrap_or(1.0);
                    bullet.vel = dir.normalize() * speed;
                    bullet.velocity = speed;
                    bullet.damage = shot.damage * bow_power.unwrap_or(1.0);
                    bullet.headshot_mult = if is_taser { 1.0 } else { shot.headshot };
                    bullet.bypass_armor = shot.bypasses_armor;
                    if is_taser {
                        bullet.max_age = 4;
                        bullet.legshot_mult = 1.0;
                    } else if is_bow {
                        bullet.gravity = 0.05;
                    }
                    if flights.len() >= MAX_FLIGHTS {
                        flights.remove(0);
                    }
                    flights.push(Flight {
                        dimension: player.dimension.clone(),
                        owner: uuid,
                        bullet,
                        first_segment: true,
                        hit_kind: if is_taser { HitKind::Shock } else { HitKind::Bullet },
                        special: is_bow || is_taser,
                    });
                }
                Self::refresh_queries_locked(&flights, &self.queries, &player.dimension);
            }
            fired_info = Some((arr(eye), shot.sound_key_idx, shot.sound_radius as f32, silenced));
        }

        let now_saved = SavedState {
            persisted: t.gun.persisted(),
            mode_idx: t.gun.mode_idx(),
            prog: t.prog,
            att: t.att,
        };
        if now_saved != t.last_saved
            && write_gun_state(host, &mut stack, now_saved)
            && let Some(slot_stack) = host.carried_stack(slot)
        {
            *slot_stack = stack;
            t.last_saved = now_saved;
        }

        let mut flags = 0u8;
        let mut extra = 0u8;
        let mut pitch = 0.0f32;
        let mut yaw = 0.0f32;
        let mut sound_key = t.gun.active_params().sound_key_idx;
        if let Some(shot) = out.shot {
            flags |= proto::FLAG_FIRED;
            pitch = shot.recoil.pitch;
            yaw = shot.recoil.yaw;
            sound_key = shot.sound_key_idx;
        }
        if out.dry_fire {
            flags |= proto::FLAG_DRY;
        }
        if reload_started {
            flags |= proto::FLAG_RELOAD_STARTED;
            if reload_empty {
                flags |= FLAG_RELOAD_EMPTY;
            }
        }
        if out.reload_finished {
            flags |= proto::FLAG_RELOAD_DONE;
        }
        if t.gun.is_reloading() {
            flags |= proto::FLAG_RELOADING;
        }
        if out.bolt_started {
            flags |= FLAG_BOLT;
        }
        if t.gun.is_overheated() {
            flags |= FLAG_OVERHEAT;
        }
        if out.iterative_loaded {
            extra |= EXTRA_ITER_LOAD;
        }
        if out.iterative_finished {
            extra |= EXTRA_ITER_FINISH;
        }
        if silenced {
            extra |= EXTRA_SILENCED;
        }
        let heat_pct = t.gun.heat().round().clamp(0.0, 100.0) as u8;
        let key = (
            t.gun.ammo(),
            reserve_after,
            t.gun.is_reloading(),
            mode_id(t.gun.mode()),
            t.gun.mode_idx(),
            heat_pct,
            t.gun.is_overheated(),
            silenced,
        );
        let event = (flags & !proto::FLAG_RELOADING != 0) || (extra & !EXTRA_SILENCED != 0) || att_changed;
        let msg = (event || t.last_sent != Some(key)).then(|| {
            t.last_sent = Some(key);
            State {
                ammo: if def.data.no_magazine { reserve_after } else { t.gun.ammo() },
                capacity: t.gun.capacity(),
                reserve: reserve_after,
                flags,
                extra,
                mode: mode_id(t.gun.mode()) as u8,
                mode_idx: t.gun.mode_idx() as u8,
                sound_key,
                heat: heat_pct,
                recoil_pitch: pitch,
                recoil_yaw: yaw,
            }
        });
        let meta_msg = (t.last_meta_sent != Some((t.prog, t.att)) || att_changed).then(|| {
            t.last_meta_sent = Some((t.prog, t.att));
            MetaMsg { level: t.prog.level, xp: t.prog.xp, att: t.att.as_array() }
        });
        self.guns.lock().unwrap().insert(uuid, t);

        if let Some(msg) = msg {
            let _ = host.net_send_to_player(uuid, proto::CH_STATE, &msg.encode());
        }
        if let Some(m) = meta_msg {
            let _ = host.net_send_to_player(uuid, CH_META, &m.encode());
        }
        if let Some(lk) = lock_msg_to_send {
            let _ = host.net_send_to_player(uuid, CH_LOCK, &lk.encode());
        }
        if let Some((at, skey, srad, sil)) = fired_info {
            if fired_guided {
                let _ = host.play_sound("sbw:missile_start", at, 7, 1.4, 1.0);
            }
            self.send_distant_sounds(host, gun_idx, uuid, &player.dimension, at, skey, srad, sil);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn send_distant_sounds(
        &self,
        host: &mut dyn Host,
        gun_idx: usize,
        shooter: u128,
        dimension: &str,
        at: [f64; 3],
        sound_key: u8,
        sound_radius: f32,
        silenced: bool,
    ) {
        let r = if sound_radius > 0.0 { sound_radius } else { self.guns_def[gun_idx].sound_radius };
        let max = f64::from(r) * 16.0;
        let mut data = Vec::with_capacity(27);
        data.push(gun_idx as u8);
        for c in at {
            data.extend_from_slice(&c.to_be_bytes());
        }
        data.push(sound_key);
        data.push(u8::from(silenced));
        for p in host.server_players() {
            if p.uuid == shooter || p.dimension != dimension {
                continue;
            }
            let d2: f64 = (0..3).map(|i| (p.position[i] - at[i]).powi(2)).sum();
            if d2 < max * max {
                let _ = host.net_send_to_player(p.uuid, CH_SOUND, &data);
            }
        }
    }

    fn send_tracers(&self, host: &mut dyn Host, dimension: &str, segments: &[TracerSegment]) {
        if segments.is_empty() {
            return;
        }
        let players = host.server_players();
        let mut counts: HashMap<u128, u8> = HashMap::new();
        for seg in segments {
            let base_flag = (if seg.first { TRACER_FIRST } else { 0 })
                | (if seg.special { TRACER_SPECIAL } else { 0 });
            let self_count = counts.entry(seg.owner).or_default();
            if *self_count < MAX_TRACERS_PER_PLAYER_TICK {
                let msg = TracerMsg { flags: base_flag | TRACER_SELF, from: seg.from, to: seg.to };
                let _ = host.net_send_to_player(seg.owner, CH_TRACER, &msg.encode());
                *self_count += 1;
            }
            let other_msg = TracerMsg { flags: base_flag, from: seg.from, to: seg.to };
            let encoded = other_msg.encode();
            for p in &players {
                if p.uuid == seg.owner || p.dimension != dimension {
                    continue;
                }
                let d2_from: f64 = (0..3).map(|i| (p.position[i] - seg.from[i]).powi(2)).sum();
                let d2_to: f64 = (0..3).map(|i| (p.position[i] - seg.to[i]).powi(2)).sum();
                if d2_from < 160.0 * 160.0 || d2_to < 160.0 * 160.0 {
                    let c = counts.entry(p.uuid).or_default();
                    if *c < MAX_TRACERS_PER_PLAYER_TICK {
                        let _ = host.net_send_to_player(p.uuid, CH_TRACER, &encoded);
                        *c += 1;
                    }
                }
            }
        }
    }

    fn refresh_queries_locked(flights: &[Flight], queries: &Mutex<HashMap<String, HashSet<u64>>>, dimension: &str) {
        let mut boxes: HashMap<u128, Aabb> = HashMap::new();
        for f in flights.iter().filter(|f| f.dimension == dimension) {
            let b = Aabb::new(f.bullet.pos, f.bullet.pos + f.bullet.vel).inflate(QUERY_PAD);
            boxes
                .entry(f.owner)
                .and_modify(|u| *u = Aabb::new(
                    Vec3::new(u.min.x.min(b.min.x), u.min.y.min(b.min.y), u.min.z.min(b.min.z)),
                    Vec3::new(u.max.x.max(b.max.x), u.max.y.max(b.max.y), u.max.z.max(b.max.z)),
                ))
                .or_insert(b);
        }
        let mut now: HashSet<u64> = HashSet::new();
        for (owner, b) in boxes {
            let id = query_id(owner, dimension);
            if wb::set_query(id, dimension, arr(b.min), arr(b.max)) {
                now.insert(id);
            }
        }
        let mut q = queries.lock().unwrap();
        let old = q.entry(dimension.to_owned()).or_default();
        for id in old.difference(&now) {
            wb::remove_query(*id);
        }
        *old = now;
    }

    fn step_bullets(&self, host: &mut dyn Host, dimension: &str) {
        let shooters: HashMap<u128, Shooter> = self.shooters.lock().unwrap().clone();
        let by_eid: HashMap<u64, [f64; 3]> = shooters.values().map(|s| (s.entity_id, s.feet)).collect();
        let mut impacts: Vec<Impact> = Vec::new();
        let mut tracers: Vec<TracerSegment> = Vec::new();
        {
            let mut flights = self.flights.lock().unwrap();
            if !flights.iter().any(|f| f.dimension == dimension) {
                drop(flights);
                Self::refresh_queries_locked(&[], &self.queries, dimension);
                return;
            }
            let h: &dyn Host = &*host;
            flights.retain_mut(|f| {
                if f.dimension != dimension {
                    return true;
                }
                let start = f.bullet.pos;
                let first = f.first_segment;
                f.first_segment = false;
                let world = ServerWorld {
                    host: h,
                    dimension,
                    owner_player: f.owner,
                    shooters: &by_eid,
                    eyes: Default::default(),
                };
                match f.bullet.step(&world) {
                    StepResult::Alive => {
                        tracers.push(TracerSegment { owner: f.owner, from: arr(start), to: arr(f.bullet.pos), first, special: f.special });
                        true
                    }
                    StepResult::Expired => false,
                    StepResult::HitBlock { point, .. } => {
                        tracers.push(TracerSegment { owner: f.owner, from: arr(start), to: arr(point), first, special: f.special });
                        impacts.push(Impact::Block { point: arr(point) });
                        false
                    }
                    StepResult::HitEntity { id, zone, point, damage_absolute, damage_normal, .. } => {
                        let pt = arr(point);
                        tracers.push(TracerSegment { owner: f.owner, from: arr(start), to: pt, first, special: f.special });
                        impacts.push(Impact::Entity {
                            entity_id: id as u32,
                            normal: damage_normal as f32,
                            absolute: damage_absolute as f32,
                            headshot: f.hit_kind != HitKind::Shock && zone == HitZone::Head,
                            owner: f.owner,
                            from: arr(f.bullet.origin),
                            point: pt,
                            kind: f.hit_kind,
                        });
                        false
                    }
                }
            });
            Self::refresh_queries_locked(&flights, &self.queries, dimension);
        }
        self.send_tracers(host, dimension, &tracers);
        for imp in impacts {
            match imp {
                Impact::Entity { entity_id, normal, absolute, headshot, owner, from, point, kind } => {
                    if normal > 0.0 || absolute <= 0.0 {
                        wb::queue_damage(dimension, entity_id, normal, Some(owner), headshot, kind, Some(from));
                    }
                    if absolute > 0.0 {
                        wb::queue_damage(
                            dimension,
                            entity_id,
                            absolute,
                            Some(owner),
                            headshot,
                            HitKind::BulletAbsolute,
                            Some(from),
                        );
                    }
                    if headshot {
                        let _ = host.send_particles(
                            &ParticleOptions::simple(ParticleType::EnchantedHit),
                            None,
                            point,
                            [0.15, 0.15, 0.15],
                            0.22,
                            8,
                        );
                    }
                    let _ = host.send_particles(
                        &ParticleOptions::simple(if kind == HitKind::Shock { ParticleType::ElectricSpark } else { ParticleType::Crit }),
                        None,
                        point,
                        [0.12, 0.12, 0.12],
                        0.18,
                        if headshot { 6 } else { 5 },
                    );
                }
                Impact::Block { point } => {
                    let _ = host.send_particles(
                        &ParticleOptions::simple(ParticleType::Smoke),
                        None,
                        point,
                        [0.05, 0.05, 0.05],
                        0.015,
                        5,
                    );
                    let _ = host.send_particles(
                        &ParticleOptions::simple(ParticleType::Crit),
                        None,
                        point,
                        [0.06, 0.06, 0.06],
                        0.15,
                        4,
                    );
                }
            }
        }
    }

    fn report_hits(&self, host: &mut dyn Host) {
        let results = wb::take_results();
        if results.is_empty() {
            return;
        }
        let mut per: HashMap<(u128, u32, u64), (bool, bool, bool)> = HashMap::new();
        for r in results {
            let Some(attacker) = r.request.attacker else { continue };
            if !r.request.kind.is_bullet() && r.request.kind != HitKind::Explosion {
                continue;
            }
            let e = per.entry((attacker, r.request.entity_id, r.pass)).or_default();
            e.0 |= r.hurt;
            e.1 |= r.request.headshot;
            e.2 |= r.killed;
        }
        let mut xp_add: HashMap<u128, u32> = HashMap::new();
        for ((attacker, _, _), (hurt, head, killed)) in per {
            if hurt || killed {
                let _ = host.net_send_to_player(attacker, CH_HIT, &[head as u8, killed as u8]);
                let pts = (if killed { 50 } else { 0 }) + (if head { 20 } else if hurt { 10 } else { 0 });
                *xp_add.entry(attacker).or_default() += pts;
            }
        }
        if !xp_add.is_empty() {
            let mut px = self.pending_xp.lock().unwrap();
            for (u, p) in xp_add {
                *px.entry(u).or_default() += p;
            }
        }
    }

    fn handle_ammo_box_use(&self, host: &mut dyn Host) {
        let Some(player) = host.acting_player() else { return };
        let uuid = player.uuid;
        let sel = self.selected_slots.lock().unwrap().get(&uuid).copied();
        let box_slot = sel
            .filter(|&s| host.carried_stack(s).is_some_and(|st| &*st.item == "sbw:ammo_box"))
            .or_else(|| {
                std::iter::once(-106)
                    .chain(0..9)
                    .find(|&s| host.carried_stack(s).is_some_and(|st| &*st.item == "sbw:ammo_box"))
            });
        let Some(slot) = box_slot else { return };
        let Some(mut box_stack) = host.carried_stack(slot).map(|s| s.clone()) else { return };
        let mut counts = read_box_counts(host, &box_stack);

        if host.sneaking() {
            let mut total_in = 0u32;
            for (i, (_, item_id, _, _)) in AMMO_KINDS.iter().enumerate() {
                let c = host.count_items(item_id);
                if c > 0 {
                    let taken = host.take_items(item_id, c);
                    counts[i] = counts[i].saturating_add(taken);
                    total_in += taken;
                }
            }
            if write_box_counts(host, &mut box_stack, counts)
                && let Some(slot_st) = host.carried_stack(slot)
            {
                *slot_st = box_stack;
            }
            let _ = host.action_bar(uuid, Text::literal(format!("[sbw] Kutuya {} mermi eklendi", total_in)));
            return;
        }

        let mut target_idx = (0..9)
            .find_map(|s| {
                let st = host.carried_stack(s)?;
                let gi = self.gun_index(&st.item)?;
                let at = &self.guns_def[gi].data.ammo_type;
                AMMO_KINDS.iter().position(|(k, _, _, _)| k == at)
            })
            .unwrap_or(1);
        if counts[target_idx] == 0
            && let Some(first_nz) = counts.iter().position(|&c| c > 0)
        {
            target_idx = first_nz;
        }
        let avail = counts[target_idx];
        if avail == 0 {
            let _ = host.action_bar(uuid, Text::literal("[sbw] Mermi kutusu bos"));
            return;
        }
        let (_, aitem, key, pack) = AMMO_KINDS[target_idx];
        let want = avail.min(pack);
        let room = host.room_for(aitem);
        let take = want.min(room);
        if take == 0 {
            let _ = host.action_bar(uuid, Text::literal("[sbw] Envanterde yer yok"));
            return;
        }
        let given = host.give_items(aitem, take);
        counts[target_idx] -= given;
        if write_box_counts(host, &mut box_stack, counts)
            && let Some(slot_st) = host.carried_stack(slot)
        {
            *slot_st = box_stack;
        }
        let _ = host.action_bar(
            uuid,
            Text::literal(format!("[sbw] +{} {} (kutuda kalan: {})", given, key, counts[target_idx])),
        );
    }

    fn client_scope_state(&self, host: &dyn Host) -> Option<(bool, f32)> {
        let g = self.held_gun(host)?;
        let def = &self.guns_def[g];
        let v = self.visuals.lock().unwrap();
        let att = Attachments::from_array(v.meta.att);
        let mods = att.compute(&def.data);
        let min_z = mods.min_zoom as f32;
        let max_z = mods.max_zoom as f32;
        let target = v.zoom_target.unwrap_or(min_z.max(def.ads.zoom_factor)).clamp(min_z.max(1.0), max_z.max(1.25));
        let is_scoped = v.vm.zoom_eased() > 0.72 && target >= 2.5;
        Some((is_scoped, target))
    }

    fn clear_player_lock_query(&self, uuid: u128) {
        if let Some((_, qid)) = self.lock_queries.lock().unwrap().remove(&uuid) {
            wb::remove_query(qid);
        }
    }

    fn refresh_ord_queries_locked(
        ords: &[ServerOrdnance],
        ord_queries: &Mutex<HashMap<String, HashSet<u64>>>,
        dimension: &str,
    ) {
        let mut now: HashSet<u64> = HashSet::new();
        for o in ords.iter().filter(|o| o.dimension == dimension) {
            let pad = o.ent.params.explosion_radius.max(4.0) + 2.0;
            let p0 = o.ent.pos;
            let p1 = o.ent.pos + o.ent.vel;
            let min = [p0.x.min(p1.x) - pad, p0.y.min(p1.y) - pad, p0.z.min(p1.z) - pad];
            let max = [p0.x.max(p1.x) + pad, p0.y.max(p1.y) + pad, p0.z.max(p1.z) + pad];
            let qid = ord_query_id(o.ent.id);
            if wb::set_query(qid, dimension, min, max) {
                now.insert(qid);
            }
            if o.ent.locked_target.is_some()
                && let Some(tpos) = o.last_target_pos
            {
                let tqid = ord_target_query_id(o.ent.id);
                if wb::set_query_around(tqid, dimension, tpos, 16.0) {
                    now.insert(tqid);
                }
            }
        }
        let mut q = ord_queries.lock().unwrap();
        let old = q.entry(dimension.to_owned()).or_default();
        for id in old.difference(&now) {
            wb::remove_query(*id);
        }
        *old = now;
    }

    fn step_grenade_input(&self, host: &mut dyn Host, slot: i32) {
        let Some(player) = host.acting_player() else { return };
        let player_id = player.uuid;
        let inputs = self.grenade_inputs.lock().unwrap().remove(&player_id).unwrap_or_default();
        let held = host.held().and_then(|(id, _, _)| grenade_kind_for(&id).map(|kind| (id, kind)));
        let mut charges = self.grenade_charges.lock().unwrap();
        if charges.get(&player_id).is_some_and(|charge| {
            charge.slot != slot || charge.dimension != player.dimension
                || held.as_ref().is_none_or(|(_, kind)| charge.kind != *kind)
        }) {
            charges.remove(&player_id);
        }
        let Some((item, kind)) = held else { return };
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let mut throw_ticks = None;
        for (input, received) in inputs {
            if now.saturating_sub(received) > 4 {
                charges.remove(&player_id);
                continue;
            }
            match input {
                GrenadeInput::Start => {
                    charges.entry(player_id).or_insert_with(|| GrenadeCharge {
                        kind, slot, dimension: player.dimension.clone(), started: received,
                    });
                }
                GrenadeInput::Release => {
                    if let Some(charge) = charges.remove(&player_id) {
                        throw_ticks = Some(received.saturating_sub(charge.started));
                    }
                }
                GrenadeInput::Cancel => { charges.remove(&player_id); }
            }
        }
        drop(charges);
        if let Some(ticks) = throw_ticks {
            self.handle_grenade_throw(host, &item, kind, ticks);
        }
    }

    fn handle_grenade_throw(&self, host: &mut dyn Host, item_id: &str, kind: OrdnanceKind, held_ticks: u64) {
        let Some(player) = host.acting_player() else {
            return;
        };
        let uuid = player.uuid;
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        {
            let mut cd = self.grenade_cooldowns.lock().unwrap();
            if let Some(&until) = cd.get(&uuid)
                && now < until
            {
                return;
            }
            cd.insert(uuid, now + GRENADE_COOLDOWN_TICKS);
        }
        if player.game_mode != 1 && host.take_items(item_id, 1) == 0 {
            return;
        }
        let me = u32::try_from(player.entity_id)
            .ok()
            .filter(|id| *id != 0)
            .and_then(|id| host.entity(id));
        let pos = player.position;
        let eye = me
            .and_then(|e| host.entity_eye_position(e))
            .map(v3)
            .unwrap_or_else(|| Vec3::new(pos[0], pos[1] + 1.62, pos[2]));
        let look = me
            .and_then(|e| host.entity_view_vector(e))
            .map(v3)
            .unwrap_or_else(|| view_vector(player.yaw, player.pitch));
        let owner_vel = me
            .and_then(|e| host.entity_velocity(e))
            .map(v3)
            .unwrap_or(Vec3::ZERO);
        let owner_eid = if player.entity_id > 0 {
            player.entity_id as u64
        } else {
            u64::MAX
        };
        let oid = self.next_ord_id.fetch_add(1, Ordering::Relaxed);
        let charge = held_ticks.min(GRENADE_CHARGE_TICKS) as f64 / GRENADE_CHARGE_TICKS as f64;
        let mut params = OrdnanceParams::for_grenade(kind);
        params.speed *= 0.35 + 0.65 * charge;
        let ent = OrdnanceEntity::spawn(
            oid,
            kind,
            eye + look * 0.35,
            look,
            owner_vel * 0.5,
            params,
            owner_eid,
            None,
        );
        {
            let mut ords = self.ordnances.lock().unwrap();
            if ords.len() >= MAX_ORDNANCES {
                ords.remove(0);
            }
            ords.push(ServerOrdnance {
                dimension: player.dimension.clone(),
                owner: uuid,
                ent,
                last_target_pos: None,
                wire: false,
            });
            Self::refresh_ord_queries_locked(&ords, &self.ord_queries, &player.dimension);
        }
        let _ = host.play_sound("sbw:grenade_throw", arr(eye), 7, 1.0, 1.0);
    }

    /// Silahlı pikap: nişancı koltuğundaki (roketatarda sürücü) oyuncunun sol tık ateşi.
    /// HMG 450 RPM, TOW (tel güdümlü, şarjör 1), roket 12 tüp. Mühimmat: kural 7 (creative ammo box / yaratıcı mod sınırsız).
    /// TOW mermisi `medium_anti_ground_missile` eşyası yok; `sbw:javelin_missile` yerine kullanılır. Roket: `sbw:rpg_rocket_standard`.
    fn step_turret(&self, host: &mut dyn Host) {
        let Some(player) = host.acting_player() else { return };
        let uuid = player.uuid;
        let mut w = self.turret.lock().unwrap();
        // shortcut: besleme tek oyunculu; mixin UUID'si (level.player_uuid) API oyuncu UUID'siyle eşleşmiyor,
        // bu yüzden UUID karşılaştırılmaz. Çok oyunculu araç silahı gelince besleme oyuncu başına olmalı.
        let Some(feed) = wb::feed().filter(|f| f.armed_seat && f.weapon != 0) else {
            w.hmg_acc = 1.0;
            w.was_fire = false;
            return;
        };
        w.owner = uuid;
        let fire = wb::fire_held();
        let edge = fire && !w.was_fire;
        w.was_fire = fire;
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        // Araç silahlarında mermi şartı askıda (kullanıcı, 2026-12-07); şarjör sistemi sonra.
        let unlimited = true;
        let owner_eid = if player.entity_id > 0 { player.entity_id as u64 } else { u64::MAX };
        let (muzzle, dir) = (v3(feed.muzzle), v3(feed.dir));
        let direct = |item: &'static str| AmmoLookup::Direct { item, per_item: 1 };
        match feed.weapon {
            1 => {
                if !fire {
                    w.hmg_acc = 1.0;
                    return;
                }
                w.hmg_acc += 450.0 / 1200.0;
                if w.hmg_acc < 1.0 {
                    return;
                }
                let heavy = AmmoLookup::Boxed { item: "sbw:heavy_ammo", key: "heavy" };
                if !unlimited && consume_reserve_for(host, heavy, 1) == 0 {
                    w.hmg_acc = 1.0;
                    if edge {
                        let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    }
                    return;
                }
                w.hmg_acc -= 1.0;
                let shot = apply_calibrated_spread(dir, 0.25, &mut w.rng);
                let mut bullet = Bullet::new(muzzle, shot.normalize() * 25.0, 40.0, DEFAULT_HEADSHOT, owner_eid);
                bullet.bypass_armor = 0.6;
                let mut flights = self.flights.lock().unwrap();
                if flights.len() >= MAX_FLIGHTS {
                    flights.remove(0);
                }
                flights.push(Flight {
                    dimension: player.dimension.clone(),
                    owner: uuid,
                    bullet,
                    first_segment: true,
                    hit_kind: HitKind::Bullet,
                    special: false,
                });
                Self::refresh_queries_locked(&flights, &self.queries, &player.dimension);
                drop(flights);
                let _ = host.play_sound("sbw:m_2_hb_fire_3p", feed.muzzle, 7, 4.0, 1.0);
                wb::mark_turret_shot();
            }
            2 => {
                if !edge || now < w.tow_ready_at {
                    return;
                }
                if !unlimited && consume_reserve_for(host, direct("sbw:javelin_missile"), 1) == 0 {
                    let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    return;
                }
                w.tow_ready_at = now + TOW_RELOAD_TICKS;
                let params = OrdnanceParams {
                    speed: 3.0, max_speed: 3.0, accel: 0.0, gravity: 0.0, drag: 0.0, turn_rate: 0.25,
                    top_attack: false, impact_detonate: true, bounces: false, fuse_ticks: 0, smoke_ticks: 0,
                    max_life: 400, explosion_damage: 60.0, explosion_radius: 8.0, direct_damage: 600.0,
                };
                self.spawn_turret_ordnance(&player.dimension, uuid, OrdnanceKind::JavelinMissile, muzzle, dir, params, owner_eid, true);
                let _ = host.play_sound("sbw:bmp_2_missile_fire_3p", feed.muzzle, 7, 4.0, 1.0);
                wb::mark_turret_shot();
            }
            3 => {
                if w.rocket_tubes == 0 && now >= w.rocket_reload_until {
                    w.rocket_tubes = ROCKET_TUBES;
                }
                if !fire || w.rocket_tubes == 0 || now < w.rocket_next {
                    return;
                }
                if !unlimited && consume_reserve_for(host, direct("sbw:rpg_rocket_standard"), 1) == 0 {
                    if edge {
                        let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    }
                    return;
                }
                w.rocket_tubes -= 1;
                w.rocket_next = now + ROCKET_INTERVAL_TICKS;
                if w.rocket_tubes == 0 {
                    w.rocket_reload_until = now + ROCKET_RELOAD_TICKS;
                }
                let shot = apply_calibrated_spread(dir, 0.5, &mut w.rng);
                let params = OrdnanceParams {
                    speed: 10.0, max_speed: 10.0, accel: 0.0, gravity: 0.05, drag: 0.0, turn_rate: 0.0,
                    top_attack: false, impact_detonate: true, bounces: false, fuse_ticks: 0, smoke_ticks: 0,
                    max_life: 200, explosion_damage: 100.0, explosion_radius: 5.0, direct_damage: 500.0,
                };
                self.spawn_turret_ordnance(&player.dimension, uuid, OrdnanceKind::RocketStandard, muzzle, shot, params, owner_eid, false);
                let _ = host.play_sound("sbw:medium_rocket_fire", feed.muzzle, 7, 4.0, 1.0);
                wb::mark_turret_shot();
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_turret_ordnance(
        &self,
        dimension: &str,
        owner: u128,
        kind: OrdnanceKind,
        pos: Vec3,
        dir: Vec3,
        params: OrdnanceParams,
        owner_eid: u64,
        wire: bool,
    ) {
        let oid = self.next_ord_id.fetch_add(1, Ordering::Relaxed);
        let ent = OrdnanceEntity::spawn(oid, kind, pos, dir, Vec3::ZERO, params, owner_eid, None);
        let mut ords = self.ordnances.lock().unwrap();
        if ords.len() >= MAX_ORDNANCES {
            ords.remove(0);
        }
        ords.push(ServerOrdnance { dimension: dimension.to_owned(), owner, ent, last_target_pos: None, wire });
        Self::refresh_ord_queries_locked(&ords, &self.ord_queries, dimension);
    }

    fn step_ordnances(&self, host: &mut dyn Host, dimension: &str) {
        struct Detonation {
            owner: u128,
            kind: OrdnanceKind,
            at: Vec3,
            params: OrdnanceParams,
            direct_entity: Option<u32>,
            direct_damage: f64,
        }

        let shooters: HashMap<u128, Shooter> = self.shooters.lock().unwrap().clone();
        let by_eid: HashMap<u64, [f64; 3]> = shooters.values().map(|s| (s.entity_id, s.feet)).collect();
        let entity_centers: HashMap<u32, Vec3> = wb::snapshot(dimension)
            .map(|snap| {
                snap.entities
                    .into_iter()
                    .map(|e| {
                        (
                            e.entity_id,
                            Vec3::new(
                                (e.min[0] + e.max[0]) * 0.5,
                                (e.min[1] + e.max[1]) * 0.5,
                                (e.min[2] + e.max[2]) * 0.5,
                            ),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut snaps: Vec<OrdnanceSnap> = Vec::new();
        let mut trails: Vec<[f64; 3]> = Vec::new();
        let mut smokes: Vec<(Vec3, bool)> = Vec::new();
        let mut detonations: Vec<Detonation> = Vec::new();

        {
            let mut ords = self.ordnances.lock().unwrap();
            if !ords.iter().any(|o| o.dimension == dimension) {
                drop(ords);
                Self::refresh_ord_queries_locked(&[], &self.ord_queries, dimension);
                let had = self.ord_nonempty_dims.lock().unwrap().remove(dimension);
                if had {
                    let empty = encode_ordnance_batch(&[]);
                    for p in host.server_players() {
                        if p.dimension == dimension {
                            let _ = host.net_send_to_player(p.uuid, CH_ORDNANCE, &empty);
                        }
                    }
                }
                return;
            }
            let h: &dyn Host = &*host;
            // TOW teli: sahibin nişancı koltuğundaki bakış ışınının ilk dolu bloğu (en çok 300 blok).
            let tow_owner = self.turret.lock().unwrap().owner;
            let wire_aim = wb::feed().filter(|f| f.weapon == 2 && f.armed_seat).map(|f| {
                let world = ServerWorld {
                    host: h,
                    dimension,
                    owner_player: tow_owner,
                    shooters: &by_eid,
                    eyes: Default::default(),
                };
                let (eye, reach) = (v3(f.eye), v3(f.look) * 300.0);
                (tow_owner, first_solid_block(&world, eye, reach).map_or(eye + reach, |(t, _, _)| eye + reach * t))
            });
            ords.retain_mut(|o| {
                if o.dimension != dimension {
                    return true;
                }
                let tpos = o
                    .ent
                    .locked_target
                    .and_then(|tid| entity_centers.get(&tid).copied())
                    .or_else(|| wire_aim.filter(|(owner, _)| o.wire && *owner == o.owner).map(|(_, p)| p));
                if let Some(tp) = tpos {
                    o.last_target_pos = Some(arr(tp));
                }
                let was_smoking = o.ent.is_smoking();
                let world = ServerWorld {
                    host: h,
                    dimension,
                    owner_player: o.owner,
                    shooters: &by_eid,
                    eyes: Default::default(),
                };
                match o.ent.step(&world, tpos) {
                    OrdnanceStep::Flying => {
                        if matches!(
                            o.ent.kind,
                            OrdnanceKind::RocketTbg
                                | OrdnanceKind::RocketStandard
                                | OrdnanceKind::IglaMissile
                                | OrdnanceKind::JavelinMissile
                        ) {
                            trails.push(arr(o.ent.pos));
                        }
                        snaps.push(OrdnanceSnap {
                            id: o.ent.id,
                            kind: o.ent.kind as u8,
                            flags: 0,
                            pos: arr(o.ent.pos),
                            vel: [o.ent.vel.x as f32, o.ent.vel.y as f32, o.ent.vel.z as f32],
                        });
                        true
                    }
                    OrdnanceStep::EmitSmoke { at } => {
                        smokes.push((at, !was_smoking));
                        snaps.push(OrdnanceSnap {
                            id: o.ent.id,
                            kind: o.ent.kind as u8,
                            flags: ORDNANCE_FLAG_SMOKING,
                            pos: arr(at),
                            vel: [0.0; 3],
                        });
                        true
                    }
                    OrdnanceStep::Detonate { at, direct_entity, direct_damage } => {
                        detonations.push(Detonation {
                            owner: o.owner,
                            kind: o.ent.kind,
                            at,
                            params: o.ent.params,
                            direct_entity,
                            direct_damage,
                        });
                        false
                    }
                    OrdnanceStep::Expired => false,
                }
            });
            Self::refresh_ord_queries_locked(&ords, &self.ord_queries, dimension);
        }

        let players = host.server_players();
        if snaps.is_empty() {
            let had = self.ord_nonempty_dims.lock().unwrap().remove(dimension);
            if had {
                let empty = encode_ordnance_batch(&[]);
                for p in &players {
                    if p.dimension == dimension {
                        let _ = host.net_send_to_player(p.uuid, CH_ORDNANCE, &empty);
                    }
                }
            }
        } else {
            self.ord_nonempty_dims.lock().unwrap().insert(dimension.to_owned());
            for p in &players {
                if p.dimension != dimension {
                    continue;
                }
                let near: Vec<OrdnanceSnap> = snaps
                    .iter()
                    .filter(|s| (0..3).map(|i| (s.pos[i] - p.position[i]).powi(2)).sum::<f64>() < 256.0 * 256.0)
                    .copied()
                    .collect();
                let encoded = encode_ordnance_batch(&near);
                let _ = host.net_send_to_player(p.uuid, CH_ORDNANCE, &encoded);
            }
        }

        for pos in trails {
            let _ = host.send_particles(
                &ParticleOptions::simple(ParticleType::CampfireCosySmoke),
                None,
                pos,
                [0.04, 0.04, 0.04],
                0.01,
                1,
            );
            let _ = host.send_particles(
                &ParticleOptions::simple(ParticleType::Flame),
                None,
                pos,
                [0.02, 0.02, 0.02],
                0.01,
                1,
            );
        }

        for (at, first_smoke) in smokes {
            let p = arr(at);
            if first_smoke {
                let _ = host.play_sound("sbw:smoke_grenade_release", p, 7, 1.4, 1.0);
            }
            let _ = host.send_particles(
                &ParticleOptions::simple(ParticleType::LargeSmoke),
                None,
                p,
                [3.0, 1.2, 3.0],
                0.02,
                12,
            );
            let _ = host.send_particles(
                &ParticleOptions::simple(ParticleType::CampfireSignalSmoke),
                None,
                p,
                [2.4, 1.0, 2.4],
                0.015,
                8,
            );
        }

        for d in detonations {
            let p = arr(d.at);
            if let Some(eid) = d.direct_entity
                && d.direct_damage > 0.0
            {
                wb::queue_damage(
                    dimension,
                    eid,
                    d.direct_damage as f32,
                    Some(d.owner),
                    false,
                    HitKind::Explosion,
                    Some(p),
                );
            }
            let r = d.params.explosion_radius;
            if r > 0.0 && d.params.explosion_damage > 0.0 {
                let lo = [d.at.x - r, d.at.y - r, d.at.z - r];
                let hi = [d.at.x + r, d.at.y + r, d.at.z + r];
                for e in wb::entities_in(dimension, lo, hi) {
                    if e.player == Some(d.owner) {
                        continue;
                    }
                    let cx = d.at.x.clamp(e.min[0], e.max[0]);
                    let cy = d.at.y.clamp(e.min[1], e.max[1]);
                    let cz = d.at.z.clamp(e.min[2], e.max[2]);
                    let dist = (d.at - Vec3::new(cx, cy, cz)).length();
                    let dmg = explosion_damage_at(d.params.explosion_damage, r, dist);
                    if dmg > 0.1 {
                        wb::queue_damage(
                            dimension,
                            e.entity_id,
                            dmg as f32,
                            Some(d.owner),
                            false,
                            HitKind::Explosion,
                            Some(p),
                        );
                    }
                }
            }
            let blast_r = block_blast_radius(r);
            if blast_r > 0.0 {
                wb::queue_explosion(dimension, p, blast_r, false, true);
            }
            let _ = host.send_particles(
                &ParticleOptions::simple(ParticleType::ExplosionEmitter),
                None,
                p,
                [0.2, 0.2, 0.2],
                0.0,
                1,
            );
            let _ = host.send_particles(
                &ParticleOptions::simple(ParticleType::Explosion),
                None,
                p,
                [1.0, 1.0, 1.0],
                0.1,
                4,
            );
            let _ = host.send_particles(
                &ParticleOptions::simple(ParticleType::LargeSmoke),
                None,
                p,
                [1.2, 1.2, 1.2],
                0.05,
                8,
            );
            let bmsg = BlastMsg {
                kind: d.kind.blast_sound_kind(),
                radius: r as f32,
                pos: p,
            }
            .encode();
            for pl in &players {
                if pl.dimension != dimension {
                    continue;
                }
                let d2: f64 = (0..3).map(|i| (pl.position[i] - p[i]).powi(2)).sum();
                if d2 < 240.0 * 240.0 {
                    let _ = host.net_send_to_player(pl.uuid, CH_BLAST, &bmsg);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_flash_star(
    primitives: &mut horizon_client::mod_api::WorldPrimitives,
    pos: [f64; 3],
    right: Vec3,
    up: Vec3,
    fwd: Vec3,
    alpha: f32,
    seed: u32,
    is_1p: bool,
    flare_size: f32,
) {
    if alpha <= 0.02 {
        return;
    }
    let size_mult = f64::from((flare_size.clamp(0.18, 1.4) / 0.35).sqrt());
    let a_box = ((alpha * 220.0).clamp(0.0, 255.0)) as u32;
    let box_r = (if is_1p { 0.032 } else { 0.05 }) * f64::from(alpha) * size_mult;
    primitives.filled_box(
        [pos[0] - box_r, pos[1] - box_r, pos[2] - box_r],
        [pos[0] + box_r, pos[1] + box_r, pos[2] + box_r],
        (a_box << 24) | 0xFF_E880,
    );

    let a_core = ((alpha * 240.0).clamp(0.0, 255.0)) as u32;
    let a_tip = ((alpha * 170.0).clamp(0.0, 255.0)) as u32;
    let base_angle = f64::from(seed & 0xFFFF) * 0.001;
    let rays = if is_1p { 5 } else { 4 };
    let ray_len = (if is_1p { 0.16 } else { 0.24 }) * f64::from(alpha) * size_mult;
    let width = (2.2 + 1.3 * alpha).max(1.0);
    for i in 0..rays {
        let ang = base_angle + (i as f64) * std::f64::consts::TAU / (rays as f64);
        let dir = right * ang.cos() + up * ang.sin();
        let mid = v3(pos) + dir * (ray_len * 0.45);
        let tip = v3(pos) + dir * ray_len;
        primitives.line(pos, arr(mid), (a_core << 24) | 0xFF_F6B8, width);
        primitives.line(arr(mid), arr(tip), (a_tip << 24) | 0xFF_AA22, width * 0.65);
    }
    if is_1p {
        let tongue = v3(pos) + fwd * (0.24 * f64::from(alpha) * size_mult);
        primitives.line(pos, arr(tongue), (a_core << 24) | 0xFF_D860, width * 0.9);
    }
}

impl Hooks for Mod {
    fn component_types(&self, event: &mut ComponentTypesEvent) {
        event.types.push(COMPONENT.to_string());
        event.types.push(COMPONENT_BOX.to_string());
    }

    fn item_model_property(&self, _host: &dyn Host, event: &mut ItemModelPropertyEvent<'_>) {
        let Some(rest) = event.property.strip_prefix("sbw:") else {
            return;
        };
        let Some((slot_str, idx_str)) = rest.rsplit_once('_') else {
            return;
        };
        let Ok(want) = idx_str.parse::<u8>() else {
            return;
        };
        let field = match slot_str {
            "scope" => "att_scope",
            "barrel" => "att_barrel",
            "mag" => "att_mag",
            "stock" => "att_stock",
            "grip" => "att_grip",
            _ => return,
        };
        let cur = event
            .stack
            .patch
            .get(COMPONENT)
            .and_then(|v| v.as_ref())
            .and_then(|v| v.get(field))
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .clamp(0, 3) as u8;
        event.value = cur == want;
    }

    fn tick(&self, host: &mut dyn Host, _event: &mut TickEvent) {
        if !host.window() {
            SERVER_TICKS.fetch_add(1, Ordering::Relaxed);
            return;
        }
        self.cam.lock().unwrap().cam.client_tick();
        let held_grenade = if host.playing() { Self::held_grenade(host) } else { None };
        let cancel_grenade = {
            let mut active = self.client_grenade.lock().unwrap();
            if active.map(|a| a.0) != held_grenade { active.take().is_some() } else { false }
        };
        if cancel_grenade {
            let _ = host.net_send_to_server(CH_GRENADE_INPUT, &GrenadeInput::Cancel.encode());
        }
        let cur_gun = if host.playing() { self.held_gun(host) } else { None };
        if cur_gun.is_none_or(|index| self.guns_def[index].id != "bocek") {
            let cancelled = self.visuals.lock().unwrap().bow_draw_started.take().is_some();
            if cancelled {
                let _ = host.net_send_to_server(proto::CH_INPUT, &Input::BowCancel.encode());
            }
        }
        let swapped = {
            let mut v = self.visuals.lock().unwrap();
            let changed = v.gun_idx != cur_gun;
            if changed {
                v.gun_idx = cur_gun;
                v.zoom_target = None;
                v.att_menu_open = false;
                v.meta = MetaMsg { level: 1, xp: 0, att: [0; 5] };
                v.lock_msg = LockMsg::default();
                v.vm.reset_on_swap();
            }
            changed
        };
        if cur_gun.is_none() || swapped {
            let send_trig = {
                let mut d = self.trigger_down.lock().unwrap();
                let was = *d;
                *d = false;
                was
            };
            let send_aim = {
                let mut d = self.aim_down.lock().unwrap();
                let was = *d;
                *d = false;
                was
            };
            if send_trig {
                let _ = host.net_send_to_server(proto::CH_INPUT, &Input::TriggerUp.encode());
            }
            if send_aim {
                let _ = host.net_send_to_server(proto::CH_INPUT, &Input::AimUp.encode());
            }
        }
    }

    fn player_tick(&self, host: &mut dyn Host, _event: &mut PlayerTickEvent) {
        if !host.window() {
            self.step_turret(host);
        }
    }

    fn player_logged_in(&self, host: &mut dyn Host, event: &mut PlayerLoggedInEvent) {
        self.grenade_inputs.lock().unwrap().remove(&event.player);
        self.grenade_charges.lock().unwrap().remove(&event.player);
        let line = format!("[sbw] yuklendi, {}. Creative sekmesinden veya /give @s sbw:ak_47", event.name);
        host.tell(event.player, Text::literal(line));
    }

    fn key(&self, host: &mut dyn Host, event: &mut KeyEvent) {
        if !host.window() {
            return;
        }
        if event.pressed && !host.playing() {
            return;
        }
        if event.key == "key.mouse.left" {
            let holding_bow = self.held_gun(host).is_some_and(|index| self.guns_def[index].id == "bocek");
            if event.pressed && holding_bow {
                let started = {
                    let mut visuals = self.visuals.lock().unwrap();
                    if visuals.bow_draw_started.is_some() {
                        false
                    } else {
                        visuals.bow_draw_started = Some(Instant::now());
                        true
                    }
                };
                if started {
                    let _ = host.net_send_to_server(proto::CH_INPUT, &Input::BowDraw.encode());
                    let at = host.player().map_or([0.0; 3], |p| [p.x, p.y, p.z]);
                    let _ = host.play_local_sound("sbw:bocek_pull_1p", at, 0.8, 1.0, 0);
                }
                return;
            }
            if !event.pressed && self.visuals.lock().unwrap().bow_draw_started.take().is_some() {
                let input = if holding_bow && host.playing() { Input::BowRelease } else { Input::BowCancel };
                let _ = host.net_send_to_server(proto::CH_INPUT, &input.encode());
                return;
            }
        }
        if event.key == "key.mouse.right" {
            let held = Self::held_grenade(host);
            let mut active = self.client_grenade.lock().unwrap();
            if event.pressed && let Some(kind) = held {
                if active.is_none() {
                    *active = Some((kind, Instant::now()));
                    let _ = host.net_send_to_server(CH_GRENADE_INPUT, &GrenadeInput::Start.encode());
                }
                return;
            }
            if !event.pressed && let Some((kind, _)) = active.take() {
                let input = if host.playing() && held == Some(kind) {
                    GrenadeInput::Release
                } else {
                    GrenadeInput::Cancel
                };
                let _ = host.net_send_to_server(CH_GRENADE_INPUT, &input.encode());
                return;
            }
        }
        let holding = |host: &dyn Host| self.held_gun(host).is_some();

        if event.pressed && holding(host) {
            match event.key {
                "key.keyboard.b" => {
                    let mut v = self.visuals.lock().unwrap();
                    v.att_menu_open = !v.att_menu_open;
                    return;
                }
                "key.keyboard.z" => {
                    let mut v = self.visuals.lock().unwrap();
                    if v.att_menu_open {
                        v.att_cursor = (v.att_cursor + 4) % 5;
                        return;
                    }
                }
                "key.keyboard.x" => {
                    let mut v = self.visuals.lock().unwrap();
                    if v.att_menu_open {
                        v.att_cursor = (v.att_cursor + 1) % 5;
                        return;
                    }
                }
                "key.keyboard.c" => {
                    let slot = {
                        let v = self.visuals.lock().unwrap();
                        if !v.att_menu_open {
                            None
                        } else {
                            Some(v.att_cursor)
                        }
                    };
                    if let Some(s) = slot {
                        let _ = host.net_send_to_server(proto::CH_INPUT, &Input::CycleAttachment(s).encode());
                        return;
                    }
                }
                _ => {}
            }
        }

        let input = match (event.key, event.pressed) {
            ("key.mouse.left", true) => {
                if !holding(host) {
                    return;
                }
                *self.trigger_down.lock().unwrap() = true;
                Input::TriggerDown
            }
            ("key.mouse.left", false) => {
                let mut down = self.trigger_down.lock().unwrap();
                if !*down {
                    return;
                }
                *down = false;
                Input::TriggerUp
            }
            ("key.mouse.right", true) => {
                if !holding(host) {
                    return;
                }
                *self.aim_down.lock().unwrap() = true;
                self.visuals.lock().unwrap().vm.set_aim(true);
                Input::AimDown
            }
            ("key.mouse.right", false) => {
                let mut down = self.aim_down.lock().unwrap();
                if !*down {
                    return;
                }
                *down = false;
                self.visuals.lock().unwrap().vm.set_aim(false);
                Input::AimUp
            }
            ("key.keyboard.r", true) if holding(host) => Input::Reload,
            ("key.keyboard.v", true) if holding(host) => Input::CycleMode,
            _ => return,
        };
        let _ = host.net_send_to_server(proto::CH_INPUT, &input.encode());
    }

    fn wheel(&self, host: &mut dyn Host, event: &mut WheelEvent) -> Flow {
        if !host.window() || !host.playing() {
            return Flow::Continue;
        }
        let Some(g) = self.held_gun(host) else {
            return Flow::Continue;
        };
        let def = &self.guns_def[g];
        let mut v = self.visuals.lock().unwrap();
        if v.vm.zoom_eased() <= 0.2 {
            return Flow::Continue;
        }
        let mods = Attachments::from_array(v.meta.att).compute(&def.data);
        if mods.max_zoom <= mods.min_zoom + 0.05 {
            return Flow::Continue;
        }
        let min_z = mods.min_zoom as f32;
        let max_z = mods.max_zoom as f32;
        let cur = v.zoom_target.unwrap_or(min_z.max(def.ads.zoom_factor)).clamp(min_z, max_z);
        let factor = if event.steps > 0.0 {
            1.25f32
        } else if event.steps < 0.0 {
            0.8f32
        } else {
            1.0
        };
        v.zoom_target = Some((cur * factor).clamp(min_z, max_z));
        Flow::Cancel
    }

    fn interaction_key(&self, host: &mut dyn Host, event: &mut InteractionKeyEvent) -> Flow {
        if host.window() && (
            ((event.button == 0 || event.button == 1) && self.held_gun(host).is_some())
            || (event.button == 1 && Self::held_grenade(host).is_some())
        ) {
            event.swing_hand = false;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn net_from_client(&self, _host: &mut dyn Host, event: &mut NetFromClientEvent) {
        if event.channel == CH_GRENADE_INPUT {
            if let Some(input) = GrenadeInput::decode(event.data) {
                let mut pending = self.grenade_inputs.lock().unwrap();
                let queue = pending.entry(event.player).or_default();
                if queue.len() < 8 {
                    queue.push((input, SERVER_TICKS.load(Ordering::Relaxed)));
                }
            }
            return;
        }
        if event.channel != proto::CH_INPUT {
            return;
        }
        let Some(input) = Input::decode(event.data) else { return };
        let mut pending = self.pending.lock().unwrap();
        let queue = pending.entry(event.player).or_default();
        if queue.len() < 16 {
            queue.push(input);
        }
    }

    fn inventory_tick(&self, host: &mut dyn Host, event: &mut InventoryTickEvent) {
        if event.selected {
            if let Some(p) = host.acting_player() {
                self.selected_slots.lock().unwrap().insert(p.uuid, event.slot);
                if !self.lock_queries.lock().unwrap().is_empty()
                    && host
                        .carried_stack(event.slot)
                        .is_none_or(|st| self.gun_index(&st.item).is_none())
                {
                    self.clear_player_lock_query(p.uuid);
                }
            }
            self.step_grenade_input(host, event.slot);
            self.server_step(host, event.slot);
        }
    }

    fn use_item(&self, host: &mut dyn Host, event: &mut UseItemEvent<'_>) -> Flow {
        if &*event.stack.item == "sbw:ammo_box" {
            self.handle_ammo_box_use(host);
            return Flow::Cancel;
        }
        if grenade_kind_for(&event.stack.item).is_some() {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if &*event.stack.item == "sbw:ammo_box" {
            self.handle_ammo_box_use(host);
            return Flow::Cancel;
        }
        if grenade_kind_for(&event.stack.item).is_some() {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn tooltip(&self, host: &dyn Host, event: &mut TooltipEvent<'_>) {
        if &*event.stack.item == "sbw:ammo_box" {
            let c = read_box_counts(host, event.stack);
            event.lines.push((Text::literal(format!("Tabanca: {} | Tufek: {}", c[0], c[1])), 0xFF_AA_AA_AA));
            event.lines.push((Text::literal(format!("Pompali: {} | Keskin: {} | Agir: {}", c[2], c[3], c[4])), 0xFF_AA_AA_AA));
            event.lines.push((Text::literal("Sag tik: mermi al | Egil+Sag tik: mermi doldur"), 0xFF_55_FF_55));
        } else if &*event.stack.item == "sbw:creative_ammo_box" {
            event.lines.push((Text::literal("Envanterde varken tum silahlara sinirsiz mermi saglar"), 0xFF_FF_AA_00));
        } else if let Some(gk) = grenade_kind_for(&event.stack.item) {
            let p = OrdnanceParams::for_grenade(gk);
            if gk.is_smoke() {
                event.lines.push((Text::literal("Yogun sis perdesi olusturur"), 0xFF_CC_CC_CC));
            } else {
                event.lines.push((
                    Text::literal(format!(
                        "Patlama Hasari: {:.0} | Yaricap: {:.1}",
                        p.explosion_damage, p.explosion_radius
                    )),
                    0xFF_FF_AA_55,
                ));
            }
            event.lines.push((Text::literal("Sag tik: Firlat"), 0xFF_55_FF_55));
        } else if let Some(g) = self.gun_index(&event.stack.item) {
            let def = &self.guns_def[g];
            let st = read_gun_state(host, event.stack, &def.data);
            let mods = st.att.compute(&def.data);
            let cap_str = if def.data.no_magazine {
                "Yedekten".to_string()
            } else {
                format!("{}/{}", st.persisted.ammo, mods.capacity)
            };
            event.lines.push((
                Text::literal(format!(
                    "Hasar: {:.1} | RPM: {:.0} | Mermi: {}",
                    def.data.damage * f64::from(def.data.projectile_amount.max(1)),
                    def.data.rpm,
                    cap_str
                )),
                0xFF_CC_CC_CC,
            ));
            event.lines.push((
                Text::literal(format!(
                    "Seviye {} ({}/{} XP)",
                    st.prog.level,
                    st.prog.xp,
                    GunProgression::xp_needed(st.prog.level)
                )),
                0xFF_55_FF_55,
            ));
            event.lines.push((
                Text::literal(format!(
                    "Takilar: {} | {} | {}",
                    Attachments::part_name(0, st.att.scope),
                    Attachments::part_name(1, st.att.barrel),
                    Attachments::part_name(2, st.att.magazine)
                )),
                0xFF_88_CC_FF,
            ));
            event.lines.push((Text::literal("B: Taki Menusu | R: Doldur | V: Mod"), 0xFF_88_88_88));
        }
    }

    fn item_bar(&self, host: &dyn Host, event: &mut ItemBarEvent<'_>) {
        let Some(g) = self.gun_index(&event.stack.item) else {
            return;
        };
        let def = &self.guns_def[g];
        if def.data.no_magazine {
            return;
        }
        let st = read_gun_state(host, event.stack, &def.data);
        let mods = st.att.compute(&def.data);
        let cap = mods.capacity.max(1);
        let ratio = (st.persisted.ammo as f32 / cap as f32).clamp(0.0, 1.0);
        let w = if st.persisted.ammo == 0 {
            0
        } else {
            ((ratio * 13.0).round() as i32).clamp(1, 13)
        };
        let color = if ratio > 0.5 {
            0x55_FF_55
        } else if ratio > 0.25 {
            0xFF_FF_55
        } else {
            0xFF_55_55
        };
        *event.bar = Some((w, color));
    }

    fn level_tick_post(&self, host: &mut dyn Host, event: &mut LevelTickPostEvent<'_>) {
        if host.window() {
            return;
        }
        self.report_hits(host);
        self.step_bullets(host, event.dimension);
        self.step_ordnances(host, event.dimension);
    }

    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent) {
        if !host.window() {
            return;
        }
        let at = host.player().map_or([0.0; 3], |p| [p.x, p.y, p.z]);
        match event.channel {
            c if c == proto::CH_STATE => {
                let Some(state) = State::decode(event.data) else { return };
                *self.hud.lock().unwrap() = Some(state);
                let gun = self.held_gun(host);
                let def = gun.map(|g| &self.guns_def[g]);
                let sounds = def.and_then(|d| d.sound_set(state.sound_key));
                let silenced = state.has_extra(EXTRA_SILENCED);
                let mut play = |sound: &str, volume: f32, pitch: f32| {
                    let _ = host.play_local_sound(sound, at, volume, pitch, 0);
                };
                if state.has(proto::FLAG_FIRED) {
                    let s_1p = sounds.and_then(|s| {
                        if silenced {
                            s.fire_1p_s.as_deref().or(s.fire_1p.as_deref())
                        } else {
                            s.fire_1p.as_deref()
                        }
                    });
                    match s_1p {
                        Some(snd) => play(snd, 1.0, 1.0),
                        None => play(SND_FIRE, 0.6, 1.8),
                    }
                    let (unit, kick_prof) = if let Some(g) = gun {
                        let def_g = &self.guns_def[g];
                        let data = &def_g.data;
                        let att = Attachments::from_array(self.visuals.lock().unwrap().meta.att);
                        let mods = att.compute(data);
                        let eff_ry = data.recoil_yaw * mods.recoil_y_scale;
                        let u = if eff_ry.abs() > 1e-12 {
                            (f64::from(state.recoil_yaw) / eff_ry).clamp(-1.0, 1.0)
                        } else {
                            0.0
                        };
                        let mut c = self.cam.lock().unwrap();
                        c.gun_idx = g;
                        c.active = true;
                        c.cam.on_shot(eff_ry, u);
                        let mut kp = def_g.kick;
                        if silenced {
                            kp.kick_z *= 0.85;
                            kp.shake_pitch *= 0.85;
                        }
                        (u as f32, kp)
                    } else {
                        (0.0, engine::viewmodel::KickProfile::default_rifle())
                    };
                    let mut v = self.visuals.lock().unwrap();
                    v.silenced = silenced;
                    v.vm.on_shot_profiled(unit, kick_prof);
                }
                if state.has(FLAG_BOLT) {
                    if let Some(snd) = sounds.and_then(|s| s.bolt.as_deref()) {
                        play(snd, 1.0, 1.0);
                    }
                    self.visuals.lock().unwrap().vm.on_bolt();
                }
                if state.has(proto::FLAG_DRY) {
                    play(SND_DRY, 0.8, 1.2);
                }
                if state.has(proto::FLAG_RELOAD_STARTED) {
                    let empty = state.has(FLAG_RELOAD_EMPTY);
                    let is_iter = def.is_some_and(|d| d.data.is_iterative_reload() && !(empty && d.data.has_clip_reload()));
                    let snd = sounds.and_then(|s| {
                        if is_iter {
                            if empty {
                                s.reload_prepare_empty.as_deref().or(s.reload_prepare.as_deref())
                            } else {
                                s.reload_prepare.as_deref().or(s.reload_prepare_load.as_deref())
                            }
                        } else if empty {
                            s.reload_empty.as_deref().or(s.reload_normal.as_deref()).or(s.reload_prepare.as_deref())
                        } else {
                            s.reload_normal.as_deref().or(s.reload_prepare.as_deref())
                        }
                    });
                    match snd {
                        Some(snd) => play(snd, 1.0, 1.0),
                        None => play(SND_RELOAD_START, 1.0, 1.0),
                    }
                    let mut v = self.visuals.lock().unwrap();
                    let dur = def.map_or(2.0, |d| {
                        let mods = Attachments::from_array(v.meta.att).compute(&d.data);
                        (d.data.reload_ticks_for(empty) as f64 * mods.reload_scale) as f32 / 20.0
                    });
                    v.vm.start_reload(dur, empty);
                }
                if state.has_extra(EXTRA_ITER_LOAD) {
                    if let Some(snd) = sounds.and_then(|s| s.reload_loop.as_deref().or(s.reload_prepare_load.as_deref())) {
                        play(snd, 1.0, 1.0);
                    } else {
                        play(SND_RELOAD_START, 0.5, 1.3);
                    }
                    self.visuals.lock().unwrap().vm.on_iter_load();
                }
                if state.has(proto::FLAG_RELOAD_DONE) {
                    if state.has_extra(EXTRA_ITER_FINISH)
                        && let Some(snd) = sounds.and_then(|s| s.reload_end.as_deref())
                    {
                        play(snd, 1.0, 1.0);
                    } else if sounds.is_none() {
                        play(SND_RELOAD_END, 1.0, 1.0);
                    }
                    self.visuals.lock().unwrap().vm.finish_reload();
                }
            }
            c if c == CH_META => {
                let Some(meta) = MetaMsg::decode(event.data) else { return };
                let mut v = self.visuals.lock().unwrap();
                v.meta = meta;
                v.zoom_target = None;
            }
            c if c == CH_SOUND => {
                let d = event.data;
                if d.len() != 25 && d.len() != 27 {
                    return;
                }
                let Some(def) = self.guns_def.get(d[0] as usize) else { return };
                let mut pos = [0.0f64; 3];
                for (i, p) in pos.iter_mut().enumerate() {
                    let mut b = [0u8; 8];
                    b.copy_from_slice(&d[1 + i * 8..9 + i * 8]);
                    *p = f64::from_be_bytes(b);
                }
                if !pos.iter().all(|c| c.is_finite()) {
                    return;
                }
                let sound_key = if d.len() == 27 { d[25] } else { 0 };
                let silenced = d.len() == 27 && d[26] != 0;
                let dist = (0..3).map(|i| (pos[i] - at[i]).powi(2)).sum::<f64>().sqrt();
                let delay = ((dist / 17.0) as i32).clamp(0, 1200);
                let r = if silenced { def.sound_radius * 0.45 } else { def.sound_radius };
                let list: Vec<(&str, f32)> = match def.sound_set(sound_key) {
                    Some(s) if silenced => [
                        s.fire_3p_s.as_deref().or(s.fire_3p.as_deref()).map(|n| (n, r * 0.4)),
                        s.far_s.as_deref().or(s.far.as_deref()).map(|n| (n, r * 0.7)),
                        s.veryfar_s.as_deref().or(s.veryfar.as_deref()).map(|n| (n, r)),
                    ]
                    .into_iter()
                    .flatten()
                    .collect(),
                    Some(s) => [
                        s.fire_3p.as_deref().map(|n| (n, r * 0.4)),
                        s.far.as_deref().map(|n| (n, r * 0.7)),
                        s.veryfar.as_deref().map(|n| (n, r)),
                    ]
                    .into_iter()
                    .flatten()
                    .collect(),
                    None => vec![(SND_FIRE, 1.0)],
                };
                for (sound, volume) in list {
                    if dist < f64::from(volume) * 16.0 {
                        let _ = host.play_local_sound(sound, pos, volume, 1.0, delay);
                    }
                }
            }
            c if c == CH_TRACER => {
                let Some(msg) = TracerMsg::decode(event.data) else { return };
                let first = msg.flags & TRACER_FIRST != 0;
                let is_self = msg.flags & TRACER_SELF != 0;
                let special = msg.flags & TRACER_SPECIAL != 0;
                let mut v = self.visuals.lock().unwrap();
                if v.tracers.len() >= MAX_CLIENT_TRACERS {
                    v.tracers.remove(0);
                }
                v.tracers.push(ClientTracer {
                    from: msg.from,
                    to: msg.to,
                    first,
                    is_self,
                    special,
                    age: 0.0,
                    ttl: TRACER_TTL_SECS,
                });
                if first && !is_self && !special {
                    if v.flashes.len() >= MAX_CLIENT_FLASHES {
                        v.flashes.remove(0);
                    }
                    let seed = v.vm.flash_seed ^ (msg.from[0].to_bits() as u32) ^ (msg.from[2].to_bits() as u32);
                    v.flashes.push(WorldFlash { pos: msg.from, age: 0.0, ttl: FLASH_TTL_SECS, seed });
                }
            }
            c if c == CH_HIT => {
                let (head, killed) = match event.data {
                    [h, k] => (*h != 0, *k != 0),
                    _ => return,
                };
                *self.hit_marker.lock().unwrap() = Some((Instant::now(), head, killed));
                if killed {
                    let _ = host.play_local_sound(SND_KILL, at, 0.85, 1.25, 0);
                    let _ = host.play_local_sound(SND_HIT, at, 0.50, 0.85, 0);
                } else if head {
                    let _ = host.play_local_sound(SND_HIT, at, 0.90, 1.85, 0);
                    let _ = host.play_local_sound(SND_KILL, at, 0.35, 1.75, 0);
                } else {
                    let _ = host.play_local_sound(SND_HIT, at, 0.75, 1.15, 0);
                }
            }
            c if c == CH_ORDNANCE => {
                if let Some(snaps) = decode_ordnance_batch(event.data) {
                    hud_draw::update_grenade_models(&snaps);
                    self.visuals.lock().unwrap().ordnance = snaps;
                }
            }
            c if c == CH_LOCK => {
                if let Some(lk) = LockMsg::decode(event.data) {
                    self.visuals.lock().unwrap().lock_msg = lk;
                }
            }
            c if c == CH_BLAST => {
                let Some(bl) = BlastMsg::decode(event.data) else { return };
                let dist = (0..3).map(|i| (bl.pos[i] - at[i]).powi(2)).sum::<f64>().sqrt();
                let delay = ((dist / 17.0) as i32).clamp(0, 1200);
                let (snd, vol) = match bl.kind {
                    2 => {
                        if dist < 24.0 {
                            ("sbw:huge_explosion_close", 4.0f32)
                        } else if dist < 64.0 {
                            ("sbw:huge_explosion_far", 6.0f32)
                        } else {
                            ("sbw:huge_explosion_very_far", 8.0f32)
                        }
                    }
                    1 => {
                        if dist < 20.0 {
                            ("sbw:explosion_close", 3.5f32)
                        } else if dist < 56.0 {
                            ("sbw:explosion_far", 5.0f32)
                        } else {
                            ("sbw:explosion_very_far", 7.0f32)
                        }
                    }
                    0 => {
                        if dist < 16.0 {
                            ("sbw:mini_explosion", 2.5f32)
                        } else if dist < 48.0 {
                            ("sbw:explosion_far", 4.0f32)
                        } else {
                            ("sbw:explosion_very_far", 6.0f32)
                        }
                    }
                    _ => ("sbw:smoke_grenade_release", 2.0f32),
                };
                if dist < 240.0 {
                    let _ = host.play_local_sound(snd, bl.pos, vol, 1.0, delay);
                }
            }
            _ => {}
        }
    }

    fn frame(&self, host: &mut dyn Host, event: &mut FrameEvent) {
        if !host.window() {
            return;
        }
        let dt_secs = event.elapsed.as_secs_f32().clamp(0.0, 0.25);
        let (rx_scale, zoom_eased) = {
            let mut v = self.visuals.lock().unwrap();
            let (prof, mods_rx) = if let Some(g) = v.gun_idx {
                let def = &self.guns_def[g];
                let mods = Attachments::from_array(v.meta.att).compute(&def.data);
                let mut p = def.ads_for_scope(v.meta.att[0]);
                p.ads_in_secs *= mods.ads_scale;
                p.ads_out_secs *= mods.ads_scale;
                (p, mods.recoil_x_scale)
            } else {
                (self.guns_def[0].ads, 1.0)
            };
            v.vm.step(dt_secs, &prof);
            v.lock_pulse_t = (v.lock_pulse_t + dt_secs).rem_euclid(std::f32::consts::TAU);
            for tr in &mut v.tracers {
                tr.age += dt_secs;
            }
            v.tracers.retain(|tr| tr.age < tr.ttl);
            for fl in &mut v.flashes {
                fl.age += dt_secs;
            }
            v.flashes.retain(|fl| fl.age < fl.ttl);
            (mods_rx, v.vm.zoom_eased())
        };

        let mut c = self.cam.lock().unwrap();
        if !c.active {
            self.visuals.lock().unwrap().fire_spread_hud = 0.0;
            return;
        }
        let dt = (event.elapsed.as_secs_f64() * 20.0).clamp(0.0, 5.0);
        let data = &self.guns_def[c.gun_idx.min(self.guns_def.len() - 1)].data;
        let (weight, recoil_x) = (data.weight, data.recoil_x * rx_scale);
        let pose = if host.sneaking() { Pose::Crouching } else { Pose::Standing };
        let kick = c.cam.frame_scaled(dt, pose, weight, recoil_x, 1.0, f64::from(zoom_eased));
        let cam = c.cam;
        let fs = cam.fire_spread;
        if cam.fire_recoil_time <= 0.0
            && cam.fire_pos_timer <= 0.0
            && cam.recoil_horizon.abs() < 1e-4
            && cam.recoil_force < 1e-4
            && cam.fire_spread < 1e-4
        {
            c.active = false;
        }
        drop(c);
        self.visuals.lock().unwrap().fire_spread_hud = fs;
        if kick.yaw != 0.0 || kick.pitch_up != 0.0 {
            wb::add_camera_kick(kick.yaw, kick.pitch_up);
        }
    }

    fn zoom(&self, host: &dyn Host, _event: &mut ZoomEvent) -> Option<NativeZoom> {
        if !host.window() || !host.playing() {
            return None;
        }
        let v = self.visuals.lock().unwrap();
        if v.gun_idx.is_none() {
            // Araç nişancısı sağ tıkla zoom (HMG 2.5x, TOW 4x, roket 2x).
            let f = wb::feed().filter(|f| f.armed_seat && wb::aim_held())?;
            let factor = match f.weapon { 1 => 2.5, 2 => 4.0, _ => 2.0 };
            return Some(NativeZoom { factor, smooth: true, turn: 1.0 / factor });
        }
        let g = v.gun_idx?;
        let def = &self.guns_def[g];
        let mods = Attachments::from_array(v.meta.att).compute(&def.data);
        let min_z = mods.min_zoom as f32;
        let max_z = mods.max_zoom as f32;
        let target = v.zoom_target.unwrap_or(min_z.max(def.ads.zoom_factor)).clamp(min_z.max(1.0), max_z.max(1.25));
        let (factor, turn) = v.vm.zoom_params_for(target)?;
        Some(NativeZoom { factor, smooth: false, turn })
    }

    fn render_hand(&self, host: &dyn Host, event: &mut RenderHandEvent<'_>) -> Flow {
        if !host.window() || event.hand != Hand::Main {
            return Flow::Continue;
        }
        if let Some((true, _)) = self.client_scope_state(host) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn render_hand_pose(&self, host: &dyn Host, event: &mut RenderHandPoseEvent<'_>) {
        if !host.window() || event.hand != Hand::Main {
            return;
        }
        if let Some((_, started)) = *self.client_grenade.lock().unwrap() {
            // Dolum suresi sunucudaki GRENADE_CHARGE_TICKS (20 tick/sn) ile ayni.
            let c = (started.elapsed().as_secs_f32() * 20.0 / GRENADE_CHARGE_TICKS as f32).min(1.0);
            let c = c * c * (3.0 - 2.0 * c);
            event.z += 0.35 * c;
            event.y += 0.10 * c;
            event.pitch += 25.0 * c; // DOGRULANMADI: isaret oyunda kontrol edilecek
            return;
        }
        let Some(g) = event.stack.as_ref().and_then(|s| self.gun_index(&s.item)) else {
            return;
        };
        let v = self.visuals.lock().unwrap();
        let prof = self.guns_def[g].ads_for_scope(v.meta.att[0]);
        let pose = v.vm.hand_pose(&prof);
        event.x += pose.x;
        event.y += pose.y;
        event.z += pose.z;
        event.pitch += pose.pitch;
        event.yaw += pose.yaw;
        event.roll += pose.roll;
        event.scale *= pose.scale;
        if self.guns_def[g].id == "bocek"
            && let Some(started) = v.bow_draw_started
        {
            let draw = (started.elapsed().as_secs_f32() * 20.0 / BOW_DRAW_TICKS as f32).min(1.0);
            event.z += 0.19 * draw;
            event.y += 0.045 * draw;
        }
    }

    fn camera_shake(&self, host: &dyn Host, event: &mut CameraShakeEvent<'_>) {
        if !host.window() || !host.playing() {
            return;
        }
        let s = self.visuals.lock().unwrap().vm.camera_shake();
        event.shake.pitch += s.pitch;
        event.shake.yaw += s.yaw;
        event.shake.roll += s.roll;
    }

    fn gui_layer_pre(&self, host: &mut dyn Host, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        if host.window()
            && event.layer == "minecraft:crosshair"
            && (self.held_gun(host).is_some() || wb::feed().is_some_and(|f| f.armed_seat))
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn gui_layer_post(&self, host: &mut dyn Host, event: &mut GuiLayerPostEvent<'_>) {
        if !host.window() || event.layer != "minecraft:crosshair" {
            return;
        }
        let Some(g) = self.held_gun(host) else {
            if let Some(f) = wb::feed().filter(|f| f.armed_seat) {
                if wb::aim_held() && f.weapon == 2 {
                    hud_draw::draw_scope_overlay(host, &mut *event.batch);
                } else if wb::aim_held() {
                    hud_draw::draw_red_dot(host, &mut *event.batch);
                    hud_draw::draw_tactical_crosshair(host, &mut *event.batch, 3.0, 1.0);
                } else {
                    hud_draw::draw_tactical_crosshair(host, &mut *event.batch, 7.0, 1.0);
                }
                let marker = *self.hit_marker.lock().unwrap();
                hud_draw::draw_hitmarker(host, &mut *event.batch, marker);
            }
            return;
        };
        let def = &self.guns_def[g];
        let (zoom_eased, att_scope, kick_z, fire_sp, lock_msg, lock_pulse_t) = {
            let v = self.visuals.lock().unwrap();
            (
                v.vm.zoom_eased(),
                v.meta.att[0],
                v.vm.kick_z,
                v.fire_spread_hud,
                v.lock_msg,
                v.lock_pulse_t,
            )
        };
        let scoped = self.client_scope_state(host).is_some_and(|(s, _)| s);
        if scoped {
            hud_draw::draw_scope_overlay(host, &mut *event.batch);
        } else {
            if !def.hide_crosshair_when_zoom || zoom_eased < 0.45 {
                let alpha = if def.hide_crosshair_when_zoom {
                    1.0 - (zoom_eased / 0.45).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let base_gap = (def.data.spread * 1.1).clamp(3.5, 11.0) as f32;
                let kick_gap = kick_z * 48.0 + (fire_sp as f32) * 3.5;
                let zoom_shrink = if def.hide_crosshair_when_zoom {
                    1.0 - 0.35 * zoom_eased
                } else {
                    1.0 - 0.45 * zoom_eased
                };
                let gap = ((base_gap + kick_gap) * zoom_shrink).clamp(3.0, 26.0);
                hud_draw::draw_tactical_crosshair(host, &mut *event.batch, gap, alpha);
            }
            if zoom_eased > 0.62 && att_scope == 1 {
                hud_draw::draw_red_dot(host, &mut *event.batch);
            }
        }
        if lock_msg.state > 0 {
            let pulse = (lock_pulse_t * 14.0).sin() * 0.5 + 0.5;
            hud_draw::draw_lock_indicator(host, &mut *event.batch, lock_msg, pulse);
        }
        let marker = *self.hit_marker.lock().unwrap();
        hud_draw::draw_hitmarker(host, &mut *event.batch, marker);
    }

    fn movement_input(&self, host: &dyn Host, event: &mut MovementInputEvent) {
        if !host.window() || !host.playing() {
            return;
        }
        let e = self.visuals.lock().unwrap().vm.zoom_eased();
        if e > 0.05 && self.held_gun(host).is_some() {
            let s = 1.0 - 0.35 * e;
            event.forward *= s;
            event.strafe *= s;
        }
    }

    fn world_primitives(&self, host: &dyn Host, event: &mut WorldPrimitivesEvent<'_>) {
        if !host.window() || !host.playing() {
            return;
        }
        let (yaw, pitch) = host
            .camera()
            .map(|c| (c.yaw, c.pitch))
            .or_else(|| host.player().map(|p| (p.yaw, p.pitch)))
            .unwrap_or((0.0, 0.0));
        let (fwd, right, up) = camera_basis(yaw, pitch);
        let cam = v3(event.camera);

        let (tracers, flashes, ordnance, lock_msg, flash_alpha, flash_seed, muzzle_off, flare_size) = {
            let v = self.visuals.lock().unwrap();
            let raw_alpha = if v.gun_idx.is_some_and(|index| matches!(self.guns_def[index].id.as_str(), "bocek" | "taser")) {
                0.0
            } else {
                v.vm.flash_alpha()
            };
            let alpha = if v.silenced { raw_alpha * 0.25 } else { raw_alpha };
            let (moff, fsz) = match v.gun_idx {
                Some(g) => {
                    let def = &self.guns_def[g];
                    let prof = def.ads_for_scope(v.meta.att[0]);
                    (Some(v.vm.muzzle_camera_offset(&prof)), def.flare_size)
                }
                None => (None, 0.35),
            };
            (
                v.tracers.clone(),
                v.flashes.clone(),
                v.ordnance.clone(),
                (v.lock_msg.state > 0).then_some(v.lock_msg),
                alpha,
                v.vm.flash_seed,
                moff,
                fsz,
            )
        };

        hud_draw::draw_ordnance_primitives(event.primitives, &ordnance, lock_msg);

        let muzzle_world = muzzle_off.map(|m| {
            arr(cam + right * f64::from(m[0]) + up * f64::from(m[1]) + fwd * f64::from(m[2]))
        });

        if flash_alpha > 0.0
            && let Some(mpos) = muzzle_world
        {
            push_flash_star(event.primitives, mpos, right, up, fwd, flash_alpha, flash_seed, true, flare_size);
        }

        for fl in &flashes {
            let a = (1.0 - (fl.age / fl.ttl).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            push_flash_star(event.primitives, fl.pos, right, up, fwd, a, fl.seed, false, 0.35);
        }

        for tr in &tracers {
            let u = (tr.age / tr.ttl).clamp(0.0, 1.0);
            let alpha = ((1.0 - u) * (1.0 - u) * 235.0) as u32;
            if alpha < 8 {
                continue;
            }
            let mut from_v = v3(tr.from);
            let to_v = v3(tr.to);
            if tr.is_self && tr.first && (from_v - cam).length() < 0.75
                && let (Some(mpos), Some(m)) = (muzzle_world, muzzle_off)
            {
                if (to_v - cam).length() > 2.2 {
                    from_v = v3(mpos);
                } else {
                    from_v = cam + right * f64::from(m[0] * 0.3) + up * f64::from(m[1] * 0.3) + fwd * 0.35;
                }
            }
            let tail = f64::from((u * 0.65).clamp(0.0, 0.85));
            let seg_start = from_v + (to_v - from_v) * tail;
            let a_outer = (alpha / 2).max(4);
            let (core, edge) = if tr.special { (0xD8_EFFF, 0x70_B0D0) } else { (0xFF_E066, 0xFF_9922) };
            event.primitives.line(arr(seg_start), tr.to, (alpha << 24) | core, 2.2);
            event.primitives.line(arr(seg_start), tr.to, (a_outer << 24) | edge, 1.2);
        }
    }

    fn hud(&self, host: &mut dyn Host, event: &mut HudEvent) {
        if let Some(feed) = wb::feed() {
            let name = wb::player_name();
            let name = if name.is_empty() { "Sen" } else { name.as_str() };
            hud_draw::draw_seat_list(host, &mut *event.batch, feed.seat, feed.seat_count, feed.armed_mask, name);
            if feed.armed_seat {
                let now = SERVER_TICKS.load(Ordering::Relaxed);
                let w = self.turret.lock().unwrap();
                let (name, status, reload) = match feed.weapon {
                    1 => ("12.7 mm Agir Makineli", "Mermi: sinirsiz".to_owned(), None),
                    2 if now >= w.tow_ready_at => ("TOW Fuze", "1/1 hazir".to_owned(), None),
                    2 => {
                        let left = w.tow_ready_at - now;
                        ("TOW Fuze", format!("Dolduruluyor {:.1} sn", left as f32 / 20.0),
                            Some(1.0 - left as f32 / TOW_RELOAD_TICKS as f32))
                    }
                    _ if w.rocket_tubes == 0 => {
                        let left = w.rocket_reload_until.saturating_sub(now);
                        ("Roketatar", format!("Dolduruluyor {:.1} sn", left as f32 / 20.0),
                            Some(1.0 - left as f32 / ROCKET_RELOAD_TICKS as f32))
                    }
                    _ => ("Roketatar", format!("Roket: {}/{}", w.rocket_tubes, ROCKET_TUBES), None),
                };
                hud_draw::draw_vehicle_ammo(host, &mut *event.batch, name, &status, reload);
            }
        }
        let Some(g) = self.held_gun(host) else {
            return;
        };
        let def = &self.guns_def[g];
        let (zoom_eased, zoom_target, meta, att_open, att_cursor, lock_state) = {
            let v = self.visuals.lock().unwrap();
            (
                v.vm.zoom_eased(),
                v.zoom_target,
                v.meta,
                v.att_menu_open,
                v.att_cursor,
                v.lock_msg.state,
            )
        };
        let att = Attachments::from_array(meta.att);
        let mods = att.compute(&def.data);

        let mut text = match *self.hud.lock().unwrap() {
            Some(s) => {
                let mode_str = def.mode_label(s.mode, s.mode_idx);
                let res_str = if s.reserve == u32::MAX {
                    "∞".to_string()
                } else {
                    s.reserve.to_string()
                };
                let mut t = if def.data.no_magazine {
                    format!("{}  [{}]", res_str, mode_str)
                } else if s.has(proto::FLAG_RELOADING) {
                    format!("RELOAD {}/{} ({}) [{}]", s.ammo, s.capacity, res_str, mode_str)
                } else {
                    format!("{} / {} ({})  [{}]", s.ammo, s.capacity, res_str, mode_str)
                };
                if s.has(FLAG_OVERHEAT) {
                    t.push_str("  OVERHEAT!");
                } else if s.heat > 0 {
                    t.push_str(&format!("  {}%", s.heat));
                }
                t.push_str(&format!("  Lv.{}", meta.level));
                t
            }
            None => format!("-- / --  Lv.{}", meta.level),
        };
        if zoom_eased > 0.2 {
            let min_z = mods.min_zoom as f32;
            let max_z = mods.max_zoom as f32;
            let z = zoom_target.unwrap_or(min_z.max(def.ads.zoom_factor)).clamp(min_z.max(1.0), max_z.max(1.25));
            text.push_str(&format!("  {z:.1}x"));
        }
        if lock_state == 2 {
            text.push_str("  [LOCKED]");
        } else if lock_state == 1 {
            text.push_str("  [LOCKING]");
        }
        let marker = *self.hit_marker.lock().unwrap();
        if let Some((at, head, killed)) = marker
            && at.elapsed().as_millis() < 400
        {
            text.push_str(if killed {
                "  KILL"
            } else if head {
                "  HEADSHOT"
            } else {
                "  HIT"
            });
        }
        let w = host.text_width(&text) + 8.0;
        let h = 14.0;
        let (x, y) = event.corners.place(Corner::BottomRight, w, h);
        host.fill(&mut *event.batch, [x, y, w, h], 0x7800_0000);
        let color = if marker.is_some_and(|(at, _, _)| at.elapsed().as_millis() < 400) {
            0xFF_55_55
        } else {
            0xFF_FF_FF
        };
        host.text(&mut *event.batch, &text, [x + 4.0, y + 3.0], color, true);

        if att_open {
            let any_sup = def.supported_att.iter().any(|s| s.len() > 1);
            let mut lines = vec![
                format!("Silah Lv.{} ({}/{} XP)", meta.level, meta.xp, GunProgression::xp_needed(meta.level)),
            ];
            for slot in 0..5u8 {
                let mark = if slot == att_cursor { ">" } else { " " };
                let sup = def.supported_att[slot as usize].len() > 1;
                let part = if sup {
                    Attachments::part_name(slot, att.get(slot))
                } else {
                    "- (Desteklemiyor)"
                };
                lines.push(format!("{mark} {}: {part}", Attachments::slot_name(slot)));
            }
            if !any_sup {
                lines.push("Bu silah eklenti desteklemiyor".to_string());
            } else {
                lines.push("[Z/X: Slot] [C: Degistir] [B: Kapat]".to_string());
            }
            let box_w = lines.iter().map(|l| host.text_width(l)).fold(150.0f32, f32::max) + 12.0;
            let box_h = lines.len() as f32 * 11.0 + 8.0;
            let (bx, by) = event.corners.place(Corner::TopLeft, box_w, box_h);
            host.fill(&mut *event.batch, [bx, by, box_w, box_h], 0xA000_0000);
            for (i, line) in lines.iter().enumerate() {
                let is_slot_row = (1..=5).contains(&i);
                let row_sup = !is_slot_row || def.supported_att[i - 1].len() > 1;
                let lc = if i == 0 {
                    0x55_FF_55
                } else if i as u8 == att_cursor + 1 {
                    if row_sup { 0xFF_DD_55 } else { 0x99_88_55 }
                } else if !row_sup || i == lines.len() - 1 {
                    0x88_88_88
                } else {
                    0xFF_FF_FF
                };
                host.text(&mut *event.batch, line, [bx + 6.0, by + 5.0 + i as f32 * 11.0], lc, true);
            }
        }
    }
}
