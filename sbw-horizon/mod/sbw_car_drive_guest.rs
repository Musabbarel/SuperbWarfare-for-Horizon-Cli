fn sbw_car_drive_guest(
    game: &crate::game::Game<'_>,
    host: &crate::game::lan::LanHost,
    conn: u32,
) {
    crate::game::sbw_car_drive::capture_guest_vehicles(game, host, conn);
}
