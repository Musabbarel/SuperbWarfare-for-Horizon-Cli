use super::*;
use horizon_client::mod_api::{MenuClickedEvent, RightClickBlockEvent};

pub(super) struct RadarSession {
    pub(super) window: i32,
    pub(super) pos: [i32; 3],
    pub(super) dimension: String,
}

fn button(item: &str, name: &str, lore_lines: &[String]) -> Option<ItemStack> {
    let mut stack = ItemStack::new(item, 1);
    stack.data_mut().custom_name = Some(Tag::String(name.into()));
    if !lore_lines.is_empty() {
        let lore: Vec<Tag> = lore_lines.iter().map(|s| Tag::String(s.as_str().into())).collect();
        stack.data_mut().other.push(("minecraft:lore".into(), Tag::List(lore)));
    }
    Some(stack)
}

fn build_slots(uuid: u128, dimension: &str, pos: [i32; 3]) -> Vec<Option<ItemStack>> {
    let mut slots = vec![None; 27];
    let mode = wb::radar_block_mode(dimension, pos);
    let link = wb::radar_link_info(uuid);
    let linked_here = link.as_ref().is_some_and(|l| l.dimension == dimension && l.pos == pos);
    let target_count = link.as_ref().map_or(0, |l| l.targets.len());

    let mode_tag = |m: u8, label: &str| {
        if mode == m { format!("[AKTİF] {label}") } else { label.to_owned() }
    };

    slots[10] = button(
        if mode == wb::RADAR_MODE_RANGE { "minecraft:lime_stained_glass_pane" } else { "minecraft:spyglass" },
        &mode_tag(wb::RADAR_MODE_RANGE, "Mesafe Modu (1000m)"),
        &[
            "Menzil: 1000 blok".into(),
            "Hedef: Yüzey ve uçan tüm canlılar".into(),
            "Yenileme: 3 saniyede 1".into(),
        ],
    );
    slots[12] = button(
        if mode == wb::RADAR_MODE_SPEED { "minecraft:lime_stained_glass_pane" } else { "minecraft:sugar" },
        &mode_tag(wb::RADAR_MODE_SPEED, "Hız Modu (500m)"),
        &[
            "Menzil: 500 blok".into(),
            "Hedef: Yüzey ve uçan tüm canlılar".into(),
            "Yenileme: Anlık".into(),
        ],
    );
    slots[14] = button(
        if mode == wb::RADAR_MODE_TRIGGER { "minecraft:lime_stained_glass_pane" } else { "minecraft:compass" },
        &mode_tag(wb::RADAR_MODE_TRIGGER, "Tetik Modu (3000m)"),
        &[
            "Menzil: 3000 blok".into(),
            "Hedef: Yalnızca SBW araçları ve dronlar".into(),
            "Yenileme: 0.5 saniyede 1".into(),
        ],
    );
    slots[16] = if linked_here {
        button(
            "minecraft:redstone_block",
            "Bağlantıyı Kes",
            &[
                "Durum: Kaska bağlı".into(),
                format!("Tespit edilen hedef: {target_count}"),
                "NVG/FLIR ve araçlarda harici keşif aktif".into(),
            ],
        )
    } else {
        button(
            "sbw:thermal_imaging_goggles",
            "Kaska Bağlan",
            &[
                "Durum: Bağlı değil".into(),
                "Tıkla: Radar hedeflerini kaskına ve araçlarına aktar".into(),
                "Duvar arkasından termal görünüm ve füze kilidi sağlar".into(),
            ],
        )
    };
    let mode_name = match mode {
        wb::RADAR_MODE_RANGE => "MESAFE (1000m / 3sn)",
        wb::RADAR_MODE_SPEED => "HIZ (500m / Anlık)",
        _ => "TETİK (3000m / Araç)",
    };
    slots[22] = button(
        "minecraft:beacon",
        "Radar Durumu",
        &[
            format!("Mod: {mode_name}"),
            format!("Bağlantı: {}", if linked_here { "BAĞLI" } else { "YOK" }),
            format!("Aktif Hedef: {target_count}"),
        ],
    );
    slots
}

static PENDING_RADAR_OPEN: Mutex<Vec<(u128, String, [i32; 3])>> = Mutex::new(Vec::new());

impl Mod {
    pub(super) fn open_radar(&self, host: &mut dyn Host, event: &RightClickBlockEvent) -> Flow {
        if host.block(event.pos) != "sbw:radar" {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        wb::touch_radar_block(&player.dimension, event.pos);
        let mut q = PENDING_RADAR_OPEN.lock().unwrap();
        if !q.iter().any(|(u, _, _)| *u == player.uuid) {
            q.push((player.uuid, player.dimension, event.pos));
        }
        Flow::Cancel
    }

    pub(super) fn flush_radar_opens(&self, host: &mut dyn Host) {
        let reqs = std::mem::take(&mut *PENDING_RADAR_OPEN.lock().unwrap());
        for (uuid, dimension, pos) in reqs {
            let slots = build_slots(uuid, &dimension, pos);
            if let Some(window) = host.open_menu(uuid, 3, Text::literal("Radar İstasyonu"), slots) {
                self.radars.lock().unwrap().insert(
                    uuid,
                    RadarSession { window, pos, dimension },
                );
            }
        }
    }

    pub(super) fn radar_click(&self, host: &mut dyn Host, e: &MenuClickedEvent) {
        let (pos, dim) = {
            let guard = self.radars.lock().unwrap();
            let Some(s) = guard.get(&e.uuid) else { return };
            if s.window != e.window || e.mode != 0 || e.button != 0 {
                return;
            }
            (s.pos, s.dimension.clone())
        };
        let center = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
        let vol = settings_guide::sound_scale();
        match e.slot {
            10 => {
                wb::set_radar_block_mode(&dim, pos, wb::RADAR_MODE_RANGE);
                let _ = host.play_sound("sbw:radar_search_start", center, 7, 1.0 * vol, 1.0);
            }
            12 => {
                wb::set_radar_block_mode(&dim, pos, wb::RADAR_MODE_SPEED);
                let _ = host.play_sound("sbw:radar_search_start", center, 7, 1.0 * vol, 1.2);
            }
            14 => {
                wb::set_radar_block_mode(&dim, pos, wb::RADAR_MODE_TRIGGER);
                let _ = host.play_sound("sbw:radar_search_start", center, 7, 1.0 * vol, 0.85);
            }
            16 => {
                let linked_here = wb::radar_link_info(e.uuid)
                    .is_some_and(|l| l.dimension == dim && l.pos == pos);
                if linked_here {
                    wb::unlink_radar(e.uuid);
                    let _ = host.play_sound("sbw:radar_search_end", center, 7, 1.0 * vol, 1.0);
                } else {
                    wb::link_radar(e.uuid, &dim, pos);
                    let _ = host.play_sound("sbw:radar_search_start", center, 7, 1.2 * vol, 1.1);
                }
            }
            _ => return,
        }
        host.set_menu_items(e.uuid, build_slots(e.uuid, &dim, pos));
    }
}
