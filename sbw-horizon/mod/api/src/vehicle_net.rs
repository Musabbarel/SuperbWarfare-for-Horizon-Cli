//! Araç ağı ve sensörleri (sunucu/istemci): termal, radar, sensör dronları, görsel durum, besleme ve girdi paketleri.
//! `lib.rs`'ten taşındı: `impl Mod` devamı (aynı durum ve yardımcılar, `use super::*`).

use super::*;

impl Mod {
    /// Sunucu: biniciler için termal kutuları (2 tickte bir, 96 blok) ve radar (10 tickte bir, 300 blok).
    /// Termal: yalnız görüş çizgisindeki ya da harici keşfedilmiş canlılar. Radar: yer altı hariç her şey; havadakiler
    /// ve keşfedilenler işaretli. Karıştırılan araçta ikisi de boş gider.
    pub(super) fn step_thermal(&self, host: &mut dyn Host, dimension: &str) {
        const THERMAL_QUERY: u32 = 0x5448_4C01;
        const RADAR_QUERY: u32 = 0x5241_4401;
        const RADAR_RANGE: f64 = 300.0;
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let (send_thermal, send_radar) = (now.is_multiple_of(2), now.is_multiple_of(10));
        let mut thermal_on = self.thermal_players.lock().unwrap();
        let mut radar_on = self.radar_players.lock().unwrap();
        let sens = self.sensors.lock().unwrap();
        let gmap = self.goggles.lock().unwrap();
        let looks = self.client_looks.lock().unwrap();
        for p in host.server_players() {
            if p.dimension != dimension {
                continue;
            }
            let (tq, rq) = (player_query(THERMAL_QUERY, p.uuid), player_query(RADAR_QUERY, p.uuid));
            let near = |c: [f64; 3], q: [f64; 3], r2: f64| (0..3).map(|i| (c[i] - q[i]).powi(2)).sum::<f64>() < r2;

            let radar_link = wb::radar_link_info(p.uuid).filter(|l| l.dimension == dimension);
            let frozen_radar = radar_link.as_ref().is_some_and(|l| l.mode == wb::RADAR_MODE_RANGE);
            let trigger_radar = radar_link.as_ref().is_some_and(|l| l.mode == wb::RADAR_MODE_TRIGGER);
            // Araç dışında ama Termal Gözlük takılı: yaya termal + FOV-sınırlı radar (harici keşfedilenler 360°).
            let Some(f) = wb::feed_for(p.uuid) else {
                let gs = gmap.get(&p.uuid).filter(|g| g.equipped);
                let Some(gs) = gs else {
                    if thermal_on.remove(&p.uuid) {
                        wb::remove_query(tq);
                    }
                    if radar_on.remove(&p.uuid) {
                        wb::remove_query(rq);
                    }
                    continue;
                };
                let owner_key = p.entity_id as u32;
                let eye_arr = [p.position[0], p.position[1] + 1.62, p.position[2]];
                let eye = v3(eye_arr);
                let (yaw, _pitch) = looks.get(&p.uuid).copied().unwrap_or((p.yaw, p.pitch));
                let yrad = f64::from(yaw).to_radians();
                let (fx, fz) = (-yrad.sin(), yrad.cos());
                let own_foot = |e: &wb::EntityInfo| {
                    e.entity_id == p.entity_id as u32 || e.player == Some(p.uuid)
                };

                if gs.vision > 0 {
                    wb::set_query_around(tq, dimension, eye_arr, 96.0);
                    thermal_on.insert(p.uuid);
                    if send_thermal {
                        let mut seen_ids = std::collections::HashSet::new();
                        let mut boxes: Vec<([f64; 3], [f64; 3])> = Vec::new();
                        // Mesafe modunda (3 sn snapshot): radar hedefleri canlı hareketini izlemez, son tarama yerinde sabit kalır.
                        if frozen_radar && let Some(rl) = radar_link.as_ref() {
                            for t in &rl.targets {
                                if t.player != Some(p.uuid) && t.entity_id != p.entity_id as u32 && seen_ids.insert(t.entity_id) {
                                    boxes.push((t.min, t.max));
                                }
                            }
                        }
                        if let Some(snap) = wb::snapshot(dimension) {
                            for e in &snap.entities {
                                if own_foot(e) || seen_ids.contains(&e.entity_id) {
                                    continue;
                                }
                                if trigger_radar && !e.kind.starts_with("sbw:") {
                                    continue;
                                }
                                let c = [sensors::center(e).x, sensors::center(e).y, sensors::center(e).z];
                                let ok = if sens.is_discovered(owner_key, e.entity_id, now)
                                    || (!frozen_radar && wb::is_radar_discovered(p.uuid, e.entity_id))
                                {
                                    near(c, eye_arr, RADAR_RANGE * RADAR_RANGE)
                                } else {
                                    near(c, eye_arr, 96.0 * 96.0) && sensors::visible(&*host, eye, e)
                                };
                                if ok {
                                    seen_ids.insert(e.entity_id);
                                    boxes.push((e.min, e.max));
                                }
                            }
                        }
                        if !frozen_radar && let Some(rl) = radar_link.as_ref() {
                            for t in &rl.targets {
                                if t.player != Some(p.uuid) && t.entity_id != p.entity_id as u32 && seen_ids.insert(t.entity_id) {
                                    boxes.push((t.min, t.max));
                                }
                            }
                        }
                        let _ = host.net_send_to_player(p.uuid, vnet::CH_THERMAL, &vnet::encode_thermal(&boxes));
                    }
                } else if thermal_on.remove(&p.uuid) {
                    wb::remove_query(tq);
                }

                // Kask radarı: yalnız FOV (±45°, cos >= 0.707) + görüş çizgisi; harici keşfedilenler 360° görünür.
                wb::set_query_around(rq, dimension, eye_arr, RADAR_RANGE);
                radar_on.insert(p.uuid);
                if !send_radar {
                    continue;
                }
                let mut seen_r = std::collections::HashSet::new();
                let mut contacts: Vec<vnet::RadarContact> = Vec::new();
                if frozen_radar && let Some(rl) = radar_link.as_ref() {
                    for t in &rl.targets {
                        if t.player == Some(p.uuid) || t.entity_id == p.entity_id as u32 || !seen_r.insert(t.entity_id) {
                            continue;
                        }
                        let cx = (t.min[0] + t.max[0]) * 0.5;
                        let cy = (t.min[1] + t.max[1]) * 0.5;
                        let cz = (t.min[2] + t.max[2]) * 0.5;
                        let (mut dx, mut dz) = (cx - eye_arr[0], cz - eye_arr[2]);
                        let dist = (dx * dx + dz * dz).sqrt();
                        if dist > RADAR_RANGE {
                            let s = RADAR_RANGE / dist;
                            dx *= s;
                            dz *= s;
                        }
                        let mut flags = vnet::RADAR_DISCOVERED;
                        if t.airborne { flags |= vnet::RADAR_AIR; }
                        if t.player.is_some() { flags |= vnet::RADAR_PLAYER; }
                        else if t.is_vehicle { flags |= vnet::RADAR_VEHICLE; }
                        contacts.push(vnet::RadarContact { dx: dx as f32, dz: dz as f32, dy: (cy - eye_arr[1]) as f32, flags });
                    }
                }
                if let Some(snap) = wb::snapshot(dimension) {
                    for e in &snap.entities {
                        if own_foot(e) || seen_r.contains(&e.entity_id) {
                            continue;
                        }
                        if trigger_radar && !e.kind.starts_with("sbw:") {
                            continue;
                        }
                        let c = sensors::center(e);
                        let (dx, dz) = (c.x - eye_arr[0], c.z - eye_arr[2]);
                        let d2 = dx * dx + dz * dz;
                        if d2 > RADAR_RANGE * RADAR_RANGE {
                            continue;
                        }
                        if sensors::covered(&*host, c.x, e.max[1], c.z) {
                            continue;
                        }
                        let disc = sens.is_discovered(owner_key, e.entity_id, now)
                            || (!frozen_radar && wb::is_radar_discovered(p.uuid, e.entity_id));
                        if !disc {
                            let hdist = d2.sqrt().max(1e-4);
                            let cos_fov = (dx * fx + dz * fz) / hdist;
                            if cos_fov < 0.7071 || !sensors::visible(&*host, eye, e) {
                                continue;
                            }
                        }
                        let mut flags = 0;
                        if sensors::airborne(&*host, c.x, e.min[1], c.z) { flags |= vnet::RADAR_AIR; }
                        if disc { flags |= vnet::RADAR_DISCOVERED; }
                        if e.player.is_some() { flags |= vnet::RADAR_PLAYER; }
                        else if e.kind.starts_with("sbw:") { flags |= vnet::RADAR_VEHICLE; }
                        seen_r.insert(e.entity_id);
                        contacts.push(vnet::RadarContact { dx: dx as f32, dz: dz as f32, dy: (c.y - eye_arr[1]) as f32, flags });
                    }
                }
                if !frozen_radar && let Some(rl) = radar_link.as_ref() {
                    for t in &rl.targets {
                        if t.player == Some(p.uuid) || t.entity_id == p.entity_id as u32 || !seen_r.insert(t.entity_id) {
                            continue;
                        }
                        let cx = (t.min[0] + t.max[0]) * 0.5;
                        let cy = (t.min[1] + t.max[1]) * 0.5;
                        let cz = (t.min[2] + t.max[2]) * 0.5;
                        let (mut dx, mut dz) = (cx - eye_arr[0], cz - eye_arr[2]);
                        let dist = (dx * dx + dz * dz).sqrt();
                        if dist > RADAR_RANGE {
                            let s = RADAR_RANGE / dist;
                            dx *= s;
                            dz *= s;
                        }
                        let mut flags = vnet::RADAR_DISCOVERED;
                        if t.airborne { flags |= vnet::RADAR_AIR; }
                        if t.player.is_some() { flags |= vnet::RADAR_PLAYER; }
                        else if t.is_vehicle { flags |= vnet::RADAR_VEHICLE; }
                        contacts.push(vnet::RadarContact { dx: dx as f32, dz: dz as f32, dy: (cy - eye_arr[1]) as f32, flags });
                    }
                }
                let _ = host.net_send_to_player(p.uuid, vnet::CH_RADAR, &vnet::encode_radar(&contacts));
                continue;
            };
            let jammed = sens.is_jammed(f.vehicle, now);
            let eye = v3(f.eye);
            let own = |e: &wb::EntityInfo| {
                let c = sensors::center(e);
                let inside = (0..3).all(|i| f.vehicle_pos[i] >= e.min[i] - 1.5 && f.vehicle_pos[i] <= e.max[i] + 1.5);
                e.entity_id == f.vehicle
                    || (e.kind.starts_with("sbw:") && (near([c.x, c.y, c.z], f.vehicle_pos, 25.0) || inside))
                    || e.player == Some(p.uuid)
                    || (e.player.is_some() && near([c.x, c.y, c.z], f.eye, 9.0))
            };
            // Aviyoniksiz araçlar (JU-87): termal/gece görüşü ve radar kapalı.
            if f.no_avionics {
                if thermal_on.remove(&p.uuid) {
                    wb::remove_query(tq);
                    let _ = host.net_send_to_player(p.uuid, vnet::CH_THERMAL, &vnet::encode_thermal(&[]));
                }
                if radar_on.remove(&p.uuid) {
                    wb::remove_query(rq);
                    let _ = host.net_send_to_player(p.uuid, vnet::CH_RADAR, &vnet::encode_radar(&[]));
                }
                continue;
            }
            // Termal / gece görüşü.
            if wb::input(p.uuid).vision > 0 {
                wb::set_query_around(tq, dimension, f.eye, 96.0);
                thermal_on.insert(p.uuid);
                if send_thermal {
                    let mut seen_ids = std::collections::HashSet::new();
                    let mut boxes: Vec<([f64; 3], [f64; 3])> = Vec::new();
                    if !jammed && frozen_radar && let Some(rl) = radar_link.as_ref() {
                        for t in &rl.targets {
                            if t.entity_id != f.vehicle && t.player != Some(p.uuid) && seen_ids.insert(t.entity_id) {
                                boxes.push((t.min, t.max));
                            }
                        }
                    }
                    if !jammed && let Some(snap) = wb::snapshot(dimension) {
                        for e in &snap.entities {
                            if own(e) || seen_ids.contains(&e.entity_id) {
                                continue;
                            }
                            if trigger_radar && !e.kind.starts_with("sbw:") {
                                continue;
                            }
                            let c = [sensors::center(e).x, sensors::center(e).y, sensors::center(e).z];
                            let ok = if sens.is_discovered(f.vehicle, e.entity_id, now)
                                || (!frozen_radar && wb::is_radar_discovered(p.uuid, e.entity_id))
                            {
                                near(c, f.vehicle_pos, RADAR_RANGE * RADAR_RANGE)
                            } else {
                                near(c, f.eye, 96.0 * 96.0) && sensors::visible(&*host, eye, e)
                            };
                            if ok {
                                seen_ids.insert(e.entity_id);
                                boxes.push((e.min, e.max));
                            }
                        }
                    }
                    if !jammed && !frozen_radar && let Some(rl) = radar_link.as_ref() {
                        for t in &rl.targets {
                            if t.entity_id != f.vehicle && t.player != Some(p.uuid) && seen_ids.insert(t.entity_id) {
                                boxes.push((t.min, t.max));
                            }
                        }
                    }
                    let _ = host.net_send_to_player(p.uuid, vnet::CH_THERMAL, &vnet::encode_thermal(&boxes));
                }
            } else if thermal_on.remove(&p.uuid) {
                wb::remove_query(tq);
            }
            // Radar.
            wb::set_query_around(rq, dimension, f.vehicle_pos, RADAR_RANGE);
            radar_on.insert(p.uuid);
            if !send_radar {
                continue;
            }
            let mut seen_r = std::collections::HashSet::new();
            let mut contacts: Vec<vnet::RadarContact> = if jammed {
                Vec::new()
            } else {
                wb::snapshot(dimension).map_or_else(Vec::new, |snap| {
                    snap.entities
                        .iter()
                        .filter_map(|e| {
                            let c = sensors::center(e);
                            let (dx, dz) = (c.x - f.vehicle_pos[0], c.z - f.vehicle_pos[2]);
                            if dx * dx + dz * dz > RADAR_RANGE * RADAR_RANGE || own(e) {
                                return None;
                            }
                            if trigger_radar && !e.kind.starts_with("sbw:") {
                                return None;
                            }
                            if sensors::covered(&*host, c.x, e.max[1], c.z) {
                                return None;
                            }
                            let disc = sens.is_discovered(f.vehicle, e.entity_id, now)
                                || (!frozen_radar && wb::is_radar_discovered(p.uuid, e.entity_id));
                            let mut flags = 0;
                            if sensors::airborne(&*host, c.x, e.min[1], c.z) {
                                flags |= vnet::RADAR_AIR;
                            }
                            if disc {
                                flags |= vnet::RADAR_DISCOVERED;
                            }
                            if e.player.is_some() {
                                flags |= vnet::RADAR_PLAYER;
                            } else if e.kind.starts_with("sbw:") {
                                flags |= vnet::RADAR_VEHICLE;
                            }
                            seen_r.insert(e.entity_id);
                            Some(vnet::RadarContact { dx: dx as f32, dz: dz as f32, dy: (c.y - f.vehicle_pos[1]) as f32, flags })
                        })
                        .collect()
                })
            };
            if !jammed && let Some(rl) = radar_link.as_ref() {
                for t in &rl.targets {
                    if t.entity_id == f.vehicle || t.player == Some(p.uuid) || !seen_r.insert(t.entity_id) {
                        continue;
                    }
                    let cx = (t.min[0] + t.max[0]) * 0.5;
                    let cy = (t.min[1] + t.max[1]) * 0.5;
                    let cz = (t.min[2] + t.max[2]) * 0.5;
                    let (mut dx, mut dz) = (cx - f.vehicle_pos[0], cz - f.vehicle_pos[2]);
                    let dist = (dx * dx + dz * dz).sqrt();
                    if dist > RADAR_RANGE {
                        let s = RADAR_RANGE / dist;
                        dx *= s;
                        dz *= s;
                    }
                    let mut flags = vnet::RADAR_DISCOVERED;
                    if t.airborne { flags |= vnet::RADAR_AIR; }
                    if t.player.is_some() { flags |= vnet::RADAR_PLAYER; }
                    else if t.is_vehicle { flags |= vnet::RADAR_VEHICLE; }
                    contacts.push(vnet::RadarContact { dx: dx as f32, dz: dz as f32, dy: (cy - f.vehicle_pos[1]) as f32, flags });
                }
            }
            let _ = host.net_send_to_player(p.uuid, vnet::CH_RADAR, &vnet::encode_radar(&contacts));
        }
    }

    /// Sunucu: sensör dronlarını ilerletir; görselleri boyuttaki oyunculara yollar (`sbw:sdrones`).
    pub(super) fn step_sensor_drones(&self, host: &mut dyn Host, dimension: &str) {
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let snaps = {
            let mut sens = self.sensors.lock().unwrap();
            let snaps = sens.step(&*host, dimension, now);
            if !sens.should_send(dimension, !snaps.is_empty()) {
                return;
            }
            snaps
        };
        let data = encode_ordnance_batch(&snaps);
        for p in host.server_players() {
            if p.dimension == dimension {
                let _ = host.net_send_to_player(p.uuid, CH_SDRONES, &data);
            }
        }
    }

    /// Sunucu: bu boyuttaki araç görsellerini 192 blok içindeki oyunculara yollar (`sbw:vstate`).
    pub(super) fn send_vstates(&self, host: &mut dyn Host, dimension: &str) {
        let states = wb::take_vstates(dimension);
        if states.is_empty() {
            return;
        }
        for p in host.server_players() {
            if p.dimension != dimension {
                continue;
            }
            let near: Vec<vnet::VState> = states
                .iter()
                .filter(|s| (0..3).map(|i| (s.pos[i] - p.position[i]).powi(2)).sum::<f64>() <= 192.0 * 192.0)
                .map(|s| vnet::VState {
                    id: s.id, turrets: s.view.turrets, wheel: s.view.wheel, steer: s.view.steer, speed: s.view.speed,
                    tracks: s.view.tracks, roll_deg: s.view.roll_deg, pitch_deg: s.view.pitch_deg, prop_deg: s.view.prop_deg,
                    main_rotor_deg: s.view.main_rotor_deg, tail_rotor_deg: s.view.tail_rotor_deg, broken: s.broken,
                    shots: s.shots, shot_turret: s.shot_turret,
                })
                .collect();
            if !near.is_empty() {
                let _ = host.net_send_to_player(p.uuid, vnet::CH_VSTATE, &vnet::encode_vstate_batch(&near));
            }
        }
    }

    /// Sunucu: binicinin beslemesi + HUD satırı + manuel kilit -> `sbw:vfeed` (her tick).
    pub(super) fn send_vfeed(&self, host: &mut dyn Host) {
        let Some(player) = host.acting_player() else { return };
        let Some(f) = wb::feed_for(player.uuid) else { return };
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let (hud, drone_bomb_used) = {
            let turrets = self.turret.lock().unwrap();
            let w = turrets.get(&player.uuid);
            let hud = w.zip(vw::weapon(f.weapon).filter(|_| f.armed_seat && !f.is_drone)).map(|(w, wd)| hud_line(w, &f, wd, now));
            (hud, w.is_some_and(|w| w.drone_bombs_used.contains(&f.vehicle)))
        };
        let (hud_name, hud_status, hud_reload) = hud.unwrap_or_default();
        let jammed = self.sensors.lock().unwrap().is_jammed(f.vehicle, now);
        let msg = VFeed {
            uuid: f.uuid, vehicle: f.vehicle, weapon: f.weapon, weapon_idx: f.weapon_idx, weapon_count: f.weapon_count,
            ammo_idx: f.ammo_idx, turret_idx: f.turret_idx, smoke_origin: f.smoke_origin, hull_yaw: f.hull_yaw,
            armed_seat: f.armed_seat, seat: f.seat, seat_count: f.seat_count, armed_mask: f.armed_mask,
            muzzle: f.muzzle, dir: f.dir, eye: f.eye, look: f.look, health: f.health, max_health: f.max_health,
            broken: f.broken, vehicle_pos: f.vehicle_pos, is_aircraft: f.is_aircraft, altitude: f.altitude,
            fuel_ratio: f.fuel_ratio, is_drone: f.is_drone, hover_locked: f.hover_locked,
            hud_name, hud_status, hud_reload,
            lock: self.manual_lock.lock().unwrap().get(&player.uuid).copied(),
            drone_bomb_used,
            camera_drone: f.camera_drone,
            jammed,
            no_avionics: f.no_avionics,
        };
        let _ = host.net_send_to_player(player.uuid, vnet::CH_VFEED, &msg.encode());
    }

    /// İstemci: binerken her tick araç girdisi; inince bir kez bırakma paketi.
    pub(super) fn send_vinput(&self, host: &mut dyn Host) {
        let riding = wb::feed().is_some();
        let mut cv = self.client_vehicle.lock().unwrap();
        if !riding && !cv.sending {
            return;
        }
        cv.sending = riding;
        drop(cv);
        let i = wb::client_input();
        let playing = host.playing() && riding;
        let msg = VInput {
            fire: i.fire && playing,
            aim: i.aim && playing,
            lock: i.lock && playing,
            seat: i.seat,
            weapon: i.weapon,
            ammo: i.ammo,
            vision: self.vision_mode.load(Ordering::Relaxed).min(2),
            smoke_n: i.smoke_n,
            hover_n: i.hover_n,
        };
        let _ = host.net_send_to_server(vnet::CH_VINPUT, &msg.encode());
    }
}
