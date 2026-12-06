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

pub fn update(snapshots: impl IntoIterator<Item = GrenadeModelSnapshot>) {
    let now = Instant::now();
    let mut cache = MODELS.lock().unwrap();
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

impl Game<'_> {
    pub(super) fn sbw_draw_grenade_models(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        let instances: Vec<_> = {
            let cache = MODELS.lock().unwrap();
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

        let range = 64.0 * self.view_scale();
        let extent = glam::DVec3::splat(0.25);
        self.mark_entity(out.len(), "minecraft:item_display");
        for (position, snapshot) in instances {
            if !self.entity_in_view(camera, position, range, position - extent, position + extent) {
                continue;
            }
            let velocity = glam::Vec3::from_array(snapshot.velocity);
            let rotation = if !snapshot.smoking && velocity.length_squared() > 0.0025 {
                glam::Quat::from_rotation_arc(glam::Vec3::Y, velocity.normalize())
            } else {
                glam::Quat::IDENTITY
            };
            let pose = glam::Mat4::from_rotation_translation(rotation, (position - camera).as_vec3());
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
}
