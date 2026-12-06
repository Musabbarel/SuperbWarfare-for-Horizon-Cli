// sbw: Game::native_level_tick_post HEAD (hook noktasi, ham target ile; bkz. horizon-mixin.toml).
// DOGRULANDI game/native_hooks.rs:2501 `pub(super) fn native_level_tick_post(&mut self, dimension: &str)`;
// cagri: game/levels.rs:505, yalniz sunucu/dedicated (`observe_level`, levels.rs:463-464), her seviye tick'inden sonra.
// Govde (trait dispatch -> api crate'inin `level_tick_post`'u) bu helper'dan SONRA calisir.
fn sbw_level_tick(game: &mut crate::game::Game<'_>, dimension: &str) {
    game.sbw_world_level_tick(dimension);
}
