fn sbw_car_solid_player(game: &crate::game::Game<'_>) -> std::ops::ControlFlow<Vec<Aabb>> {
    game.sbw_car_solid(true)
}
