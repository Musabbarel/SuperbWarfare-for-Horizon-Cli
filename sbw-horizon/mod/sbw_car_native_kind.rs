fn sbw_car_native_kind(mob: &horizon_client::mobs::Mob) -> std::ops::ControlFlow<String> {
    if horizon_client::mobs::sbw_vehicle_defs::vehicle(&mob.kind.id).is_some() {
        std::ops::ControlFlow::Break(mob.kind.id.clone())
    } else {
        std::ops::ControlFlow::Continue(())
    }
}
