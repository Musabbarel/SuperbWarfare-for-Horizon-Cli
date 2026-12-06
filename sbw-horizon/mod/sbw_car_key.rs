fn sbw_car_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    // Araç envanteri G tuşunda (E vanilla envanteri açıyor; kullanıcı ayrı tuş istedi).
    if pressed && key == "key.keyboard.g" && matches!(game.screen, crate::game::Screen::Playing) {
        let _ = crate::game::sbw_car_inventory::open_menu(game);
    }
    // Alt+1..9 koltuk, sol tık ateş (sbw_car_drive.rs).
    crate::game::sbw_car_drive::on_key(game, key, pressed);
}
