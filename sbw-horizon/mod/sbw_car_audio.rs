use std::sync::Mutex;
use std::time::{Duration, Instant};
use super::Game;
use horizon_client::mobs::sbw_vehicle_defs::vehicle;

static ENGINE_CLIP: Mutex<Option<(u32, Instant)>> = Mutex::new(None);

impl Game<'_> {
    pub(super) fn sbw_car_audio_frame(&mut self) {
        if !self.native_window() {
            return;
        }
        let car = self.riding.and_then(|id| {
            self.mobs.iter().find(|mob| {
                mob.id == id && !mob.removed && vehicle(&mob.kind.id).is_some()
            })
        });
        let mut clip = ENGINE_CLIP.lock().unwrap();
        let Some(car) = car else {
            *clip = None;
            return;
        };
        let now = Instant::now();
        if clip.is_some_and(|(id, at)| id == car.id && now.duration_since(at) < Duration::from_millis(3410)) {
            return;
        }
        let Some(def) = vehicle(&car.kind.id) else {
            return;
        };
        if def.engine_sound.is_empty() || crate::game::sbw_world::client_broken(car.id) {
            return;
        }
        let id = car.id;
        let at = [car.position.x, car.position.y, car.position.z];
        if self.native_play_local_sound(def.engine_sound, at, 0.55, 1.0, 0) {
            *clip = Some((id, now));
        }
    }
}
