//! Faz 8: Mod Ayarları Ekranı (patlama blok kırma, GPU partikül yoğunluğu, ses seviyesi)
//! ve Sayfalı Tarif & Silah Rehberi (`sbw:monitor` Shift+Sağ Tık ile açılır).

use super::*;
use horizon_client::mod_api::MenuClickedEvent;
use std::sync::{LazyLock, atomic::{AtomicU8, Ordering}};

/// 0 = Düşük, 1 = Orta, 2 = Yüksek (varsayılan).
static PARTICLE_DENSITY: AtomicU8 = AtomicU8::new(2);
/// 0 = %40, 1 = %70, 2 = %100 (varsayılan).
static SOUND_LEVEL: AtomicU8 = AtomicU8::new(2);

pub(super) fn particle_density() -> u8 {
    PARTICLE_DENSITY.load(Ordering::Relaxed)
}

pub(super) fn sound_scale() -> f32 {
    match SOUND_LEVEL.load(Ordering::Relaxed) {
        0 => 0.4,
        1 => 0.7,
        _ => 1.0,
    }
}

#[derive(serde::Deserialize)]
struct GuideRecipe {
    research: bool,
    inputs: Vec<(String, u32)>,
    outputs: Vec<String>,
    count: u32,
}

static GUIDE_RECIPES: LazyLock<Vec<GuideRecipe>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/station_recipes.json")).unwrap_or_default()
});

const GUIDE_PAGE: usize = 45;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PanelKind {
    Settings,
    Guide { page: usize },
}

pub(super) struct PanelSession {
    pub(super) window: i32,
    pub(super) kind: PanelKind,
}

fn btn(item: &str, name: &str, lore_lines: &[String]) -> Option<ItemStack> {
    let mut stack = ItemStack::new(item, 1);
    stack.data_mut().custom_name = Some(Tag::String(name.into()));
    if !lore_lines.is_empty() {
        let lore: Vec<Tag> = lore_lines.iter().map(|s| Tag::String(s.as_str().into())).collect();
        stack.data_mut().other.push(("minecraft:lore".into(), Tag::List(lore)));
    }
    Some(stack)
}

fn settings_slots() -> Vec<Option<ItemStack>> {
    let mut slots = vec![None; 27];
    let bb = wb::break_blocks();
    slots[10] = btn(
        if bb { "minecraft:tnt" } else { "minecraft:obsidian" },
        &format!("Patlama Blok Kırma: {}", if bb { "AÇIK" } else { "KAPALI" }),
        &[
            "Tıkla: Patlamaların blok kırmasını aç/kapa".into(),
            "Tüm patlayıcılar ve araç toplarına uygulanır".into(),
        ],
    );
    let pd = particle_density();
    let (pd_item, pd_name) = match pd {
        0 => ("minecraft:gray_dye", "DÜŞÜK"),
        1 => ("minecraft:yellow_dye", "ORTA"),
        _ => ("minecraft:blaze_powder", "YÜKSEK"),
    };
    slots[12] = btn(
        pd_item,
        &format!("GPU Partikül Yoğunluğu: {pd_name}"),
        &[
            "Tıkla: Düşük / Orta / Yüksek arasında değiştir".into(),
            "Yüksek mod ekstra şok halkası ve kıvılcım çizer".into(),
        ],
    );
    let sl = SOUND_LEVEL.load(Ordering::Relaxed);
    let sl_name = match sl { 0 => "%40", 1 => "%70", _ => "%100" };
    slots[14] = btn(
        "minecraft:note_block",
        &format!("Mod Ses Seviyesi: {sl_name}"),
        &["Tıkla: %40 / %70 / %100 arasında değiştir".into()],
    );
    slots[16] = btn(
        "minecraft:knowledge_book",
        "Tarif & Silah Rehberini Aç",
        &[
            format!("Toplam {} istasyon tarifi + özel blok rehberi", GUIDE_RECIPES.len()),
            "Tıkla: Sayfalı rehbere geç".into(),
        ],
    );
    slots
}

fn guide_slots(page: usize) -> Vec<Option<ItemStack>> {
    let mut slots = vec![None; 54];
    let specials: &[(&str, &str, &[&str])] = &[
        ("sbw:radar", "Radar İstasyonu (3 Mod)", &[
            "Mesafe: 1000m / 3sn (tüm canlılar)",
            "Hız: 500m / Anlık (tüm canlılar)",
            "Tetik: 3000m (yalnız SBW araç & dronlar)",
            "Kaska Bağlan: NVG/FLIR ve araçlarda harici keşif",
        ]),
        ("sbw:catapult_controller", "Uçak Mancınığı", &[
            "Önüne aircraft_catapult rayı diz",
            "Sağ tık veya redstone ile uçakları fırlatır",
        ]),
        ("sbw:container", "Konteynerler", &[
            "container: Rastgele SBW aracı spawn eder",
            "small_container: Orijinal malzeme/mermi ganimeti",
            "lucky_container: Orijinal silah planı ganimeti",
        ]),
        ("sbw:jump_pad", "Zıplama Pedi & Dikenli Tel", &[
            "jump_pad: Üstüne basanı yüksek hızla fırlatır",
            "barbed_wire: Yavaşlatır ve kesik hasarı verir",
        ]),
    ];
    let total = specials.len() + GUIDE_RECIPES.len();
    let start = page * GUIDE_PAGE;
    for slot in 0..GUIDE_PAGE {
        let idx = start + slot;
        if idx >= total {
            break;
        }
        if idx < specials.len() {
            let (id, title, lines) = specials[idx];
            let lore: Vec<String> = lines.iter().map(|s| (*s).to_owned()).collect();
            slots[slot] = btn(id, title, &lore);
        } else {
            let r = &GUIDE_RECIPES[idx - specials.len()];
            let mut lore: Vec<String> = vec![
                if r.research { "İstasyon: Plan Araştırma Masası".into() } else { "İstasyon: Araç Montaj Masası".into() },
            ];
            for (in_id, n) in &r.inputs {
                lore.push(format!("  {n} × {in_id}"));
            }
            let out_id = r.outputs.first().map_or("minecraft:paper", String::as_str);
            let mut stack = ItemStack::new(out_id, r.count.max(1));
            let tags: Vec<Tag> = lore.iter().map(|s| Tag::String(s.as_str().into())).collect();
            stack.data_mut().other.push(("minecraft:lore".into(), Tag::List(tags)));
            slots[slot] = Some(stack);
        }
    }
    if page > 0 {
        slots[45] = btn("minecraft:arrow", "Önceki Sayfa", &[]);
    }
    slots[49] = btn("minecraft:comparator", "Ayarlara Dön", &[]);
    if (page + 1) * GUIDE_PAGE < total {
        slots[53] = btn("minecraft:arrow", "Sonraki Sayfa", &[]);
    }
    slots
}

static PENDING_PANEL_OPEN: Mutex<Vec<u128>> = Mutex::new(Vec::new());

impl Mod {
    pub(super) fn queue_settings_panel(&self, uuid: u128) {
        let mut q = PENDING_PANEL_OPEN.lock().unwrap();
        if !q.contains(&uuid) {
            q.push(uuid);
        }
    }

    pub(super) fn flush_panel_opens(&self, host: &mut dyn Host) {
        let reqs = std::mem::take(&mut *PENDING_PANEL_OPEN.lock().unwrap());
        for uuid in reqs {
            let _ = self.open_settings_panel(host, uuid);
        }
    }

    pub(super) fn open_settings_panel(&self, host: &mut dyn Host, uuid: u128) -> bool {
        if let Some(window) = host.open_menu(uuid, 3, Text::literal("SBW Mod Ayarları"), settings_slots()) {
            self.panels.lock().unwrap().insert(uuid, PanelSession { window, kind: PanelKind::Settings });
            return true;
        }
        false
    }

    pub(super) fn panel_click(&self, host: &mut dyn Host, e: &MenuClickedEvent) {
        let cur = {
            let guard = self.panels.lock().unwrap();
            let Some(s) = guard.get(&e.uuid) else { return };
            if s.window != e.window || e.mode != 0 || e.button != 0 {
                return;
            }
            s.kind
        };
        match cur {
            PanelKind::Settings => match e.slot {
                10 => {
                    wb::set_break_blocks(!wb::break_blocks());
                    host.set_menu_items(e.uuid, settings_slots());
                }
                12 => {
                    let next = (particle_density() + 1) % 3;
                    PARTICLE_DENSITY.store(next, Ordering::Relaxed);
                    host.set_menu_items(e.uuid, settings_slots());
                }
                14 => {
                    let next = (SOUND_LEVEL.load(Ordering::Relaxed) + 1) % 3;
                    SOUND_LEVEL.store(next, Ordering::Relaxed);
                    host.set_menu_items(e.uuid, settings_slots());
                }
                16 => {
                    if let Some(window) = host.open_menu(e.uuid, 6, Text::literal("SBW Tarif & Silah Rehberi"), guide_slots(0)) {
                        self.panels.lock().unwrap().insert(e.uuid, PanelSession { window, kind: PanelKind::Guide { page: 0 } });
                    }
                }
                _ => {}
            },
            PanelKind::Guide { page } => {
                let total = 4 + GUIDE_RECIPES.len();
                match e.slot {
                    45 if page > 0 => {
                        let np = page - 1;
                        if let Some(s) = self.panels.lock().unwrap().get_mut(&e.uuid) {
                            s.kind = PanelKind::Guide { page: np };
                        }
                        host.set_menu_items(e.uuid, guide_slots(np));
                    }
                    53 if (page + 1) * GUIDE_PAGE < total => {
                        let np = page + 1;
                        if let Some(s) = self.panels.lock().unwrap().get_mut(&e.uuid) {
                            s.kind = PanelKind::Guide { page: np };
                        }
                        host.set_menu_items(e.uuid, guide_slots(np));
                    }
                    49 => {
                        let _ = self.open_settings_panel(host, e.uuid);
                    }
                    _ => {}
                }
            }
        }
    }
}
