use super::*;
use horizon_client::mod_api::{MenuClickedEvent, RightClickBlockEvent};
use std::sync::LazyLock;

const RESEARCH: &str = "sbw:blueprint_research_table";
const ASSEMBLY: &str = "sbw:vehicle_assembling_table";
const PAGE: usize = 45;

#[derive(serde::Deserialize)]
struct Recipe {
    research: bool,
    inputs: Vec<(String, u32)>,
    outputs: Vec<String>,
    count: u32,
    ticks: i64,
}

static RECIPES: LazyLock<Vec<Recipe>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/station_recipes.json")).expect("station recipes")
});

pub(super) struct Session {
    pub(super) window: i32,
    pos: [i32; 3],
    dimension: String,
    block: &'static str,
    recipes: Vec<usize>,
    page: usize,
    // Malzemeler ve sonuç, oyuncunun sunucu tick'inde tek işlemde aktarılır.
    pending: Option<(usize, Option<i64>)>,
}

fn arrow(label: &str) -> Option<ItemStack> {
    let mut stack = ItemStack::new("minecraft:arrow", 1);
    stack.data_mut().custom_name = Some(Tag::String(label.into()));
    Some(stack)
}

impl Session {
    fn slots(&self) -> Vec<Option<ItemStack>> {
        let mut slots = vec![None; 54];
        for (slot, &index) in self.recipes.iter().skip(self.page * PAGE).take(PAGE).enumerate() {
            let recipe = &RECIPES[index];
            let mut icon = ItemStack::new(&recipe.outputs[0], recipe.count);
            let mut lore: Vec<Tag> = recipe.inputs.iter()
                .map(|(id, n)| Tag::String(format!("{n} × {id}").as_str().into())).collect();
            if recipe.outputs.len() > 1 {
                lore.push(Tag::String("Rastgele plan".into()));
            }
            if recipe.ticks > 0 {
                lore.push(Tag::String(format!("{} sn", recipe.ticks as f32 / 20.0).as_str().into()));
            }
            icon.data_mut().other.push(("minecraft:lore".into(), Tag::List(lore)));
            slots[slot] = Some(icon);
        }
        if self.page > 0 { slots[45] = arrow("Önceki sayfa"); }
        if (self.page + 1) * PAGE < self.recipes.len() { slots[53] = arrow("Sonraki sayfa"); }
        slots
    }
}

impl Recipe {
    fn payment(&self, host: &dyn Host) -> Option<Vec<(String, u32)>> {
        let mut inventory = host.carried_items();
        let mut payment = Vec::new();
        for (ingredient, count) in &self.inputs {
            let mut left = *count;
            for (item, supply) in &mut inventory {
                let matches = if let Some(tag) = ingredient.strip_prefix('#') {
                    host.server_item_in_tag(&ItemStack::new(item, 1), tag).unwrap_or(false)
                } else { item == ingredient };
                if matches && *supply > 0 {
                    let n = left.min(*supply);
                    *supply -= n;
                    left -= n;
                    payment.push((item.clone(), n));
                    if left == 0 { break; }
                }
            }
            if left > 0 { return None; }
        }
        Some(payment)
    }
}

static PENDING_STATION_OPEN: Mutex<Vec<(u128, String, [i32; 3], &'static str, &'static str)>> = Mutex::new(Vec::new());

impl Mod {
    pub(super) fn open_station(&self, host: &mut dyn Host, event: &RightClickBlockEvent) -> Flow {
        let (block, title) = match host.block(event.pos).as_str() {
            RESEARCH => (RESEARCH, "Plan Araştırma Masası"),
            ASSEMBLY => (ASSEMBLY, "Araç Montaj Masası"),
            _ => return Flow::Continue,
        };
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let mut q = PENDING_STATION_OPEN.lock().unwrap();
        if !q.iter().any(|(u, _, _, _, _)| *u == player.uuid) {
            q.push((player.uuid, player.dimension, event.pos, block, title));
        }
        Flow::Cancel
    }

    pub(super) fn flush_station_opens(&self, host: &mut dyn Host) {
        let reqs = std::mem::take(&mut *PENDING_STATION_OPEN.lock().unwrap());
        for (uuid, dimension, pos, block, title) in reqs {
            let mut session = Session {
                window: 0, pos, dimension, block, page: 0, pending: None,
                recipes: RECIPES.iter().enumerate().filter(|(_, r)| r.research == (block == RESEARCH))
                    .map(|(i, _)| i).collect(),
            };
            if let Some(window) = host.open_menu(uuid, 6, Text::literal(title), session.slots()) {
                session.window = window;
                self.stations.lock().unwrap().insert(uuid, session);
            }
        }
    }

    pub(super) fn station_click(&self, host: &mut dyn Host, e: &MenuClickedEvent) {
        let mut sessions = self.stations.lock().unwrap();
        let Some(s) = sessions.get_mut(&e.uuid) else { return };
        if s.window != e.window || e.mode != 0 || e.button != 0 || s.pending.is_some() { return; }
        match e.slot {
            45 if s.page > 0 => s.page -= 1,
            53 if (s.page + 1) * PAGE < s.recipes.len() => s.page += 1,
            0..=44 => {
                if let Some(&index) = s.recipes.get(s.page * PAGE + e.slot as usize) {
                    s.pending = Some((index, None));
                }
                return;
            }
            _ => return,
        }
        host.set_menu_items(e.uuid, s.slots());
    }

    pub(super) fn station_tick(&self, host: &mut dyn Host) {
        let Some(p) = host.acting_player() else { return };
        let mut sessions = self.stations.lock().unwrap();
        let Some(s) = sessions.get_mut(&p.uuid) else { return };
        let dist: f64 = s.pos.iter().zip(p.position).map(|(&x, y)| (f64::from(x) + 0.5 - y).powi(2)).sum();
        if p.dimension != s.dimension || dist > 64.0 || p.health <= 0.0 || p.game_mode == 3
            || host.block(s.pos) != s.block {
            sessions.remove(&p.uuid);
            drop(sessions);
            host.close_menu(p.uuid);
            return;
        }
        let Some((index, ready)) = s.pending else { return };
        let Some(now) = host.level(&p.dimension).and_then(|l| host.level_game_time(l)) else { return };
        if ready.is_some_and(|end| now < end) { return; }
        let recipe = &RECIPES[index];
        let unlimited = p.game_mode == 1 || host.count_items("sbw:creative_ammo_box") > 0;
        let payment = if unlimited { Some(Vec::new()) } else { recipe.payment(host) };
        s.pending = None;
        let Some(payment) = payment else {
            host.action_bar(p.uuid, Text::literal("Malzemeler eksik"));
            return;
        };
        if ready.is_none() && recipe.ticks > 0 {
            s.pending = Some((index, Some(now + recipe.ticks)));
            host.action_bar(p.uuid, Text::literal("Araştırma başladı"));
            return;
        }
        let choice = Rng::new(now as u64 ^ p.uuid as u64).next_u64() as usize % recipe.outputs.len();
        let result = &recipe.outputs[choice];
        if host.room_for(result) < recipe.count {
            host.action_bar(p.uuid, Text::literal("Envanterde yer yok"));
            return;
        }
        // Aynı oyuncunun tek tick'i içinde, carried_items ve take_items aynı düz yığınları kullanır.
        for (item, count) in payment { host.take_items(&item, count); }
        host.give_items(result, recipe.count);
        host.action_bar(p.uuid, Text::literal("Üretim tamamlandı"));
    }
}
