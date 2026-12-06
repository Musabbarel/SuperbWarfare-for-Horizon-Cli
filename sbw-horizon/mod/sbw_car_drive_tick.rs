fn sbw_car_drive_tick(
    game: &mut crate::game::Game<'_>,
    keys: horizon_client::sprint::Keys,
) -> std::ops::ControlFlow<bool> {
    crate::game::sbw_car_drive::tick(game, keys)
}
