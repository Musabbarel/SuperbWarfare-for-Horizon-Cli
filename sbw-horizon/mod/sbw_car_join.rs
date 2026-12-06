fn sbw_car_join(game: &mut crate::game::Game<'_>, entity: u32, kind: &str) {
    if horizon_client::mobs::sbw_vehicle_defs::vehicle(kind).is_none() {
        return;
    }
    if let Some(mob) = game.mobs.iter_mut().find(|mob| mob.id == entity) {
        mob.no_ai = true;
        mob.silent = true;
        mob.persistent = true;
        mob.no_gravity = true;
        mob.extra.ints[5] = 0; // The template's despawn timer.
    }
}
