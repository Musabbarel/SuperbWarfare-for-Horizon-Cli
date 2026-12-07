fn sbw_player_visible(game: &crate::game::Game<'_>) -> std::ops::ControlFlow<bool> {
    if let Some(index) = game.mount_index()
        && let Some(def) = horizon_client::mobs::sbw_vehicle_defs::vehicle(&game.mobs[index].kind.id)
    {
        let seat = crate::game::sbw_car_drive::local_seat();
        if def.seats.get(seat).is_some_and(|s| s.hide_rider) {
            return std::ops::ControlFlow::Break(false);
        }
    }
    std::ops::ControlFlow::Continue(())
}
