fn sbw_car_died(game: &mut crate::game::Game<'_>, m: &horizon_client::mobs::Mob) {
    crate::game::sbw_car_inventory::on_death(game, m);
}
