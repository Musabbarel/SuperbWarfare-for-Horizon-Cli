use super::{BlockPos, Game};
use horizon_client::{
    containers::ModBlockEntity,
    items::ItemStack,
    mobs::sbw_vehicle_defs::{Motor, car_bounds, vehicle},
    particles::ParticleType,
};
use horizon_core::geometry::{Aabb, Direction, Vec3};
use horizon_world::nbt::{Compound, JavaString, Tag};
use std::collections::HashMap;
use std::sync::Mutex;

static JUMP_COOLDOWN: Mutex<Option<HashMap<u64, u64>>> = Mutex::new(None);

fn number(nbt: &Compound, key: &str) -> i32 {
    match nbt.get(&JavaString::from(key)) { Some(Tag::Int(n)) => *n, _ => 0 }
}

fn store(nbt: &mut Compound, key: &str, value: i32) {
    if number(nbt, key) != value { nbt.insert(key.into(), Tag::Int(value)); }
}

fn facing(game: &Game<'_>, pos: [i32; 3]) -> Direction {
    match game.native_block_state_property(game.world.block(pos[0], pos[1], pos[2]), "facing") {
        Some("up") => Direction::Up, Some("down") => Direction::Down,
        Some("east") => Direction::East, Some("west") => Direction::West,
        Some("south") => Direction::South, _ => Direction::North,
    }
}

fn offset(pos: [i32; 3], dir: Direction) -> [i32; 3] {
    let step = dir.normal();
    std::array::from_fn(|i| pos[i] + step[i])
}

fn charger(game: &mut Game<'_>, pos: [i32; 3], be: &mut ModBlockEntity, creative: bool) {
    const CAP: i32 = 4_000_000;
    let mut energy = if creative { CAP } else { number(&be.nbt, "energy").clamp(0, CAP) };
    let mut burn = number(&be.nbt, "burn");
    if !creative && energy < CAP {
        if burn == 0 && let Some(Some(stack)) = be.items.first_mut() {
            if stack.count == 1 && let Some((taken, changed)) = game.native_item_energy_extract(stack, (CAP-energy).min(100_000)) {
                if taken > 0 { *stack = changed; energy += taken; }
            } else {
                burn = game.res.providers().burn_time(game.res.items(), stack, false).max(0);
                if burn > 0 {
                    stack.count -= 1;
                    if stack.count == 0 {
                        be.items[0] = game.res.items().get(&stack.item)
                            .and_then(|i| i.crafting_remainder.as_deref()).map(|id| ItemStack::new(id, 1));
                    }
                }
            }
        }
        if burn > 0 { burn -= 1; energy = (energy + 128).min(CAP); }
    }
    if let Some(Some(stack)) = be.items.get_mut(1) && stack.count == 1
        && let Some((n, charged)) = game.native_item_energy_insert(stack, energy.min(100_000)) && n > 0 {
        *stack = charged;
        energy -= n;
    }
    for dir in Direction::ALL {
        if energy == 0 { break; }
        energy -= game.native_energy_insert(offset(pos, dir), dir.opposite(), energy.min(100_000), false);
    }
    store(&mut be.nbt, "burn", burn);
    store(&mut be.nbt, "energy", if creative { CAP } else { energy });
}

fn biogas(game: &mut Game<'_>, pos: [i32; 3], be: &mut ModBlockEntity) {
    if game.world.game_time % 20 == 0 {
        let above = offset(pos, Direction::Up);
        let mut power = 0.0_f64;
        if game.native_block(above) == "minecraft:composter" {
            let area = Aabb::unit_cube(Vec3::new(above[0] as f64, above[1] as f64, above[2] as f64));
            for mob in &game.mobs {
                if mob.removed || !mob.alive() || !matches!(&*mob.kind.id, "minecraft:villager" | "minecraft:wandering_trader" | "sbw:senpai") { continue; }
                let bounds = mob.bounds();
                if bounds.intersects(area) {
                    let size = bounds.max_position().subtract(bounds.min_position());
                    power += (size.x + size.y + size.z) / 3.0 * if &*mob.kind.id == "sbw:senpai" {2.0} else {1.0};
                }
            }
            for p in game.native_server_players() {
                if p.dimension == game.dim.id() && p.health > 0.0 {
                    let [x,y,z] = p.position;
                    if area.intersects(Aabb::new(Vec3::new(x-0.3,y,z-0.3), Vec3::new(x+0.3,y+1.8,z+0.3))) { power += 1.0; }
                }
            }
        }
        let power = power.min(48.0);
        store(&mut be.nbt, "output", ((power - power * (power - 1.0) / 96.0) * 64.0) as i32);
    }
    let mut output = number(&be.nbt, "output");
    for dir in Direction::ALL {
        if output == 0 { break; }
        if dir != Direction::Up { output -= game.native_energy_insert(offset(pos, dir), dir.opposite(), output, false); }
    }
}

fn supply(game: &mut Game<'_>, pos: [i32; 3], be: &mut ModBlockEntity, creative: bool) {
    if game.world.game_time % 20 != 0 || be.items.iter().all(Option::is_none) { return; }
    let state = game.world.block(pos[0], pos[1], pos[2]);
    if game.native_block_state_property(state, "enabled") == Some("false") { return; }
    let [x,y,z] = offset(pos, facing(game, pos)).map(f64::from);
    let area = Aabb::unit_cube(Vec3::new(x,y,z));
    let Some(car) = game.mobs.iter().find(|m| !m.removed && m.alive() && vehicle(&m.kind.id).is_some() && m.bounds().intersects(area)) else {return};
    let id = car.id;
    let mut inventory = super::sbw_car_inventory::read_items(game, id);
    for slot in &mut be.items {
        let Some(stack) = slot else {continue};
        let mut left = stack.count;
        let max = game.res.items().get(&stack.item).map_or(1, |i| i.max_stack).max(1);
        for existing in inventory.iter_mut().flatten().filter(|s| s.same_item_same_components(stack)) {
            let count = left.min(max.saturating_sub(existing.count)); existing.count += count; left -= count;
        }
        for empty in inventory.iter_mut().filter(|s| s.is_none()) {
            if left == 0 {break;}
            let mut moved = stack.clone(); moved.count = left.min(max); left -= moved.count; *empty = Some(moved);
        }
        if !creative && left != stack.count { stack.count = left; if left == 0 { *slot = None; } }
    }
    super::sbw_car_inventory::write_items(game, id, &inventory);
}

fn deploy(game: &mut Game<'_>, pos: [i32; 3], be: &mut ModBlockEntity) {
    let on = game.native_neighbor_signal(game.dim.id(), pos) > 0;
    let was_on = number(&be.nbt, "powered") != 0;
    store(&mut be.nbt, "powered", i32::from(on));
    if !on || was_on { return; }
    let Some(slot) = be.items.iter_mut().find(|s| s.as_ref().is_some_and(|s| vehicle(&s.item).is_some() && &*s.item != "sbw:vehicle_assembling_table")) else {return};
    let stack = slot.as_mut().unwrap();
    let def = vehicle(&stack.item).unwrap();
    let dir = facing(game, pos);
    let yaw: f32 = match dir { Direction::North => 180.0, Direction::West => 90.0, Direction::East => -90.0, _ => 0.0 };
    let delta = dir.normal();
    let distance = 0.55 + def.half_length + def.center_z.abs();
    let point = Vec3::new(pos[0] as f64+0.5+delta[0] as f64*distance, pos[1] as f64 + delta[1] as f64, pos[2] as f64+0.5+delta[2] as f64*distance);
    let bounds = car_bounds(def, point, yaw);
    if !game.sbw_car_space_clear(bounds, None) || game.boat_entity_collision(bounds) { return; }
    let mut nbt = Compound::new();
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0)]));
    if game.native_summon(game.dim.id(), def.id, point.components(), nbt).is_some() {
        stack.count -= 1;
        if stack.count == 0 { *slot = None; }
    }
}

fn dir_yaw(dir: Direction) -> f32 {
    match dir {
        Direction::North => 180.0,
        Direction::West => 90.0,
        Direction::East => -90.0,
        _ => 0.0,
    }
}

/// `sbw:catapult_controller` veya bağlı ray hattındaki `sbw:aircraft_catapult` üzerindeki uçakları fırlatır.
pub(super) fn trigger_catapult(game: &mut Game<'_>, pos: [i32; 3]) -> bool {
    let pref = facing(game, pos);
    let dirs = [pref, Direction::North, Direction::South, Direction::East, Direction::West];
    let mut rail_dir = None;
    let mut rail_start = pos;
    for d in dirs {
        let next = offset(pos, d);
        if game.native_block(next) == "sbw:aircraft_catapult" {
            rail_dir = Some(d);
            rail_start = next;
            break;
        }
    }
    let dir = rail_dir.unwrap_or(pref);
    let mut rails = vec![pos];
    if rail_dir.is_some() {
        let mut cur = rail_start;
        for _ in 0..32 {
            if game.native_block(cur) != "sbw:aircraft_catapult" {
                break;
            }
            rails.push(cur);
            cur = offset(cur, dir);
        }
    }
    let yaw = dir_yaw(dir);
    let step = dir.normal();
    let launch_speed = 2.2_f32;
    let vx = step[0] as f64 * launch_speed as f64;
    let vz = step[2] as f64 * launch_speed as f64;
    let mut launched = 0usize;
    for mob in &mut game.mobs {
        if mob.removed || !mob.alive() {
            continue;
        }
        let Some(def) = vehicle(&mob.kind.id) else { continue };
        if !matches!(def.motor, Motor::Plane(_) | Motor::Airship(_)) {
            continue;
        }
        let on_rail = rails.iter().any(|&r| {
            let area = Aabb::new(
                Vec3::new(r[0] as f64 - 1.5, r[1] as f64 - 0.5, r[2] as f64 - 1.5),
                Vec3::new(r[0] as f64 + 2.5, r[1] as f64 + 3.5, r[2] as f64 + 2.5),
            );
            mob.bounds().intersects(area)
        });
        if !on_rail {
            continue;
        }
        mob.yaw = yaw;
        mob.velocity = Vec3::new(vx, 0.28, vz);
        super::sbw_car_drive::catapult_launch(mob.id, yaw, launch_speed);
        launched += 1;
    }
    for &r in rails.iter().step_by(2) {
        game.puffs_above_block(BlockPos::new(r[0], r[1], r[2]), ParticleType::Cloud);
    }
    let center = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let _ = game.native_level_play_sound(
        if launched > 0 { "minecraft:entity.firework_rocket.launch" } else { "minecraft:block.piston.extend" },
        center,
        7,
        2.0,
        if launched > 0 { 0.85 } else { 1.1 },
    );
    launched > 0
}

fn catapult(game: &mut Game<'_>, pos: [i32; 3], be: &mut ModBlockEntity) {
    let on = game.native_neighbor_signal(game.dim.id(), pos) > 0;
    let was_on = number(&be.nbt, "powered") != 0;
    store(&mut be.nbt, "powered", i32::from(on));
    if on && !was_on {
        let _ = trigger_catapult(game, pos);
    }
}

const CONTAINER_VEHICLES: &[&str] = &[
    "sbw:lav_150", "sbw:bmp_2", "sbw:yx_100", "sbw:m1a2", "sbw:t_90a",
    "sbw:ah_6", "sbw:a_10a", "sbw:truck", "sbw:speedboat", "sbw:air_sheep",
    "sbw:wheel_chair", "sbw:mortar", "sbw:tow", "sbw:mk_42",
];

/// Konteyner bloğunu açar: bloğu kaldırır, duman + metal sesi üretir; `spawn_vehicle` ise araç spawn eder.
pub(super) fn open_container(game: &mut Game<'_>, dim: &str, pos: [i32; 3], spawn_vehicle: bool) {
    let blk = game.native_block(pos);
    if !matches!(blk.as_str(), "sbw:container" | "sbw:small_container" | "sbw:lucky_container") {
        return;
    }
    let yaw = dir_yaw(facing(game, pos));
    if let Some(air) = game.pack.assets.registry.default_state("minecraft:air") {
        let _ = game.native_set_block(dim, pos, air, 3);
    }
    let center = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    game.puffs_above_block(BlockPos::new(pos[0], pos[1], pos[2]), ParticleType::Cloud);
    let _ = game.native_level_play_sound("minecraft:block.iron_door.open", center, 7, 1.4, 0.9);
    if spawn_vehicle {
        let seed = (game.world.game_time as u64)
            .wrapping_mul(6364136223846793005)
            .wrapping_add((pos[0] as i64 as u64).wrapping_mul(1442695040888963407))
            ^ (pos[2] as i64 as u64);
        let vid = CONTAINER_VEHICLES[(seed as usize) % CONTAINER_VEHICLES.len()];
        let mut nbt = Compound::new();
        nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0)]));
        let _ = game.native_summon(dim, vid, [center[0], pos[1] as f64 + 0.05, center[2]], nbt);
    }
}

/// Zıplama pedi (`sbw:jump_pad`) ve dikenli tel (`sbw:barbed_wire`) sunucu tick mantığı.
pub(super) fn tick_world_blocks(game: &mut Game<'_>, dimension: &str) {
    let now = game.world.game_time as u64;
    let hurt_tick = now % 12 == 0;
    let mut jump_effects: Vec<[i32; 3]> = Vec::new();
    let mut barbed_mobs: Vec<u32> = Vec::new();

    // 1) Oyuncular (sunucu iş parçacığında hepsi hub konuğu — tek oyunculuda pencere de).
    if let Some(mut host) = game.lan.take() {
        let probes: Vec<(u32, [f64; 3], bool)> = host
            .hub
            .guests
            .iter()
            .filter(|g| g.placed && g.loaded && !g.dead && !g.spectator() && g.dimension == dimension)
            .map(|g| (g.conn, g.position, g.creative()))
            .collect();
        for (conn, pos_p, creative) in probes {
            let bx = pos_p[0].floor() as i32;
            let by = pos_p[1].floor() as i32;
            let bz = pos_p[2].floor() as i32;
            let here = [bx, by, bz];
            let below = [bx, (pos_p[1] - 0.15).floor() as i32, bz];
            let b_here = game.native_block(here);
            let pad_pos = if b_here == "sbw:jump_pad" {
                Some(here)
            } else if game.native_block(below) == "sbw:jump_pad" {
                Some(below)
            } else {
                None
            };
            if let Some(pp) = pad_pos {
                let key = (u64::from(conn) << 32) | 1;
                let ok = {
                    let mut cd = JUMP_COOLDOWN.lock().unwrap();
                    let map = cd.get_or_insert_with(HashMap::new);
                    let ready = map.get(&key).is_none_or(|&t| now.saturating_sub(t) >= 8);
                    if ready { map.insert(key, now); }
                    ready
                };
                if ok {
                    let step = facing(game, pp).normal();
                    let _ = game.as_guest(&mut host, conn, |g| {
                        if let Some(p) = g.player.as_mut() {
                            p.velocity.y = 1.35;
                            p.velocity.x += step[0] as f64 * 0.35;
                            p.velocity.z += step[2] as f64 * 0.35;
                            p.fall_distance = 0.0;
                        }
                    });
                    jump_effects.push(pp);
                }
            }
            if hurt_tick && !creative && (b_here == "sbw:barbed_wire" || game.native_block([bx, by + 1, bz]) == "sbw:barbed_wire") {
                let _ = game.as_guest(&mut host, conn, |g| {
                    let _ = g.hurt_player_from(2.0, None, "minecraft:cactus", Some(None));
                });
            }
        }
        game.lan = Some(host);
    }

    // 2) Canlı mob'lar (araçlar hariç)
    let mob_probes: Vec<(usize, u32, [i32; 3], [i32; 3])> = game
        .mobs
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.removed && m.alive() && vehicle(&m.kind.id).is_none())
        .map(|(i, m)| {
            let bx = m.position.x.floor() as i32;
            let by = m.position.y.floor() as i32;
            let bz = m.position.z.floor() as i32;
            (i, m.id, [bx, by, bz], [bx, (m.position.y - 0.15).floor() as i32, bz])
        })
        .collect();
    for (idx, mob_id, here, below) in mob_probes {
        let b_here = game.native_block(here);
        let on_pad = b_here == "sbw:jump_pad" || game.native_block(below) == "sbw:jump_pad";
        if on_pad {
            let key = u64::from(mob_id) + 2;
            let ok = {
                let mut cd = JUMP_COOLDOWN.lock().unwrap();
                let map = cd.get_or_insert_with(HashMap::new);
                let ready = map.get(&key).is_none_or(|&t| now.saturating_sub(t) >= 8);
                if ready { map.insert(key, now); }
                ready
            };
            if ok {
                if let Some(m) = game.mobs.get_mut(idx) {
                    m.velocity.y = 1.25;
                    m.fall_distance = 0.0;
                }
                jump_effects.push(here);
            }
        }
        if hurt_tick && (b_here == "sbw:barbed_wire" || game.native_block([here[0], here[1] + 1, here[2]]) == "sbw:barbed_wire") {
            barbed_mobs.push(mob_id);
        }
    }

    for pp in jump_effects {
        game.puffs_above_block(BlockPos::new(pp[0], pp[1], pp[2]), ParticleType::Cloud);
        let _ = game.native_level_play_sound(
            "minecraft:entity.slime.jump",
            [pp[0] as f64 + 0.5, pp[1] as f64 + 0.3, pp[2] as f64 + 0.5],
            7,
            1.1,
            1.25,
        );
    }
    for id in barbed_mobs {
        let _ = game.sbw_damage_mob_cactus(id, 2.0);
    }
}

pub(super) fn tick(game: &mut Game<'_>, pos: [i32; 3], be: &mut ModBlockEntity) {
    match be.id.as_str() {
        "sbw:charging_station" => charger(game, pos, be, false),
        "sbw:creative_charging_station" => charger(game, pos, be, true),
        "sbw:biogas_generator" => biogas(game, pos, be),
        "sbw:superb_item_interface" => supply(game, pos, be, false),
        "sbw:creative_superb_item_interface" => supply(game, pos, be, true),
        "sbw:vehicle_deployer" => deploy(game, pos, be),
        "sbw:catapult_controller" => catapult(game, pos, be),
        "sbw:radar" => super::sbw_world::touch_radar_block(game.dim.id(), pos),
        _ => {}
    }
}
