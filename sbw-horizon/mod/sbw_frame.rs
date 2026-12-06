// sbw: Game::native_frame HEAD (hook noktasi "frame" v1, native-hooks.json; bkz. horizon-mixin.toml).
// DOGRULANDI game/native_hooks.rs:2216 `pub(super) fn native_frame(&mut self, elapsed: Duration)`;
// cagri game/extras.rs:64 (`extras_frame`, game.rs:18939), her kare.
// Govde (trait dispatch -> api crate'inin `frame`'i) bu helper'dan SONRA calisir: api'nin bu karede
// ekledigi tepme bir sonraki karede uygulanir (1 kare gecikme).
fn sbw_frame(game: &mut crate::game::Game<'_>) {
    game.sbw_camera_frame();
    game.sbw_car_audio_frame();
}
