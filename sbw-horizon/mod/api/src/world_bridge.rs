//! sbw dunya koprusu: api crate'inin, mixin modulu `horizon_client::game::sbw_world`'e
//! (mod/sbw_world.rs) erisim yuzu.
//!
//! Neden veri burada degil: mixin helper'lari ve `[[module]]`'ler horizon-client crate'inin
//! ICINE derlenir; bu api crate'i ise horizon-client'e BAGIMLIDIR (docs/native-mods.md:3349-3355,
//! "it depends on the game instead of the game depending on it"). Yani oyun kodu `mod_sbw::...`'i
//! goremez (dongu olurdu); tersi mumkun: launcher bu crate'in `horizon-client` bagimliligini
//! stage'deki, mixin'leri UYGULANMIS `crates/horizon-client`'e path olarak cevirir
//! (DOGRULANDI launcher/src/native_mods.rs:2295 apply -> :2320 api::stage(&fresh, ..);
//! launcher/src/native_mods/api.rs:191-193 `path_dep("../../crates/horizon-client")`).
//! `visibility = "pub"` modul `pub mod sbw_world` olur (varsayilan `pub(crate) mod`, cihazdaki
//! launcher-veri/native/stage game.rs:18138 `pub(crate) mod veinminer {`), `game` de lib.rs:8'de
//! `pub mod game;` => `horizon_client::game::sbw_world` buradan gorunur.
//! DOGRULANMADI: `visibility = "pub"`'in tam olarak `pub mod` urettigi (astral-cruiser kullaniyor,
//! cikti gorulmedi) ve bu crate'in bagimsiz `cargo check`'i (git horizon-client'te modul yok).
//!
//! Zamanlama: mixin, sunucunun her seviye tick'inin sonunda (`native_level_tick_post` HEAD)
//! (1) o boyuttaki hasar isteklerini uygular, (2) kayitli sorgu kutularina degen canli mob ve
//! oyunculari toplar. Bu crate'in `level_tick_post` trait hook'u AYNI cagrida, mixin'den SONRA
//! calisir: orada okunan liste o tick'in son halidir. Baska bir hook'ta (inventory_tick vb.)
//! okunan liste en fazla bir tick eskidir; kuyruga konan hasar o tick'in sonunda uygulanir.
//! Yalniz sunucu iş parcaciginda (tek oyunculu "Server thread" ya da dedicated) dolar.

pub use horizon_client::game::sbw_world::{
    DamageRequest, DamageResult, EntityInfo, ExplosionRequest, HitKind, QueryBox, Snapshot,
    MAX_EXPLOSIONS, MAX_QUERIES, MAX_REQUESTS, MAX_RESULTS, REQUEST_TTL_PASSES,
    RADAR_MODE_RANGE, RADAR_MODE_SPEED, RADAR_MODE_TRIGGER, RadarLink, RadarTarget,
    radar_block_mode, set_radar_block_mode, link_radar, unlink_radar, radar_link_info, is_radar_discovered,
    touch_radar_block, break_blocks, set_break_blocks,
};
use horizon_client::game::sbw_world as raw;

/// Istemci (pencere): bir karenin kamera tepmesini (derece) biriktirir; mixin `native_frame` HEAD'i
/// (sbw_frame.rs -> `Game::sbw_camera_frame`) bir sonraki karede `turn_player` ile uygular.
/// `yaw` yRot'a eklenir; `pitch_up` > 0 kamerayi yukari kaldirir.
pub use horizon_client::game::sbw_world::add_camera_kick;

/// Arac/taret beslemesi (mod/sbw_world.rs `VehicleFeed`): mixin yazar, api okur.
pub use horizon_client::game::sbw_world::{
    EffectZone, VehicleFeed, VehicleInput, VehicleView, add_effect_zone, effect_zones, block_pierce, broken_positions,
    clear_client_state, client_input, feed, feed_for, feed_vehicle, feeds, forget_player, input, is_broken, last_vehicle, linked_drone,
    mark_turret_shot, player_name, queue_heal_player, queue_repair, queue_vehicle_consume, queue_vehicle_menu, request_drone_toggle, set_client_feed, set_input,
    take_forgotten_vehicles, take_smoke, take_vstates, MOD_KEYS, queue_light, queue_camera_drone, take_wreck_blasts, client_view, apply_client_vstates, VehicleState, with_client_input,
};

/// Sorgu kutusu ekler/gunceller (`id` anahtar). Bir sonraki seviye tick'inden itibaren toplanir.
pub fn set_query(id: u64, dimension: &str, min: [f64; 3], max: [f64; 3]) -> bool {
    raw::set_query(QueryBox { id, dimension: dimension.to_owned(), min, max })
}

/// Merkez + yaricap ile kutu (oyuncunun cevresi icin kisayol).
pub fn set_query_around(id: u64, dimension: &str, center: [f64; 3], radius: f64) -> bool {
    let r = radius.abs();
    set_query(
        id,
        dimension,
        [center[0] - r, center[1] - r, center[2] - r],
        [center[0] + r, center[1] + r, center[2] + r],
    )
}

pub fn remove_query(id: u64) {
    raw::remove_query(id)
}

pub fn clear_queries() {
    raw::clear_queries()
}

/// O boyutun son toplanan listesi.
pub fn snapshot(dimension: &str) -> Option<Snapshot> {
    raw::snapshot(dimension)
}

/// Son listeden verilen kutuya degen canli varliklar (kutu kayitli sorgularin icinde olmali).
pub fn entities_in(dimension: &str, min: [f64; 3], max: [f64; 3]) -> Vec<EntityInfo> {
    raw::entities_in(dimension, min, max)
}

/// Hasar istegi (oyuncu kaynakli). `amount` son miktar; `headshot` yalniz sonuca tasinir.
/// Hedef oyuncuysa pvp kurali ve takimlar uygulanir (oyuncu mermisi gibi).
pub fn queue_damage(
    dimension: &str,
    entity_id: u32,
    amount: f32,
    attacker: Option<u128>,
    headshot: bool,
    kind: HitKind,
    from: Option<[f64; 3]>,
    penetration: u8,
) -> bool {
    raw::queue_damage(DamageRequest {
        dimension: dimension.to_owned(),
        entity_id,
        amount,
        attacker,
        headshot,
        kind,
        from,
        penetration,
    })
}

/// Patlama istegi: sunucu seviyesinde `native_explode` calistirir (`radius <= 32.0`).
pub fn queue_explosion(
    dimension: &str,
    center: [f64; 3],
    radius: f32,
    fire: bool,
    break_blocks: bool,
) -> bool {
    raw::queue_explosion(ExplosionRequest {
        dimension: dimension.to_owned(),
        center,
        radius,
        fire,
        break_blocks,
    })
}

/// Uygulanmis isteklerin sonuclari (liste bosaltilir). Isabet isareti / olum bildirimi icin.
pub fn take_results() -> Vec<DamageResult> {
    raw::take_results()
}

/// Sunucu seviye-gecisi sayaci (her boyut tick'i +1); bayat liste tespiti icin.
pub fn current_pass() -> u64 {
    raw::current_pass()
}

/// Isin (ray) ile AABB kesisimi (slab yontemi): giris mesafesi `t` (0..=max_t) ya da None.
/// `dir` birim vektor olmak zorunda degil; `t` `dir` uzunlugu cinsindendir.
pub fn ray_aabb(origin: [f64; 3], dir: [f64; 3], min: [f64; 3], max: [f64; 3], max_t: f64) -> Option<f64> {
    let (mut t0, mut t1) = (0.0f64, max_t);
    for i in 0..3 {
        if dir[i].abs() < 1e-12 {
            if origin[i] < min[i] || origin[i] > max[i] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / dir[i];
        let (mut a, mut b) = ((min[i] - origin[i]) * inv, (max[i] - origin[i]) * inv);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        t0 = t0.max(a);
        t1 = t1.min(b);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// Isabet noktasi goz cizgisinin ustundeyse kafa vurusu say (SBW: goz yuksekliginin biraz altindan ustu).
/// `margin` kafa kutusunun goz cizgisinin altina inen payi (oyuncu icin ~0.25 blok).
pub fn is_headshot(hit_y: f64, e: &EntityInfo, margin: f64) -> bool {
    hit_y >= e.eye_y - margin && hit_y <= e.max[1] + 1e-6
}

/// Kayitli sorgunun listesinde isinin vurdugu en yakin varlik (atanin kendisi `skip` ile disarida).
pub fn raycast_entities(
    dimension: &str,
    origin: [f64; 3],
    dir: [f64; 3],
    max_t: f64,
    skip: Option<u32>,
) -> Option<(EntityInfo, f64)> {
    let snap = snapshot(dimension)?;
    snap.entities
        .into_iter()
        .filter(|e| Some(e.entity_id) != skip)
        .filter_map(|e| ray_aabb(origin, dir, e.min, e.max, max_t).map(|t| (e, t)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

pub fn queue_catapult(dimension: &str, pos: [i32; 3]) {
    raw::queue_block_action(dimension, raw::BlockAction::Catapult(pos));
}

pub fn queue_open_container(dimension: &str, pos: [i32; 3], spawn_vehicle: bool) {
    raw::queue_block_action(dimension, raw::BlockAction::OpenContainer(pos, spawn_vehicle));
}

#[cfg(test)]
mod tests {
    use super::ray_aabb;
    #[test]
    fn ray_hits_box() {
        let t = ray_aabb([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, -0.5], [3.0, 2.0, 0.5], 10.0);
        assert_eq!(t, Some(2.0));
        assert!(ray_aabb([0.0, 5.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, -0.5], [3.0, 2.0, 0.5], 10.0).is_none());
    }
}
