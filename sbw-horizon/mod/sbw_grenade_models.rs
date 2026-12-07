use super::Game;
use horizon_assets::item_model::DisplayContext;
use horizon_client::{items::ItemStack, mesher::Vertex};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(50);
const SNAPSHOT_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy)]
pub struct GrenadeModelSnapshot {
    pub id: u32,
    pub item: &'static str,
    pub position: [f64; 3],
    pub velocity: [f32; 3],
    pub smoking: bool,
}

struct ModelFrame {
    from: glam::DVec3,
    snapshot: GrenadeModelSnapshot,
}

#[derive(Default)]
struct ModelFrames {
    updated: Option<Instant>,
    entries: HashMap<u32, ModelFrame>,
}

static MODELS: Mutex<Option<ModelFrames>> = Mutex::new(None);
static SHELLS: Mutex<Option<ModelFrames>> = Mutex::new(None);
static ROCKETS: Mutex<Option<ModelFrames>> = Mutex::new(None);
static DRONES: Mutex<Option<ModelFrames>> = Mutex::new(None);
/// Sensör dronları (kaşif, radar, jammer, ışık): ayrı kanaldan gelir, sürü dronlarını ezmesin diye ayrı önbellek.
static SENSOR_DRONES: Mutex<Option<ModelFrames>> = Mutex::new(None);
/// Yere yerleştirilmiş patlayıcılar (item, ayak konumu, yaw derece); api her karede yazar.
static PLACED: Mutex<Vec<(&'static str, [f64; 3], f32)>> = Mutex::new(Vec::new());
/// Termal gözlük takılı oyuncular (göz konumu, yaw derece, pitch derece); 3. şahıs ve diğer oyuncularda çizilir.
static GOGGLES: Mutex<Vec<([f64; 3], f32, f32)>> = Mutex::new(Vec::new());

pub fn update_placed(list: Vec<(&'static str, [f64; 3], f32)>) {
    *PLACED.lock().unwrap() = list;
}

pub fn update_goggles(list: Vec<([f64; 3], f32, f32)>) {
    *GOGGLES.lock().unwrap() = list;
}

/// İstemci: boyut değişiminde veya dünyadan çıkışta hayalet modelleri temizler (G8).
pub fn clear_all() {
    *MODELS.lock().unwrap() = None;
    *SHELLS.lock().unwrap() = None;
    *ROCKETS.lock().unwrap() = None;
    *DRONES.lock().unwrap() = None;
    *SENSOR_DRONES.lock().unwrap() = None;
    PLACED.lock().unwrap().clear();
    GOGGLES.lock().unwrap().clear();
}

fn update_cache(slot: &Mutex<Option<ModelFrames>>, snapshots: impl IntoIterator<Item = GrenadeModelSnapshot>) {
    let now = Instant::now();
    let mut cache = slot.lock().unwrap();
    let mut frames = cache.take().unwrap_or_default();
    let elapsed = frames.updated.map(|updated| now.saturating_duration_since(updated));
    let progress = elapsed.map_or(1.0, |time| {
        (time.as_secs_f64() / SNAPSHOT_INTERVAL.as_secs_f64()).min(1.0)
    });
    if elapsed.is_some_and(|time| time > SNAPSHOT_TIMEOUT) {
        frames.entries.clear();
    }
    let entries: HashMap<_, _> = snapshots
        .into_iter()
        .map(|snapshot| {
            let from = frames.entries.get(&snapshot.id)
                .filter(|frame| frame.snapshot.item == snapshot.item)
                .map(|frame| frame.from.lerp(frame.snapshot.position.into(), progress))
                .unwrap_or_else(|| snapshot.position.into());
            (snapshot.id, ModelFrame { from, snapshot })
        })
        .collect();
    if !entries.is_empty() {
        *cache = Some(ModelFrames { updated: Some(now), entries });
    }
}

pub fn update(snapshots: impl IntoIterator<Item = GrenadeModelSnapshot>) {
    update_cache(&MODELS, snapshots);
}

pub fn update_shells(snapshots: impl IntoIterator<Item = GrenadeModelSnapshot>) {
    update_cache(&SHELLS, snapshots);
}

pub fn update_rockets(snapshots: impl IntoIterator<Item = GrenadeModelSnapshot>) {
    update_cache(&ROCKETS, snapshots);
}

pub fn update_sensor_drones(snapshots: impl IntoIterator<Item = GrenadeModelSnapshot>) {
    update_cache(&SENSOR_DRONES, snapshots);
}

pub fn update_drones(snapshots: impl IntoIterator<Item = GrenadeModelSnapshot>) {
    update_cache(&DRONES, snapshots);
}

impl Game<'_> {
    fn draw_model_cache(
        &self,
        slot: &Mutex<Option<ModelFrames>>,
        camera: glam::DVec3,
        out: &mut Vec<Vertex>,
        nose_axis: glam::Vec3,
        scale: f32,
        range_blocks: f64,
    ) {
        let instances: Vec<_> = {
            let cache = slot.lock().unwrap();
            let Some(frames) = cache.as_ref() else { return };
            let Some(elapsed) = frames.updated.map(|updated| updated.elapsed()) else { return };
            if elapsed > SNAPSHOT_TIMEOUT {
                return;
            }
            let progress = (elapsed.as_secs_f64() / SNAPSHOT_INTERVAL.as_secs_f64()).min(1.0);
            frames.entries.values().map(|frame| {
                (frame.from.lerp(frame.snapshot.position.into(), progress), frame.snapshot)
            }).collect()
        };

        let range = range_blocks * self.view_scale();
        let extent = glam::DVec3::splat(0.35 * f64::from(scale));
        self.mark_entity(out.len(), "minecraft:item_display");
        for (position, snapshot) in instances {
            if !self.entity_in_view(camera, position, range, position - extent, position + extent) {
                continue;
            }
            let velocity = glam::Vec3::from_array(snapshot.velocity);
            let rotation = if !snapshot.smoking && velocity.length_squared() > 0.0025 {
                glam::Quat::from_rotation_arc(nose_axis, velocity.normalize())
            } else {
                glam::Quat::IDENTITY
            };
            let pose = glam::Mat4::from_scale_rotation_translation(
                glam::Vec3::splat(scale),
                rotation,
                (position - camera).as_vec3(),
            );
            let stack = ItemStack::new(snapshot.item, 1);
            let state = self.resolve_item(&stack, DisplayContext::None, None, snapshot.id as i32);
            let light = self.world.light(
                position.x.floor() as i32,
                position.y.floor() as i32,
                position.z.floor() as i32,
            );
            self.submit_item_world(&state, pose, horizon_client::block_entity_render::vertex_light(light), out);
        }
    }

    /// Horizon item modellerini ilk çizimde bake eder (item_render.rs `bake`, model başına önbellek):
    /// binlerce parçalı araç ilk konduğunda takılmasın diye her karede bir modeli önceden bake/mesh eder.
    fn sbw_prewarm_models(&self) {
        static PREWARM: Mutex<Option<(Vec<String>, usize)>> = Mutex::new(None);
        let mut g = PREWARM.lock().unwrap();
        let (list, idx) = g.get_or_insert_with(|| {
            let mut list: Vec<String> = Vec::new();
            for def in horizon_client::mobs::sbw_vehicle_defs::all_vehicles() {
                list.push(def.model.to_owned());
                list.extend(def.parts.iter().map(|p| format!("{}_{}", def.model, p.name)));
                for t in def.turrets {
                    list.extend(t.yaw_part.iter().chain(t.pitch_part.iter()).map(|p| format!("{}_{p}", def.model)));
                }
            }
            for item in ["sbw:small_rocket_model", "sbw:rocket_incendiary", "sbw:rocket_poison", "sbw:rocket_smoke",
                "sbw:rocket_flash", "sbw:swarm_drone_model", "sbw:c4_placed", "sbw:claymore_placed", "sbw:blu_43_placed",
                "sbw:tm_62", "sbw:ptkm_1r", "sbw:cannon_shell_model"] {
                list.push(item.to_owned());
            }
            list.dedup();
            (list, 0)
        });
        let Some(item) = list.get(*idx) else { return };
        *idx += 1;
        let state = self.resolve_item(&ItemStack::new(item.as_str(), 1), DisplayContext::None, None, 0);
        let mut scratch: Vec<Vertex> = Vec::new();
        self.submit_item_world(&state, glam::Mat4::IDENTITY, horizon_client::block_entity_render::vertex_light(0), &mut scratch);
    }

    pub(super) fn sbw_draw_grenade_models(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        self.sbw_prewarm_models();
        self.draw_model_cache(&MODELS, camera, out, glam::Vec3::Y, 1.0, 64.0);
        // 3B top mermisi: cannon_shell.geo.json burnu -Y yönünde, uzak mesafeden görünür.
        self.draw_model_cache(&SHELLS, camera, out, glam::Vec3::NEG_Y, 1.35, 256.0);
        // small_rocket.geo burnu -Z (alev +Z kuyrukta). Dronlar FPV dron modeli (`sbw:drone`, önü -Z, araç ölçeği 1).
        self.draw_model_cache(&ROCKETS, camera, out, glam::Vec3::NEG_Z, 0.8, 256.0);
        self.draw_model_cache(&DRONES, camera, out, glam::Vec3::NEG_Z, 1.0, 160.0);
        self.draw_model_cache(&SENSOR_DRONES, camera, out, glam::Vec3::NEG_Z, 1.0, 256.0);
        let placed = PLACED.lock().unwrap().clone();
        if placed.is_empty() {
            return;
        }
        let range = 64.0 * self.view_scale();
        let extent = glam::DVec3::splat(0.6);
        self.mark_entity(out.len(), "minecraft:item_display");
        for (item, feet, yaw) in placed {
            let position = glam::DVec3::from_array(feet);
            if !self.entity_in_view(camera, position, range, position - extent, position + extent) {
                continue;
            }
            let pose = glam::Mat4::from_scale_rotation_translation(
                glam::Vec3::ONE,
                glam::Quat::from_rotation_y((-yaw).to_radians()),
                (position - camera).as_vec3(),
            );
            let state = self.resolve_item(&ItemStack::new(item, 1), DisplayContext::None, None, 0);
            let light = self.world.light(position.x.floor() as i32, (position.y + 0.2).floor() as i32, position.z.floor() as i32);
            self.submit_item_world(&state, pose, horizon_client::block_entity_render::vertex_light(light), out);
        }
        // Karakter dış görünüşü: termal gözlük takılı oyuncuların göz/kask önünde 3B gözlük modeli (1. şahısta kendini çizmez).
        let goggles = GOGGLES.lock().unwrap().clone();
        if !goggles.is_empty() {
            let g_range = 64.0 * self.view_scale();
            let g_ext = glam::DVec3::splat(0.4);
            let g_state = self.resolve_item(&ItemStack::new("sbw:thermal_imaging_goggles", 1), DisplayContext::None, None, 0);
            self.mark_entity(out.len(), "minecraft:item_display");
            for (eye_arr, yaw_deg, pitch_deg) in goggles {
                let eye = glam::DVec3::from_array(eye_arr);
                if (eye - camera).length_squared() < 0.20 {
                    continue;
                }
                let yr = f64::from(yaw_deg).to_radians();
                let pr = f64::from(pitch_deg).to_radians();
                let fwd = glam::DVec3::new(-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos());
                let pos = eye + fwd * 0.27;
                if !self.entity_in_view(camera, pos, g_range, pos - g_ext, pos + g_ext) {
                    continue;
                }
                let rot = glam::Quat::from_rotation_y((-yaw_deg).to_radians())
                    * glam::Quat::from_rotation_x(pitch_deg.to_radians());
                let pose = glam::Mat4::from_scale_rotation_translation(
                    glam::Vec3::splat(0.55),
                    rot,
                    (pos - camera).as_vec3(),
                );
                let light = self.world.light(pos.x.floor() as i32, pos.y.floor() as i32, pos.z.floor() as i32);
                self.submit_item_world(&g_state, pose, horizon_client::block_entity_render::vertex_light(light), out);
            }
        }
    }
}
