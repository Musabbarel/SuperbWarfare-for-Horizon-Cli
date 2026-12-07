fn sbw_car_died(
    game: &mut crate::game::Game<'_>,
    m: &horizon_client::mobs::Mob,
) -> std::ops::ControlFlow<()> {
    if horizon_client::mobs::sbw_vehicle_defs::vehicle(&m.kind.id).is_none() || game.remote.is_some() {
        return std::ops::ControlFlow::Continue(());
    }
    if !crate::game::sbw_world::is_broken(m.id) {
        // İlk kez canı bitti: broken (enkaz) durumuna geç, ana canın %10'u kadar enkaz canı ver.
        crate::game::sbw_world::set_broken(m.id, true);
        game.died.remove(&m.id);
        if let Some(car) = game.mobs.iter_mut().find(|o| o.id == m.id) {
            car.health = (car.attrs.max_health * 0.10).max(1.0);
            car.death_time = 0;
            car.removed = false;
            car.extra.scratch[3] = 0;
            car.velocity = horizon_core::geometry::Vec3::ZERO;
            car.needs_sync = true;
        }
        return std::ops::ControlFlow::Break(());
    }
    // Enkaz canı da bitti: küçük patlama + duman bulutu ile birlikte yok ol.
    crate::game::sbw_world::set_broken(m.id, false);
    crate::game::sbw_world::forget_vehicle(m.id);
    crate::game::sbw_car_inventory::on_death(game, m);
    let pos = [m.position.x, m.position.y + 1.0, m.position.z];
    let dim = game
        .native_acting_player()
        .map(|p| p.dimension)
        .unwrap_or_else(|| "minecraft:overworld".to_owned());
    let _ = game.native_explode(&dim, pos, 2.5, false, crate::game::native_explosions::NativeBlast::Keep);
    crate::game::sbw_world::push_wreck_blast(&dim, pos);
    std::ops::ControlFlow::Continue(())
}
