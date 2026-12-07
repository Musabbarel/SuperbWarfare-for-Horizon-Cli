fn sbw_car_place(
    game: &mut crate::game::Game<'_>,
    stack: &horizon_client::items::ItemStack,
    position: [i32; 3],
    face: [i32; 3],
    claimed: &mut bool,
) {
    if game.remote.is_some() || stack.item.as_ref() == "sbw:vehicle_assembling_table" {
        return;
    }
    if horizon_client::mobs::sbw_vehicle_defs::vehicle(stack.item.as_ref()).is_some() {
        game.sbw_place_car(position, face);
        *claimed = true;
    }
}
