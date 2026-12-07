use super::Game;
use horizon_client::{containers::ModBlockEntity, items::ItemStack, mobs::sbw_vehicle_defs::{car_bounds, vehicle}};
use horizon_core::geometry::{Aabb, Direction, Vec3};
use horizon_world::nbt::{Compound, JavaString, Tag};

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

pub(super) fn tick(game: &mut Game<'_>, pos: [i32; 3], be: &mut ModBlockEntity) {
    match be.id.as_str() {
        "sbw:charging_station" => charger(game, pos, be, false),
        "sbw:creative_charging_station" => charger(game, pos, be, true),
        "sbw:biogas_generator" => biogas(game, pos, be),
        "sbw:superb_item_interface" => supply(game, pos, be, false),
        "sbw:creative_superb_item_interface" => supply(game, pos, be, true),
        "sbw:vehicle_deployer" => deploy(game, pos, be),
        _ => {}
    }
}
