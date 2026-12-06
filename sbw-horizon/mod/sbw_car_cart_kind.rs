fn sbw_car_cart_kind(game: &crate::game::Game<'_>) -> std::ops::ControlFlow<Option<CartKind>> {
    crate::game::sbw_car_inventory::cart_kind(game)
}
