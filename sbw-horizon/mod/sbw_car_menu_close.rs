fn sbw_car_menu_close(game: &mut crate::game::Game<'_>, key: (i32, i32, i32)) {
    crate::game::sbw_car_inventory::menu_closed(game, key);
}
