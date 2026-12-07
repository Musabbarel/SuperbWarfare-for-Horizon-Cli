fn sbw_machine_tick(game: &mut crate::game::Game<'_>, pos: [i32; 3], entity: &mut horizon_client::containers::ModBlockEntity) {
    crate::game::sbw_machines::tick(game, pos, entity)
}
