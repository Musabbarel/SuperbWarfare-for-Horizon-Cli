fn sbw_car_drive_seat(game: &mut crate::game::Game<'_>) -> std::ops::ControlFlow<()> {
    crate::game::sbw_car_drive::position_rider(game)
}
