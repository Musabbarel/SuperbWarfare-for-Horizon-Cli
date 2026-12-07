// Araç envanteri (27 slot) + yakıt. Durum `game.persist.raw[araç id]["sbw_car"]` altında tutulur:
// Horizon `mob_to_nbt`te ham (yüklenen) bileşiği taban alır ve bilinmeyen anahtarları korur
// (entity_nbt.rs:58-62 `Base::tag`, persist.rs:1141-1146), yükte `remember` tüm bileşiği geri koyar
// (persist.rs:1251). Yani kayıt/yükleme için ayrı injection gerekmez.
use std::ops::ControlFlow;

use horizon_client::{
    containers::BlockEntity,
    items::ItemStack,
    mobs::{
        Mob,
        sbw_vehicle_defs::vehicle,
    },
    save::{decode_items, encode_items},
};
use horizon_world::nbt::{Compound, Tag};

use super::{
    Game, Screen,
    minecarts::{CART_KEY_Y, CartKind},
};

const KEY: &str = "sbw_car";
const SLOTS: usize = 27;
/// Dolu bir bidonun tam gazda verdiği sürüş süresi (tick).
const CAN_FUEL: f32 = 12000.0;
const FULL: &str = "sbw:jerry_can";
const EMPTY: &str = "sbw:jerry_can_empty";
const CREATIVE_BOX: &str = "sbw:creative_ammo_box";

fn menu_key(id: u32) -> (i32, i32, i32) {
    (i32::MAX - 15, CART_KEY_Y, id as i32)
}

fn is_car(game: &Game<'_>, id: u32) -> bool {
    game.mobs.iter().any(|m| m.id == id && vehicle(&m.kind.id).is_some())
}

/// Kural 4: yaratıcı modda, sürücünün envanterinde veya araç envanterinde creative ammo box varsa kaynak sınırsız.
pub(super) fn has_creative_box(game: &Game<'_>, id: u32) -> bool {
    read_items(game, id)
        .iter()
        .flatten()
        .any(|s| &*s.item == CREATIVE_BOX)
}

fn unlimited(game: &Game<'_>, id: u32) -> bool {
    game.creative
        || game
            .inventory
            .iter()
            .take(36)
            .chain(std::iter::once(&game.offhand))
            .flatten()
            .any(|s| &*s.item == CREATIVE_BOX)
        || has_creative_box(game, id)
}

/// Araç envanterinde `item` eşyasından kaç adet var (creative ammo box varsa u16::MAX).
pub(super) fn count_item(game: &Game<'_>, id: u32, item: &str) -> u16 {
    if item.is_empty() {
        return 0;
    }
    if has_creative_box(game, id) {
        return u16::MAX;
    }
    let total: u32 = read_items(game, id)
        .iter()
        .flatten()
        .filter(|s| &*s.item == item)
        .map(|s| s.count as u32)
        .sum();
    total.min(u16::MAX as u32) as u16
}

/// Araç envanterinden en fazla `want` adet `item` eşyası çeker; çekilen miktarı döner.
pub(super) fn take_item(game: &mut Game<'_>, id: u32, item: &str, want: u32) -> u32 {
    if want == 0 || item.is_empty() || !is_car(game, id) {
        return 0;
    }
    if has_creative_box(game, id) {
        return want;
    }
    let mut items = read_items(game, id);
    let mut taken = 0u32;
    for slot in &mut items {
        if taken >= want {
            break;
        }
        if let Some(stack) = slot
            && &*stack.item == item
            && stack.count > 0
        {
            let take = (want - taken).min(stack.count);
            stack.count = stack.count.saturating_sub(take);
            taken += take;
            if stack.count == 0 {
                *slot = None;
            }
        }
    }
    if taken > 0 {
        write_items(game, id, &items);
    }
    taken
}

fn state<'a>(game: &'a Game<'_>, id: u32) -> Option<&'a Tag> {
    game.persist.raw.get(&id)?.get(KEY)
}

fn state_mut<'a>(game: &'a mut Game<'_>, id: u32) -> &'a mut Compound {
    let raw = game.persist.raw.entry(id).or_insert_with(|| Tag::Compound(Compound::new()));
    if !matches!(raw, Tag::Compound(_)) {
        *raw = Tag::Compound(Compound::new());
    }
    let Tag::Compound(map) = raw else { unreachable!() };
    let slot = map.entry(KEY.into()).or_insert_with(|| Tag::Compound(Compound::new()));
    if !matches!(slot, Tag::Compound(_)) {
        *slot = Tag::Compound(Compound::new());
    }
    let Tag::Compound(inner) = slot else { unreachable!() };
    inner
}

fn fuel(game: &Game<'_>, id: u32) -> f32 {
    match state(game, id).and_then(|s| s.get("Fuel")) {
        Some(Tag::Float(bits)) => f32::from_bits(*bits),
        _ => CAN_FUEL * 0.5,
    }
}

pub fn fuel_ratio(game: &Game<'_>, id: u32) -> f32 {
    if unlimited(game, id) {
        1.0
    } else {
        (fuel(game, id) / CAN_FUEL).clamp(0.0, 1.0)
    }
}

fn set_fuel(game: &mut Game<'_>, id: u32, value: f32) {
    state_mut(game, id).insert("Fuel".into(), Tag::Float(value.max(0.0).to_bits()));
}

/// Açık menü varsa kaynak o (menü kapanınca raw'ın üstüne yazar), yoksa raw.
pub(super) fn read_items(game: &Game<'_>, id: u32) -> Vec<Option<ItemStack>> {
    if let Some(BlockEntity::Chest(items)) = game.world.block_entities.get(&menu_key(id)) {
        return items.clone();
    }
    decode_items(state(game, id).and_then(|s| s.get("Items")), SLOTS)
}

pub(super) fn write_items(game: &mut Game<'_>, id: u32, items: &[Option<ItemStack>]) {
    state_mut(game, id).insert("Items".into(), encode_items(items));
    if let Some(BlockEntity::Chest(open)) = game.world.block_entities.get_mut(&menu_key(id)) {
        *open = items.to_vec();
    }
}

fn is_full_can(slot: &Option<ItemStack>) -> bool {
    // Tek bidon/slot: item json'da max_stack_size = 1.
    slot.as_ref().is_some_and(|s| &*s.item == FULL && s.count == 1)
}

/// Araç ileri/geri gidebilir mi? Depoda yakıt ya da envanterde dolu bidon varsa evet.
pub fn has_fuel(game: &Game<'_>, car: &Mob) -> bool {
    unlimited(game, car.id)
        || fuel(game, car.id) > 0.0
        || read_items(game, car.id).iter().any(is_full_can)
}

/// Araç `speed` (blok/tick) hızla hareket etti; yakıt düşülür (orijinal: energyCost = rate*|power|,
/// burada güç = hız / azami ileri hız). Depo bitince envanterdeki dolu bidon çekilir.
pub fn consume_fuel(game: &mut Game<'_>, index: usize, speed: f32) {
    let car = &game.mobs[index];
    let Some(def) = vehicle(&car.kind.id) else {
        return;
    };
    let id = car.id;
    if unlimited(game, id) {
        return;
    }
    let left = fuel(game, id) - speed / def.drive.max_forward_speed;
    if left > 0.0 {
        set_fuel(game, id, left);
        return;
    }
    let mut items = read_items(game, id);
    let Some(slot) = items.iter_mut().find(|s| is_full_can(s)) else {
        set_fuel(game, id, 0.0);
        return;
    };
    if let Some(stack) = slot {
        stack.item = EMPTY.into();
    }
    write_items(game, id, &items);
    set_fuel(game, id, left + CAN_FUEL);
}

/// LAN / sunucu: binilen aracın 27 slotluk sandık menüsünü konuğa açar (`sbw:vmenu`).
pub(super) fn open_menu_for_guest(game: &mut Game<'_>, uuid: u128) -> bool {
    let Some(id) = super::sbw_world::feed_for(uuid).map(|f| f.vehicle) else {
        return false;
    };
    if !game.mobs.iter().any(|m| m.id == id && m.alive() && !m.removed && vehicle(&m.kind.id).is_some()) {
        return false;
    }
    let Some(mut host) = game.lan.take() else {
        return false;
    };
    let conn = host
        .hub
        .guests
        .iter()
        .find(|g| g.placed && g.loaded && g.uuid == uuid && g.dimension == game.dim.id())
        .map(|g| g.conn);
    let Some(conn) = conn else {
        game.lan = Some(host);
        return false;
    };
    let key = menu_key(id);
    let items = read_items(game, id);
    game.world.block_entities.insert(key, BlockEntity::Chest(items.clone()));
    game.world.block_names.insert(key, "Araç Envanteri".into());
    game.guest_close_all(&mut host, conn);
    let title = horizon_protocol::text::literal("Araç Envanteri");
    let slots = horizon_client::lan::menu::Slots::Block(key);
    host.hub
        .open_container(conn, "minecraft:generic_9x3", title, key, slots, items, None);
    game.lan = Some(host);
    true
}

/// `chest_vehicle_still_valid` HEAD: SBW aracı canlı ve yakındaysa LAN konuğunun menüsü açık kalır.
pub fn still_valid(
    game: &Game<'_>,
    id: i32,
    guest: &horizon_client::lan::guest::Guest,
) -> ControlFlow<bool> {
    let uid = id as u32;
    let Some(mob) = game.mobs.iter().find(|m| m.id == uid && vehicle(&m.kind.id).is_some()) else {
        return ControlFlow::Continue(());
    };
    if mob.removed || !mob.alive() || guest.dimension != game.dim.id() {
        return ControlFlow::Break(false);
    }
    let dx = mob.position.x - guest.position[0];
    let dy = mob.position.y - guest.position[1];
    let dz = mob.position.z - guest.position[2];
    ControlFlow::Break(dx * dx + dy * dy + dz * dz <= 144.0)
}

/// E tuşu: sürülen araçsa 27 slotluk "yer tutucu sandık" menüsü (boats.rs:1372-1386 düzeni).
pub fn open_menu(game: &mut Game<'_>) -> ControlFlow<bool> {
    let Some(id) = game.riding else {
        return ControlFlow::Continue(());
    };
    if game.remote.is_some()
        || !game.mobs.iter().any(|m| m.id == id && m.alive() && !m.removed && vehicle(&m.kind.id).is_some())
    {
        return ControlFlow::Continue(());
    }
    let key = menu_key(id);
    let items = read_items(game, id);
    game.world.block_entities.insert(key, BlockEntity::Chest(items));
    game.world.block_names.insert(key, "Araç Envanteri".into());
    game.container = Some(key);
    game.screen = Screen::Inventory;
    game.capture(false);
    game.right = false;
    ControlFlow::Break(true)
}

/// Menü ekranı sandık düzeniyle çizilsin diye (storage.rs:387-391 `chest_rows`).
pub fn cart_kind(game: &Game<'_>) -> ControlFlow<Option<CartKind>> {
    match game.container {
        Some(key) if key.1 == CART_KEY_Y && is_car(game, key.2 as u32) => {
            ControlFlow::Break(Some(CartKind::Chest))
        }
        _ => ControlFlow::Continue(()),
    }
}

/// `store_cart_items` HEAD: menüdeki eşyalar araca yazılır (yoksa kaybolurdu).
pub fn store(game: &mut Game<'_>, key: (i32, i32, i32)) {
    if key.1 != CART_KEY_Y || key.0 != i32::MAX - 15 || !is_car(game, key.2 as u32) {
        return;
    }
    let Some(BlockEntity::Chest(items)) = game.world.block_entities.get(&key) else {
        return;
    };
    let items = items.clone();
    write_items(game, key.2 as u32, &items);
}

/// `close_cart_container` HEAD: eşyalar kesin olarak `persist.raw`'a yazılır ve geçici sandık temizlenir.
pub fn menu_closed(game: &mut Game<'_>, key: (i32, i32, i32)) {
    if key.1 == CART_KEY_Y && key.0 == i32::MAX - 15 && is_car(game, key.2 as u32) {
        store(game, key);
        game.world.block_entities.remove(&key);
        game.world.block_names.remove(&key);
    }
}

/// `mob_died` HEAD: araç yok olunca envanteri yere düşer.
pub fn on_death(game: &mut Game<'_>, car: &Mob) {
    if vehicle(&car.kind.id).is_none() || game.remote.is_some() {
        return;
    }
    let id = car.id;
    let key = menu_key(id);
    let open = game.container == Some(key);
    store(game, key);
    let items = read_items(game, id);
    write_items(game, id, &vec![None; SLOTS]);
    game.world.block_entities.remove(&key);
    game.world.block_names.remove(&key);
    if open {
        game.container = None;
        game.screen = Screen::Playing;
        game.capture(true);
    }
    // Açık araç envanteri olan LAN konuklarının ekranını da kapat (S2).
    if let Some(mut host) = game.lan.take() {
        let targets: Vec<(u32, i32)> = host
            .hub
            .guests
            .iter()
            .filter_map(|g| {
                let m = g.menu.as_ref()?;
                (m.pos == Some(key)).then_some((g.conn, m.window))
            })
            .collect();
        for (conn, window) in targets {
            game.guest_close_all(&mut host, conn);
            host.hub.send_to(
                conn,
                &horizon_protocol::packets::play::Clientbound::ContainerClose(
                    horizon_protocol::packets::play::ContainerClose { container: window },
                ),
            );
        }
        game.lan = Some(host);
    }
    let at = [car.position.x, car.position.y + 0.5, car.position.z];
    for stack in items.into_iter().flatten() {
        let r = &mut game.world.random;
        let velocity = [
            (horizon_core::random::RandomSource::next_double(r) - 0.5) * 0.2,
            0.2,
            (horizon_core::random::RandomSource::next_double(r) - 0.5) * 0.2,
        ];
        game.spawn_item(stack, at, velocity, 10);
    }
}
