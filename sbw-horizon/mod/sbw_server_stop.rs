// sbw: Game::native_server_stopping HEAD (hook noktası "server_stopping" v1, native-hooks.json; bkz. horizon-mixin.toml).
// Düzenli kapanışta oyuncular bağlıyken ve kayıttan önce çalışır: ışık dronlarının yaktığı `minecraft:light`
// blokları söndürülür, dünyaya kalıcı yazılmaz.
fn sbw_server_stop(game: &mut crate::game::Game<'_>) {
    game.sbw_lights_off();
}
