fn sbw_car_store_items(game: &mut crate::game::Game<'_>, key: (i32, i32, i32)) {
    crate::game::sbw_car_inventory::store(game, key);
}
