fn sbw_car_solid_items(game: &crate::game::Game<'_>) -> std::ops::ControlFlow<Vec<Aabb>> {
    game.sbw_car_solid(false)
}
