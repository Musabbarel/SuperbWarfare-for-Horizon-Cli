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
                        let boxes: Vec<([f64; 3], [f64; 3])> = wb::snapshot(dimension).map_or_else(Vec::new, |snap| {
                            snap.entities
                                .iter()
                                .filter(|e| {
                                    if own_foot(e) {
                                        return false;
                                    }
                                    let c = [sensors::center(e).x, sensors::center(e).y, sensors::center(e).z];
                                    if sens.is_discovered(owner_key, e.entity_id, now) {
                                        return near(c, eye_arr, RADAR_RANGE * RADAR_RANGE);
                                    }
                                    near(c, eye_arr, 96.0 * 96.0) && sensors::visible(&*host, eye, e)
                                })
                                .map(|e| (e.min, e.max))
                                .collect()
                        });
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
                let contacts: Vec<vnet::RadarContact> = wb::snapshot(dimension).map_or_else(Vec::new, |snap| {
                    snap.entities
                        .iter()
                        .filter_map(|e| {
                            if own_foot(e) {
                                return None;
                            }
                            let c = sensors::center(e);
                            let (dx, dz) = (c.x - eye_arr[0], c.z - eye_arr[2]);
                            let d2 = dx * dx + dz * dz;
                            if d2 > RADAR_RANGE * RADAR_RANGE {
                                return None;
                            }
                            let disc = sens.is_discovered(owner_key, e.entity_id, now);
                            if !disc {
                                if sensors::covered(&*host, c.x, e.max[1], c.z) {
                                    return None;
                                }
                                let hdist = d2.sqrt().max(1e-4);
                                let cos_fov = (dx * fx + dz * fz) / hdist;
                                if cos_fov < 0.7071 || !sensors::visible(&*host, eye, e) {
                                    return None;
                                }
                            }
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
                            Some(vnet::RadarContact { dx: dx as f32, dz: dz as f32, dy: (c.y - eye_arr[1]) as f32, flags })
                        })
                        .collect()
                });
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
            // Termal / gece görüşü.
            if wb::input(p.uuid).vision > 0 {
                wb::set_query_around(tq, dimension, f.eye, 96.0);
                thermal_on.insert(p.uuid);
                if send_thermal {
                    let boxes: Vec<([f64; 3], [f64; 3])> = if jammed {
                        Vec::new()
                    } else {
                        wb::snapshot(dimension).map_or_else(Vec::new, |snap| {
                            snap.entities
                                .iter()
                                // Keşfedilenler radar menzili (300 blok) içinde, duvar arkasında da; diğerleri yalnız
                                // 96 blok içinde ve görüş çizgisindeyse (sorgu kutusu radarınkiyle 300 bloğu kapsar).
                                .filter(|e| {
                                    let c = [sensors::center(e).x, sensors::center(e).y, sensors::center(e).z];
                                    if own(e) {
                                        return false;
                                    }
                                    if sens.is_discovered(f.vehicle, e.entity_id, now) {
                                        return near(c, f.vehicle_pos, RADAR_RANGE * RADAR_RANGE);
                                    }
                                    near(c, f.eye, 96.0 * 96.0) && sensors::visible(&*host, eye, e)
                                })
                                .map(|e| (e.min, e.max))
                                .collect()
                        })
                    };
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
            let contacts: Vec<vnet::RadarContact> = if jammed {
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
                            if sensors::covered(&*host, c.x, e.max[1], c.z) {
                                return None;
                            }
                            let mut flags = 0;
                            if sensors::airborne(&*host, c.x, e.min[1], c.z) {
                                flags |= vnet::RADAR_AIR;
                            }
                            if sens.is_discovered(f.vehicle, e.entity_id, now) {
                                flags |= vnet::RADAR_DISCOVERED;
                            }
                            if e.player.is_some() {
                                flags |= vnet::RADAR_PLAYER;
                            } else if e.kind.starts_with("sbw:") {
                                flags |= vnet::RADAR_VEHICLE;
                            }
                            Some(vnet::RadarContact { dx: dx as f32, dz: dz as f32, dy: (c.y - f.vehicle_pos[1]) as f32, flags })
                        })
                        .collect()
                })
            };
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
