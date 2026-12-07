fn sbw_car_wheel(game: &mut crate::game::Game<'_>, steps: f32, claimed: &mut bool) {
    crate::game::sbw_car_drive::on_wheel(game, steps, claimed);
}
