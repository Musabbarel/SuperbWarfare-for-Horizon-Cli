fn sbw_car_menu_valid(
    game: &crate::game::Game<'_>,
    id: i32,
    g: &horizon_client::lan::guest::Guest,
) -> std::ops::ControlFlow<bool> {
    crate::game::sbw_car_inventory::still_valid(game, id, g)
}
