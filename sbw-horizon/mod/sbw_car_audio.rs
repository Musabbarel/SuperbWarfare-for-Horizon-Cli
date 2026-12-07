use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use super::Game;
use horizon_client::mobs::sbw_vehicle_defs::vehicle;

static ENGINE_CLIPS: Mutex<Option<HashMap<u32, Instant>>> = Mutex::new(None);
const CLIP_LEN: Duration = Duration::from_millis(3410);
const OTHER_RANGE_SQ: f64 = 64.0 * 64.0;

impl Game<'_> {
    pub(super) fn sbw_car_audio_frame(&mut self) {
        if !self.native_window() {
            return;
        }
        let now = Instant::now();
        let listener = self.player.as_ref().map(|p| [p.position.x, p.position.y, p.position.z]);
        let mut to_play: Vec<(u32, &'static str, [f64; 3], f32)> = Vec::new();
        {
            let mut guard = ENGINE_CLIPS.lock().unwrap();
            let clips = guard.get_or_insert_with(HashMap::new);
            clips.retain(|_, at| now.duration_since(*at) < Duration::from_secs(10));
            for mob in &self.mobs {
                if mob.removed || !mob.alive() {
                    continue;
                }
                let Some(def) = vehicle(&mob.kind.id) else {
                    continue;
                };
                if def.engine_sound.is_empty() || crate::game::sbw_world::client_broken(mob.id) {
                    continue;
                }
                let is_own = self.riding == Some(mob.id);
                let at = [mob.position.x, mob.position.y, mob.position.z];
                if !is_own {
                    let Some(lp) = listener else { continue };
                    let d2: f64 = (0..3).map(|i| (at[i] - lp[i]).powi(2)).sum();
                    if d2 > OTHER_RANGE_SQ {
                        continue;
                    }
                    // G2: Başkasının sürdüğü veya motoru/rotoru/pervanesi çalışan araç 3B motor sesi çalar.
                    let view = crate::game::sbw_world::client_view(mob.id);
                    let active = mob.extra.rider.is_some()
                        || view.speed.abs() > 0.03
                        || view.main_rotor_deg.abs() > 0.1
                        || view.prop_deg.abs() > 0.1;
                    if !active {
                        continue;
                    }
                }
                if clips.get(&mob.id).is_some_and(|at_t| now.duration_since(*at_t) < CLIP_LEN) {
                    continue;
                }
                to_play.push((mob.id, def.engine_sound, at, if is_own { 0.55 } else { 0.45 }));
            }
        }
        for (id, sound, at, vol) in to_play {
            if self.native_play_local_sound(sound, at, vol, 1.0, 0) {
                ENGINE_CLIPS
                    .lock()
                    .unwrap()
                    .get_or_insert_with(HashMap::new)
                    .insert(id, now);
            }
        }
    }
}
