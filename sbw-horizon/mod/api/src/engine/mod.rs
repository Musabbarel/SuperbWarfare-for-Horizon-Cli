//! Superb Warfare silah motoru (Faz 0). Horizon'a bagimli DEGIL: tick bazli, saf Rust.
//!
//! ONEMLI: Bu dosya iki yerde derlenir.
//!  1. Bagimsiz crate olarak (`cargo test`, bu klasorde).
//!  2. `tools/sync-engine.sh` ile `mod/api/src/engine/` altina KOPYALANIP `mod engine;`
//!     olarak (launcher yalnizca `[api]` klasorunu sahneledigi icin ayri crate bagimliligi
//!     calismaz, bkz. launcher/src/native_mods/api.rs `stage`).
//! Bu yuzden dosyalar arasinda `crate::` DEGIL, `super::` / `self::` kullanilir.

pub mod aircraft;
pub mod ballistics;
pub mod boat;
pub mod car;
pub mod data;
pub mod geo;
pub mod gun;
pub mod ordnance;
pub mod progression;
pub mod proto;
pub mod recoil;
pub mod sbw_json;
pub mod spread;
pub mod track;
pub mod vehicle_weapon;
pub mod viewmodel;
pub mod vnet;

pub use data::{DamageReduce, FireMode, GunData};
pub use gun::{GunState, Persisted, Recoil, Shot, TickOutput};

#[cfg(test)]
mod tests;
