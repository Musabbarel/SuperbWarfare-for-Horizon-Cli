// sbw: Game::native_chunk_load HEAD (hook = "chunk_load", version 1).
// Overworld'de ilk kez üretilen chunk'lara 6 SBW cevherini (orijinal Y/damar verileriyle) yerleştirir.
fn sbw_chunk_load(game: &mut crate::game::Game<'_>, dimension: &str, chunk: [i32; 2], new: bool) {
    game.sbw_generate_ores(dimension, chunk, new);
}
