//! Araç silahları (sunucu): koltuk silahının ateşi, duman/flare, top mermisi ve füze/roket/dron oluşturma.
//! `lib.rs`'ten taşındı: `impl Mod` devamı (aynı durum ve yardımcılar, `use super::*`).

use super::*;

impl Mod {
    /// Araç silahı (veri tabanlı, `engine::vehicle_weapon`): koltuğun seçili silahının sol tık ateşi.
    /// Gun (otomatik), Cannon (AP/HE/APFSDS/şarapnel, AP ve APFSDS blok deler), WireMissile (TOW), Rocket (12 tüp),
    /// V tuşu duman yelpazesi. Mühimmat: kural 7 (creative ammo box / yaratıcı mod sınırsız).
    /// TOW mermisi `medium_anti_ground_missile` eşyası yok; `sbw:javelin_missile` yerine kullanılır. Roket: `sbw:rpg_rocket_standard`.
    pub(super) fn step_turret(&self, host: &mut dyn Host) {
        let Some(player) = host.acting_player() else { return };
        let uuid = player.uuid;
        let mut turrets = self.turret.lock().unwrap();
        let w = turrets.entry(uuid).or_insert_with(new_turret);
        let input = wb::input(uuid);
        let now = SERVER_TICKS.load(Ordering::Relaxed);
        let mut sens = self.sensors.lock().unwrap();
        let owner_eid = if player.entity_id > 0 { player.entity_id as u64 } else { u64::MAX };
        // V: duman yelpazesi (herhangi bir koltuktan; yalnız tabloda `smoke` olan araçlar isteği üretir).
        if wb::take_smoke(uuid)
            && let Some(f) = wb::feed_for(uuid).filter(|f| !f.broken)
        {
            self.fire_smoke(host, &player.dimension, uuid, owner_eid, &f, w, now);
        }
        let Some(feed) = wb::feed_for(uuid).filter(|f| f.armed_seat && f.weapon != 0 && !f.broken) else {
            w.hmg_acc = 1.0;
            w.was_fire = false;
            return;
        };
        let Some(wdef) = vw::weapon(feed.weapon) else { return };
        w.owner = uuid;
        let hm_key = (feed.vehicle, feed.weapon);
        let hm = w.heat_mag.entry(hm_key).or_default();
        hm.tick(wdef);
        let unlimited =
            player.game_mode == 1 || host.count_items("sbw:creative_ammo_box") > 0 || feed.vehicle_creative_box;
        let can_heat_mag = hm.can_fire(wdef, unlimited);
        let fire = input.fire;
        let edge = fire && !w.was_fire;
        w.was_fire = fire;
        let mut veh_ammo_left = feed.vehicle_ammo_count;
        let mut take_ammo = |host: &mut dyn Host, item: &str, lookup: AmmoLookup| -> bool {
            if unlimited || item.is_empty() {
                return true;
            }
            if veh_ammo_left > 0 {
                veh_ammo_left -= 1;
                wb::queue_vehicle_consume(feed.vehicle, item, 1);
                return true;
            }
            consume_reserve_for(host, lookup, 1) > 0
        };
        let muzzle = v3(feed.muzzle);
        let mut dir = v3(feed.dir);
        // Nişangâh yakınsaması: namlu kameradan kaçık olduğundan (paralaks / taret gecikmesi)
        // atış yönü kameranın baktığı ilk blok noktasına çevrilir; yalnız namlu ~20° içindeyse.
        if fire && matches!(wdef.kind, WeaponKind::Gun | WeaponKind::AutoCannon | WeaponKind::Cannon | WeaponKind::Rocket | WeaponKind::WireMissile | WeaponKind::LockMissile { .. }) {
            let (eye, reach) = (v3(feed.eye), v3(feed.look).normalize() * 400.0);
            let no_shooters = HashMap::new();
            let world = ServerWorld { host: &*host, dimension: &player.dimension, owner_player: uuid, shooters: &no_shooters, eyes: Default::default() };
            let aim = first_solid_block(&world, eye, reach).map_or(eye + reach, |(t, _, _)| eye + reach * t);
            let to = aim - muzzle;
            if to.length() > 2.0 && to.normalize().dot(dir.normalize()) > 0.94 {
                dir = to.normalize();
            }
        }
        let direct = |item: &'static str| AmmoLookup::Direct { item, per_item: 1 };
        // X tuşu basılı tutma: manuel kilitlenme (hitbox + kurşun önleme göstergesi).
        let lock_held = input.lock;
        let mut ml = self.manual_lock.lock().unwrap().get(&uuid).copied();
        if lock_held && !w.was_lock {
            ml = None; // X yeniden basıldı: yeni hedef aranır.
        }
        w.was_lock = lock_held;
        if lock_held || ml.is_some() {
            wb::set_query_around(player_query(0x5B00_0003, uuid), &player.dimension, feed.vehicle_pos, 200.0);
            if let Some(snap) = wb::snapshot(&player.dimension) {
                let d_norm = v3(feed.look).normalize();
                let eye = v3(feed.eye);
                // Kilit yalnız görüş çizgisindeki ya da harici keşfedilmiş hedefe (karıştırılmıyorsa) tutunur.
                let existing = ml.and_then(|cur| {
                    snap.entities.iter().find(|e| e.entity_id == cur.entity_id).map(|e| (cur, e))
                }).filter(|(_, e)| sens.lockable(&*host, feed.vehicle, eye, e, now) || wb::is_radar_discovered(uuid, e.entity_id));
                if let Some((cur, e)) = existing {
                    let pos = [(e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5];
                    // Yumuşatılmış hedef hızı (blok/tick).
                    let nv = [pos[0] - cur.pos[0], pos[1] - cur.pos[1], pos[2] - cur.pos[2]];
                    let vel = [
                        cur.vel[0] * 0.6 + nv[0] * 0.4,
                        cur.vel[1] * 0.6 + nv[1] * 0.4,
                        cur.vel[2] * 0.6 + nv[2] * 0.4,
                    ];
                    ml = Some(ManualLockState { entity_id: e.entity_id, pos, vel, min: e.min, max: e.max });
                } else if !lock_held {
                    ml = None;
                } else {
                    ml = snap
                        .entities
                        .iter()
                        .filter(|e| {
                            e.entity_id != feed.vehicle
                                && e.entity_id as u64 != owner_eid
                                && e.player != Some(uuid)
                                && e.player != Some(feed.uuid)
                        })
                        .filter_map(|e| {
                            let c = Vec3::new((e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5);
                            let rel = c - eye;
                            let dist = rel.length();
                            if dist < 3.0 || dist > 160.0 { return None; }
                            let cos_a = rel.dot(d_norm) / dist;
                            if cos_a < 0.93 || !(sens.lockable(&*host, feed.vehicle, eye, e, now) || wb::is_radar_discovered(uuid, e.entity_id)) { return None; }
                            Some((e, (1.0 - cos_a) * 100.0 + dist * 0.03))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(e, _)| {
                            let pos = [(e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5];
                            ManualLockState { entity_id: e.entity_id, pos, vel: [0.0; 3], min: e.min, max: e.max }
                        });
                }
            }
        }
        {
            let mut locks = self.manual_lock.lock().unwrap();
            match ml {
                Some(m) => locks.insert(uuid, m),
                None => locks.remove(&uuid),
            };
        }
        let manual_target = ml.map(|m| m.entity_id);
        if wdef.kind == WeaponKind::SwarmDrone {
            wb::set_query_around(player_query(0x5B00_0002, uuid), &player.dimension, feed.vehicle_pos, 120.0);
        }
        // Kilitli füzeler için her tick baktığı yönde en yakın hedefi tarar.
        if let WeaponKind::LockMissile { air, ground } = wdef.kind {
            wb::set_query_around(player_query(0x5B00_0001, uuid), &player.dimension, feed.vehicle_pos, 140.0);
            w.lock_target = wb::snapshot(&player.dimension).and_then(|snap| {
                let d_norm = dir.normalize();
                snap.entities
                    .into_iter()
                    .filter(|e| e.entity_id as u64 != owner_eid && e.entity_id != feed.vehicle)
                    .filter(|e| {
                        let dy = e.min[1] - feed.vehicle_pos[1];
                        if air && !ground {
                            dy > 4.0 || e.kind.contains("ah_6") || e.kind.contains("mi_28")
                                || e.kind.contains("a_10a") || e.kind.contains("j_16")
                                || e.kind.contains("ju_87") || e.kind.contains("ac_130")
                                || e.kind.contains("kirov") || e.kind.contains("drone")
                                || e.kind.contains("ghast") || e.kind.contains("phantom")
                        } else {
                            true
                        }
                    })
                    .filter_map(|e| {
                        let c = Vec3::new((e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5);
                        let rel = c - muzzle;
                        let dist = rel.length();
                        if dist < 4.0 || dist > 140.0 { return None; }
                        let cos_a = rel.dot(d_norm) / dist;
                        if cos_a < 0.90 || !sens.lockable(&*host, feed.vehicle, v3(feed.eye), &e, now) { return None; }
                        Some((e.entity_id, (1.0 - cos_a) * 100.0 + dist * 0.05))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(id, _)| id)
            });
            // X aracı Y aracına kilitlendiyse Y aracında uyarı sesi çal.
            if let Some(tid) = manual_target.or(w.lock_target)
                && let Some(snap) = wb::snapshot(&player.dimension)
                && let Some(e) = snap.entities.iter().find(|e| e.entity_id == tid)
            {
                let tpos = [(e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5];
                self.warn_locked_target(host, tid, tpos, "sbw:warning_locked", 12);
            }
        } else {
            w.lock_target = None;
        }
        match wdef.kind {
            WeaponKind::Gun => {
                let ammo = &wdef.ammo[0];
                if !fire {
                    w.hmg_acc = 1.0;
                    return;
                }
                if !can_heat_mag {
                    if edge {
                        let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    }
                    return;
                }
                w.hmg_acc += f64::from(wdef.rpm) / 1200.0;
                if w.hmg_acc < 1.0 {
                    return;
                }
                let heavy = AmmoLookup::Boxed { item: "sbw:heavy_ammo", key: "heavy" };
                if !take_ammo(host, "sbw:heavy_ammo", heavy) {
                    w.hmg_acc = 1.0;
                    if edge {
                        let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    }
                    return;
                }
                w.hmg_acc -= 1.0;
                w.heat_mag.entry(hm_key).or_default().on_fire(wdef, unlimited);
                let shot = apply_calibrated_spread(dir, f64::from(ammo.spread), &mut w.rng);
                let mut bullet = Bullet::new(
                    muzzle, shot.normalize() * f64::from(ammo.velocity), f64::from(ammo.damage), DEFAULT_HEADSHOT, owner_eid,
                );
                bullet.bypass_armor = f64::from(wdef.bypass_armor);
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.push_flight(&player.dimension, uuid, bullet, HitKind::Bullet, None, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 4.0, 1.0);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::AutoCannon => {
                if !fire {
                    w.hmg_acc = 1.0;
                    return;
                }
                if !can_heat_mag {
                    if edge {
                        let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    }
                    return;
                }
                w.hmg_acc += f64::from(wdef.rpm) / 1200.0;
                if w.hmg_acc < 1.0 {
                    return;
                }
                let ammo = &wdef.ammo[usize::from(feed.ammo_idx).min(wdef.ammo.len() - 1)];
                if !take_ammo(host, ammo.item, direct(ammo.item)) {
                    w.hmg_acc = 1.0;
                    if edge {
                        let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    }
                    return;
                }
                w.hmg_acc -= 1.0;
                w.heat_mag.entry(hm_key).or_default().on_fire(wdef, unlimited);
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.fire_cannon(&player.dimension, uuid, owner_eid, ammo, muzzle, dir, &mut w.rng, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 5.0, 1.0);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::Cannon => {
                if !edge || now < w.cannon_ready_at || !can_heat_mag {
                    return;
                }
                let ammo = &wdef.ammo[usize::from(feed.ammo_idx).min(wdef.ammo.len() - 1)];
                if !take_ammo(host, ammo.item, direct(ammo.item)) {
                    let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    return;
                }
                w.cannon_ready_at = now + u64::from(wdef.reload_ticks);
                w.heat_mag.entry(hm_key).or_default().on_fire(wdef, unlimited);
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.fire_cannon(&player.dimension, uuid, owner_eid, ammo, muzzle, dir, &mut w.rng, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 6.0, 1.0);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::WireMissile => {
                if !edge || now < w.tow_ready_at {
                    return;
                }
                if !take_ammo(host, "sbw:javelin_missile", direct("sbw:javelin_missile")) {
                    let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    return;
                }
                w.tow_ready_at = now + TOW_RELOAD_TICKS;
                let params = OrdnanceParams {
                    speed: 3.0, max_speed: 3.0, accel: 0.0, gravity: 0.0, drag: 0.0, turn_rate: 0.25,
                    top_attack: false, impact_detonate: true, bounces: false, fuse_ticks: 0, smoke_ticks: 0,
                    max_life: 400, explosion_damage: 60.0, explosion_radius: 8.0, direct_damage: 600.0,
                };
                // X ile kilitli hedef varsa TOW tel yerine hedefe güdümlenir.
                let pen = vw::vehicle_weapon_penetration(wdef.id, ShellKind::He, "") as u8;
                self.spawn_turret_ordnance(&player.dimension, uuid, OrdnanceKind::JavelinMissile, muzzle, dir, params, owner_eid, manual_target.is_none(), manual_target, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 4.0, 1.0);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::Rocket => {
                let cap = if wdef.mag_size > 0 { wdef.mag_size.min(64) as u8 } else { ROCKET_TUBES };
                if w.rocket_cap != cap {
                    w.rocket_cap = cap;
                    w.rocket_tubes = cap;
                }
                if w.rocket_tubes == 0 && now >= w.rocket_reload_until {
                    w.rocket_tubes = cap;
                }
                if !fire || w.rocket_tubes == 0 || now < w.rocket_next {
                    return;
                }
                // N ile seçilen roket türü: HE / yakıcı / zehirli / duman / körlük.
                let ammo = &wdef.ammo[usize::from(feed.ammo_idx).min(wdef.ammo.len().saturating_sub(1))];
                if !take_ammo(host, ammo.item, direct(ammo.item)) {
                    if edge {
                        let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                        let _ = host.action_bar(uuid, Text::literal(format!("[sbw] {} roketi yok", ammo.name)));
                    }
                    return;
                }
                w.rocket_tubes -= 1;
                w.rocket_next = now + ROCKET_INTERVAL_TICKS;
                if w.rocket_tubes == 0 {
                    w.rocket_reload_until = now + u64::from(wdef.reload_ticks.max(40));
                }
                let shot = apply_calibrated_spread(dir, f64::from(ammo.spread), &mut w.rng);
                let params = OrdnanceParams {
                    speed: f64::from(ammo.velocity), max_speed: f64::from(ammo.velocity), accel: 0.0, gravity: f64::from(ammo.gravity),
                    drag: 0.0, turn_rate: 0.0, top_attack: false, impact_detonate: true, bounces: false, fuse_ticks: 0, smoke_ticks: 0,
                    max_life: ammo.life, explosion_damage: f64::from(ammo.explosion_damage),
                    explosion_radius: f64::from(ammo.explosion_radius), direct_damage: f64::from(ammo.damage),
                };
                let payload = rocket_payload(ammo.item);
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.spawn_ordnance_payload(&player.dimension, uuid, OrdnanceKind::RocketStandard, muzzle, shot, params, owner_eid, false, None, payload, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 4.0, 1.0);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::Bomb => {
                if !edge || now < w.cannon_ready_at || !can_heat_mag {
                    return;
                }
                if feed.is_drone && w.drone_bombs_used.contains(&feed.vehicle) {
                    let _ = host.play_sound(SND_DRY, feed.vehicle_pos, 8, 1.0, 1.0);
                    let _ = host.action_bar(uuid, Text::literal("[sbw] Dron bombası zaten bırakıldı (0/1)"));
                    return;
                }
                let ammo = &wdef.ammo[0];
                if !feed.is_drone && !take_ammo(host, ammo.item, direct(ammo.item)) {
                    let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    return;
                }
                if feed.is_drone {
                    w.drone_bombs_used.insert(feed.vehicle);
                }
                w.cannon_ready_at = now + u64::from(wdef.reload_ticks);
                w.heat_mag.entry(hm_key).or_default().on_fire(wdef, unlimited);
                let drop_pos = Vec3::new(feed.vehicle_pos[0], feed.vehicle_pos[1] - 0.6, feed.vehicle_pos[2]);
                let fwd = Vec3::new(dir.x, -0.35, dir.z).normalize();
                let params = OrdnanceParams {
                    speed: f64::from(ammo.velocity), max_speed: 3.5, accel: 0.0, gravity: f64::from(ammo.gravity),
                    drag: 0.005, turn_rate: 0.0, top_attack: false, impact_detonate: true, bounces: false,
                    fuse_ticks: 0, smoke_ticks: 0, max_life: ammo.life,
                    explosion_damage: f64::from(ammo.explosion_damage), explosion_radius: f64::from(ammo.explosion_radius),
                    direct_damage: f64::from(ammo.damage),
                };
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.spawn_turret_ordnance(&player.dimension, uuid, OrdnanceKind::RocketTbg, drop_pos, fwd, params, owner_eid, false, None, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.vehicle_pos, 7, 4.0, 0.8);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::LockMissile { air, .. } => {
                if !edge || now < w.tow_ready_at || !can_heat_mag {
                    return;
                }
                let ammo = &wdef.ammo[0];
                if !take_ammo(host, ammo.item, direct(ammo.item)) {
                    let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    return;
                }
                w.tow_ready_at = now + u64::from(wdef.reload_ticks);
                w.heat_mag.entry(hm_key).or_default().on_fire(wdef, unlimited);
                let kind = if air { OrdnanceKind::IglaMissile } else { OrdnanceKind::JavelinMissile };
                let target_eid = manual_target.or(w.lock_target);
                let params = OrdnanceParams {
                    speed: f64::from(ammo.velocity), max_speed: f64::from(ammo.velocity) * 1.4, accel: 0.08,
                    gravity: 0.0, drag: 0.0, turn_rate: 0.35, top_attack: !air, impact_detonate: true, bounces: false,
                    fuse_ticks: 0, smoke_ticks: 0, max_life: ammo.life,
                    explosion_damage: f64::from(ammo.explosion_damage), explosion_radius: f64::from(ammo.explosion_radius),
                    direct_damage: f64::from(ammo.damage),
                };
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.spawn_turret_ordnance(&player.dimension, uuid, kind, muzzle, dir, params, owner_eid, false, target_eid, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 4.5, 1.0);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::SwarmDrone => {
                if !edge || now < w.cannon_ready_at || !can_heat_mag {
                    return;
                }
                // Jammer altındaki araç hiçbir dron türünü atamaz.
                if sens.is_jammed(feed.vehicle, now) {
                    let _ = host.action_bar(uuid, Text::literal("[sbw] KARISTIRMA: dron atilamaz"));
                    let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    return;
                }
                let drone = usize::from(feed.ammo_idx).min(wdef.ammo.len() - 1);
                let ammo = &wdef.ammo[drone];
                // 360 radar dronu 8 yöne atılır: dolum 8 kat.
                let reload = u64::from(wdef.reload_ticks) * if drone == sensors::DRONE_RADAR360 { 8 } else { 1 };
                w.cannon_ready_at = now + reload;
                w.heat_mag.entry(hm_key).or_default().on_fire(wdef, unlimited);
                if drone != sensors::DRONE_SWARM {
                    let (eye, look) = (v3(feed.eye), v3(feed.look).normalize());
                    let from = muzzle + Vec3::new(0.0, 1.5, 0.0);
                    let speed = f64::from(ammo.velocity);
                    let msg = match drone {
                        sensors::DRONE_SCOUT | sensors::DRONE_RADAR360 | sensors::DRONE_JAMMER => {
                            sens.launch_line(drone, &player.dimension, feed.vehicle, from, look, speed);
                            format!("[sbw] {} atildi", ammo.name)
                        }
                        sensors::DRONE_LIGHT => {
                            let target = sensors::first_block(&*host, eye, look * 400.0);
                            sens.launch_lights(&*host, &player.dimension, feed.vehicle, from, target, look, speed);
                            format!("[sbw] {}: {:.0}, {:.0}, {:.0}", ammo.name, target.x, target.y, target.z)
                        }
                        sensors::DRONE_CAMERA => {
                            wb::queue_camera_drone(uuid);
                            "[sbw] Kamera Dronu: [Sag Tik] / [Shift] araca don".to_owned()
                        }
                        _ => return,
                    };
                    let _ = host.action_bar(uuid, Text::literal(msg));
                    let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 2.5, 1.4);
                    wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
                    return;
                }
                // Hedef: X kilidi; yoksa bakış konisindeki en uygun varlık (sorgu her tick açık tutulur).
                let target_eid = manual_target.or_else(|| {
                    let (eye, look) = (v3(feed.eye), v3(feed.look).normalize());
                    wb::snapshot(&player.dimension).and_then(|snap| {
                        snap.entities
                            .into_iter()
                            .filter(|e| e.entity_id as u64 != owner_eid && e.entity_id != feed.vehicle && e.player != Some(uuid))
                            .filter_map(|e| {
                                let c = Vec3::new((e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5);
                                let rel = c - eye;
                                let dist = rel.length();
                                let cos_a = rel.dot(look) / dist.max(1e-6);
                                (dist > 4.0 && dist < 120.0 && cos_a > 0.95 && sens.lockable(&*host, feed.vehicle, eye, &e, now))
                                    .then_some((e.entity_id, (1.0 - cos_a) * 100.0 + dist * 0.02))
                            })
                            .min_by(|a, b| a.1.total_cmp(&b.1))
                            .map(|(id, _)| id)
                    })
                });
                // Hedefsiz: nişangâh yönüne düz saldırı; hedefli: önce tırmanıp üstten dalış.
                let launch_dir = if target_eid.is_some() { Vec3::new(dir.x * 0.4, 0.9, dir.z * 0.4).normalize() } else { v3(feed.look).normalize() };
                let params = OrdnanceParams {
                    speed: f64::from(ammo.velocity), max_speed: 1.8, accel: 0.05, gravity: 0.0, drag: 0.0,
                    turn_rate: 0.40, top_attack: target_eid.is_some(), impact_detonate: true, bounces: false, fuse_ticks: 0,
                    smoke_ticks: 0, max_life: ammo.life, explosion_damage: f64::from(ammo.explosion_damage),
                    explosion_radius: f64::from(ammo.explosion_radius), direct_damage: f64::from(ammo.damage),
                };
                // Sürü: SWARM_SIZE dron, yelpaze halinde çıkar; her biri düşük hasarlı (vehicle_weapon SWARM_DRONE_SHELLS).
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                for i in 0..SWARM_SIZE {
                    let a = (i as f64 / SWARM_SIZE as f64) * std::f64::consts::TAU;
                    let off = Vec3::new(a.cos() * 0.9, 1.5 + 0.15 * (i % 2) as f64, a.sin() * 0.9);
                    let d = (launch_dir + Vec3::new(a.cos() * 0.35, 0.0, a.sin() * 0.35)).normalize();
                    self.spawn_ordnance_payload(&player.dimension, uuid, OrdnanceKind::JavelinMissile, muzzle + off, d, params, owner_eid, false, target_eid, PAYLOAD_SWARM_DRONE, pen);
                }
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 3.5, 1.2);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            WeaponKind::Mortar => {
                if !edge || now < w.cannon_ready_at {
                    return;
                }
                let ammo = &wdef.ammo[usize::from(feed.ammo_idx).min(wdef.ammo.len() - 1)];
                if !take_ammo(host, ammo.item, direct(ammo.item)) {
                    let _ = host.play_sound(SND_DRY, feed.muzzle, 8, 1.0, 1.0);
                    return;
                }
                w.cannon_ready_at = now + u64::from(wdef.reload_ticks);
                // Topçu işaretleyici varsa o noktaya yüksek kavisli balistik çözümle ateş et; yoksa bakış yönünde 45°+ kavis.
                let (launch_dir, speed) = if let Some(tgt) = w.artillery_target {
                    let dx = tgt[0] - muzzle.x;
                    let dy = tgt[1] - muzzle.y;
                    let dz = tgt[2] - muzzle.z;
                    let horiz = (dx * dx + dz * dz).sqrt().max(1.0);
                    let t_flight = (horiz / 1.35).clamp(25.0, 110.0);
                    let g = f64::from(ammo.gravity);
                    let vx = dx / t_flight;
                    let vz = dz / t_flight;
                    let vy = (dy + 0.5 * g * t_flight * t_flight) / t_flight;
                    let v = Vec3::new(vx, vy, vz);
                    (v.normalize(), v.length().clamp(0.8, 3.8))
                } else {
                    let elev = dir.y.clamp(0.45, 0.96);
                    let h = (1.0 - elev * elev).max(0.01).sqrt();
                    let hlen = (dir.x * dir.x + dir.z * dir.z).sqrt().max(1e-4);
                    (Vec3::new(dir.x / hlen * h, elev, dir.z / hlen * h), f64::from(ammo.velocity))
                };
                let is_smoke = ammo.explosion_radius <= 0.0;
                let kind = if is_smoke { OrdnanceKind::SmokeGrenade } else { OrdnanceKind::RocketTbg };
                let params = OrdnanceParams {
                    speed, max_speed: speed.max(2.5), accel: 0.0, gravity: f64::from(ammo.gravity),
                    drag: 0.0, turn_rate: 0.0, top_attack: false, impact_detonate: !is_smoke, bounces: false,
                    fuse_ticks: if is_smoke { 45 } else { 0 }, smoke_ticks: if is_smoke { 240 } else { 0 },
                    max_life: ammo.life, explosion_damage: f64::from(ammo.explosion_damage),
                    explosion_radius: f64::from(ammo.explosion_radius), direct_damage: f64::from(ammo.damage),
                };
                let pen = vw::vehicle_weapon_penetration(wdef.id, ammo.shell, ammo.item) as u8;
                self.spawn_turret_ordnance(&player.dimension, uuid, kind, muzzle + Vec3::new(0.0, 0.8, 0.0), launch_dir, params, owner_eid, false, None, pen);
                let _ = host.play_sound(wdef.fire_sound, feed.muzzle, 7, 5.0, 1.0);
                wb::mark_turret_shot(feed.vehicle, feed.turret_idx);
            }
            // Duman / Flare koltuk silahı olarak seçilmez; V tuşu `fire_smoke` ile.
            WeaponKind::Smoke | WeaponKind::Flare => {}
        }
    }

    /// Uçuştaki mermi listesine ekler (sınır MAX_FLIGHTS).
    pub(super) fn push_flight(&self, dimension: &str, owner: u128, bullet: Bullet, hit_kind: HitKind, cannon: Option<CannonShot>, penetration: u8) {
        let mut flights = self.flights.lock().unwrap();
        if flights.len() >= MAX_FLIGHTS {
            flights.remove(0);
        }
        flights.push(Flight {
            id: self.next_ord_id.fetch_add(1, Ordering::Relaxed),
            dimension: dimension.to_owned(),
            owner,
            bullet,
            first_segment: true,
            hit_kind,
            special: false,
            cannon,
            penetration,
        });
        Self::refresh_queries_locked(&flights, &self.queries, dimension);
    }

    /// Top atışı: tek mermi (AP/HE/APFSDS) ya da `pellets` adet şarapnel saçması.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fire_cannon(&self, dimension: &str, owner: u128, owner_eid: u64, ammo: &AmmoDef, muzzle: Vec3, dir: Vec3, rng: &mut Rng, penetration: u8) {
        for _ in 0..ammo.pellets.max(1) {
            let shot = apply_calibrated_spread(dir, f64::from(ammo.spread), rng);
            let mut bullet = Bullet::new(
                muzzle, shot.normalize() * f64::from(ammo.velocity), f64::from(ammo.damage), 1.0, owner_eid,
            );
            bullet.gravity = f64::from(ammo.gravity);
            bullet.max_age = ammo.life;
            if ammo.shell == ShellKind::Grape {
                self.push_flight(dimension, owner, bullet, HitKind::Bullet, None, penetration);
            } else {
                let cannon = CannonShot {
                    pierce: PierceState::new(ammo.ap_durability),
                    pierces: ammo.shell.pierces(),
                    explosion_damage: f64::from(ammo.explosion_damage),
                    explosion_radius: f64::from(ammo.explosion_radius),
                };
                self.push_flight(dimension, owner, bullet, HitKind::Explosion, Some(cannon), penetration);
            }
        }
    }

    /// V: 8 duman bombası yelpazesi (-78.75 + 22.5*i derece, gövde yönüne göre), bekleme `reload_ticks`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fire_smoke(
        &self,
        host: &mut dyn Host,
        dimension: &str,
        owner: u128,
        owner_eid: u64,
        feed: &wb::VehicleFeed,
        w: &mut TurretWeapon,
        now: u64,
    ) {
        let Some(wdef) = vw::weapon(if feed.is_aircraft { vw::W_FLARE } else { vw::W_SMOKE }) else { return };
        if now < w.smoke_ready_at {
            return;
        }
        w.smoke_ready_at = now + if feed.is_aircraft { 20 } else { u64::from(wdef.reload_ticks) };
        let origin = v3(feed.smoke_origin);
        if feed.is_aircraft {
            // Hava aracı karşı tedbiri (Flare/Chaff): 8 parlayan fişek bırak; bu basışta her kilitli füze için toplam %35 sapma şansı.
            w.flare_until = now + 80;
            let mut flare_ids = [0u32; 8];
            {
                let mut flares = self.flares.lock().unwrap();
                for (i, slot) in flare_ids.iter_mut().enumerate() {
                    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                    let spread = (f64::from(feed.hull_yaw) + side * (65.0 + 12.0 * (i as f64))).to_radians();
                    let fid = self.next_ord_id.fetch_add(1, Ordering::Relaxed);
                    *slot = fid;
                    let pos = Vec3::new(origin.x - spread.sin() * 1.8, origin.y - 0.5, origin.z + spread.cos() * 1.8);
                    let spd = 0.55 + 0.08 * (i as f64);
                    let vel = Vec3::new(-spread.sin() * spd, -0.12 - 0.03 * ((i % 3) as f64), spread.cos() * spd);
                    flares.push(FlareDecoy {
                        id: fid,
                        dimension: dimension.to_owned(),
                        pos,
                        vel,
                        ttl: 80,
                    });
                    let _ = host.send_particles(&ParticleOptions::simple(ParticleType::Flame), None, arr(pos), [0.45, 0.3, 0.45], 0.12, 24);
                    let _ = host.send_particles(&ParticleOptions::simple(ParticleType::LargeSmoke), None, arr(pos), [0.5, 0.25, 0.5], 0.05, 10);
                }
            }
            // Bu araca kilitlenmiş her füze için bu flare salvosunda toplam %35 şansla fişeklerden birine sapma.
            let mut diverted = 0usize;
            let mut ords = self.ordnances.lock().unwrap();
            for o in ords.iter_mut() {
                if o.decoy_id.is_none()
                    && (o.ent.locked_target == Some(feed.vehicle) || o.ent.locked_target == Some(owner_eid as u32))
                    && w.rng.next_f64() < 0.35
                {
                    o.ent.locked_target = None;
                    o.decoy_id = Some(flare_ids[diverted % flare_ids.len()]);
                    diverted += 1;
                }
            }
            let _ = host.play_sound("sbw:decoy_release", feed.smoke_origin, 7, 4.0, 1.0);
            let msg = if diverted > 0 {
                format!("[sbw] FLARE / CHAFF! ({diverted} füze saptı)")
            } else {
                "[sbw] FLARE / CHAFF bırakıldı!".to_owned()
            };
            let _ = host.action_bar(owner, Text::literal(msg));
            return;
        }
        let lift = 25f64.to_radians();
        for i in 0..8 {
            let yaw = (f64::from(feed.hull_yaw) - 78.75 + 22.5 * f64::from(i)).to_radians();
            // Horizon yönü: yaw 0 = +Z, yaw arttıkça -X'e.
            let dir = Vec3::new(-yaw.sin() * lift.cos(), lift.sin(), yaw.cos() * lift.cos());
            let mut params = OrdnanceParams::for_grenade(OrdnanceKind::SmokeGrenade);
            params.speed = 1.5;
            params.max_speed = 1.5;
            self.spawn_turret_ordnance(dimension, owner, OrdnanceKind::SmokeGrenade, origin, dir, params, owner_eid, false, None, vw::PenetrationClass::Weak as u8);
        }
        let _ = host.play_sound(wdef.fire_sound, feed.smoke_origin, 7, 4.0, 1.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn spawn_turret_ordnance(
        &self,
        dimension: &str,
        owner: u128,
        kind: OrdnanceKind,
        pos: Vec3,
        dir: Vec3,
        params: OrdnanceParams,
        owner_eid: u64,
        wire: bool,
        target_eid: Option<u32>,
        penetration: u8,
    ) {
        self.spawn_ordnance_payload(dimension, owner, kind, pos, dir, params, owner_eid, wire, target_eid, 0, penetration);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn spawn_ordnance_payload(
        &self,
        dimension: &str,
        owner: u128,
        kind: OrdnanceKind,
        pos: Vec3,
        dir: Vec3,
        params: OrdnanceParams,
        owner_eid: u64,
        wire: bool,
        target_eid: Option<u32>,
        payload: u8,
        penetration: u8,
    ) {
        let oid = self.next_ord_id.fetch_add(1, Ordering::Relaxed);
        let ent = OrdnanceEntity::spawn(oid, kind, pos, dir, Vec3::ZERO, params, owner_eid, target_eid);
        // Hedef sorgusu (`ord_target_query_id`) ilk konumla açılır; yoksa güdüm hedefi hiç görmez.
        let last_target_pos = target_eid.and_then(|tid| {
            wb::snapshot(dimension)?.entities.into_iter().find(|e| e.entity_id == tid).map(|e| {
                [(e.min[0] + e.max[0]) * 0.5, (e.min[1] + e.max[1]) * 0.5, (e.min[2] + e.max[2]) * 0.5]
            })
        });
        let mut ords = self.ordnances.lock().unwrap();
        if ords.len() >= MAX_ORDNANCES {
            ords.remove(0);
        }
        ords.push(ServerOrdnance { dimension: dimension.to_owned(), owner, ent, last_target_pos, wire, payload, penetration, decoy_id: None });
        Self::refresh_ord_queries_locked(&ords, &self.ord_queries, dimension);
    }
}
