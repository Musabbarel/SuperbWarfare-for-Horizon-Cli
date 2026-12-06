fn sbw_car_drive_board(
    game: &mut crate::game::Game<'_>,
    entity: i32,
    kind: &str,
    claimed: &mut bool,
) {
    crate::game::sbw_car_drive::board(game, entity, kind, claimed);
}
