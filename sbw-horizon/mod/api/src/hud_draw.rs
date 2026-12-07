//! HUD nişangâh, dürbün, hitmarker, füze kilit göstergesi ve 3B mühimmat primitifleri.

use std::time::Instant;

use horizon_client::game::sbw_grenade_models::{self, GrenadeModelSnapshot};
use horizon_client::mod_api::{Host, HudBatch, WorldPrimitives};

use crate::engine::ordnance::OrdnanceKind;
use crate::engine::proto::{LockMsg, OrdnanceSnap, ORDNANCE_FLAG_SMOKING};

fn grenade_item(kind: u8) -> Option<&'static str> {
    match OrdnanceKind::from_u8(kind)? {
        OrdnanceKind::HandGrenade => Some("sbw:hand_grenade"),
        OrdnanceKind::RgoGrenade => Some("sbw:rgo_grenade"),
        OrdnanceKind::SmokeGrenade => Some("sbw:m18_smoke_grenade"),
        _ => None,
    }
}

pub fn update_grenade_models(snaps: &[OrdnanceSnap]) {
    sbw_grenade_models::update(snaps.iter().filter_map(|snap| {
        Some(GrenadeModelSnapshot {
            id: snap.id,
            item: grenade_item(snap.kind)?,
            position: snap.pos,
            velocity: snap.vel,
            smoking: snap.flags & ORDNANCE_FLAG_SMOKING != 0,
        })
    }));
    // Roketler (yüke göre renkli 3B küçük roket) ve sürü dronları.
    let model = |snap: &OrdnanceSnap, item: &'static str| GrenadeModelSnapshot {
        id: snap.id,
        item,
        position: snap.pos,
        velocity: snap.vel,
        smoking: false,
    };
    sbw_grenade_models::update_rockets(snaps.iter().filter_map(|snap| {
        let kind = OrdnanceKind::from_u8(snap.kind)?;
        if !matches!(kind, OrdnanceKind::RocketStandard | OrdnanceKind::RocketTbg) {
            return None;
        }
        Some(model(snap, match snap.flags >> 4 {
            1 => "sbw:rocket_incendiary",
            2 => "sbw:rocket_poison",
            3 => "sbw:rocket_smoke",
            4 => "sbw:rocket_flash",
            _ => "sbw:small_rocket_model",
        }))
    }));
    sbw_grenade_models::update_drones(snaps.iter().filter(|s| s.flags >> 4 == 5).map(|s| model(s, "sbw:drone")));
}

/// Sensör dronları (`sbw:sdrones`): FPV dron modeliyle.
pub fn update_sensor_drones(snaps: &[OrdnanceSnap]) {
    sbw_grenade_models::update_sensor_drones(snaps.iter().map(|s| GrenadeModelSnapshot {
        id: s.id,
        item: "sbw:drone",
        position: s.pos,
        velocity: s.vel,
        smoking: false,
    }));
}

#[inline]
fn batch_center(batch: &HudBatch) -> (f32, f32) {
    (batch.width * 0.5, batch.height * 0.5)
}

#[inline]
fn fill_shadowed(
    host: &dyn Host,
    batch: &mut HudBatch,
    [x, y, w, h]: [f32; 4],
    fg: u32,
    bg: u32,
    off: f32,
) {
    host.fill(batch, [x + off, y + off, w, h], bg);
    host.fill(batch, [x, y, w, h], fg);
}

fn draw_corner_brackets(
    host: &dyn Host,
    batch: &mut HudBatch,
    cx: f32,
    cy: f32,
    rad: f32,
    arm: f32,
    th: f32,
    col: u32,
) {
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let vx = cx + sx * rad;
        let vy = cy + sy * rad;
        let hx = if sx < 0.0 { vx } else { vx - arm };
        let hy = if sy < 0.0 { vy } else { vy - th };
        let rx = if sx < 0.0 { vx } else { vx - th };
        let ry = if sy < 0.0 { vy } else { vy - arm };
        host.fill(batch, [hx, hy, arm, th], col);
        host.fill(batch, [rx, ry, th, arm], col);
    }
}

fn dir_or_up(vel: [f32; 3]) -> [f64; 3] {
    let [vx, vy, vz] = vel.map(f64::from);
    let len_sq = vx * vx + vy * vy + vz * vz;
    if len_sq > 1.0e-8 && len_sq.is_finite() {
        let inv = len_sq.sqrt().recip();
        [vx * inv, vy * inv, vz * inv]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn ordnance_style(kind: u8) -> (f64, u32, bool) {
    match kind {
        0 | 1 | 3 | 4 => (0.21, 0xFF55_6048, true),
        2 => (0.13, 0xFFD4_AA3A, false),
        5 => (0.21, 0xFF66_EEFF, true),
        _ => (0.21, 0xFF7A_8078, false),
    }
}

/// Kalça ateşi / nişan geçişi için ince 4 kollu taktik nişangâhı çizer.
pub fn draw_tactical_crosshair(host: &dyn Host, batch: &mut HudBatch, gap: f32, alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    let a = (alpha * 225.0) as u32;
    if a < 10 {
        return;
    }
    let a_bg = (alpha * 95.0) as u32;
    let (cx, cy) = batch_center(batch);
    let len = 4.5f32;
    let th = 0.8f32;
    let fg = (a << 24) | 0xF8_FFFF;
    let bg = a_bg << 24;

    let bars = [
        [cx - gap - len, cy - th * 0.5, len, th],
        [cx + gap, cy - th * 0.5, len, th],
        [cx - th * 0.5, cy - gap - len, th, len],
        [cx - th * 0.5, cy + gap, th, len],
    ];
    for rect in bars {
        fill_shadowed(host, batch, rect, fg, bg, 0.5);
    }
    host.fill(batch, [cx - 0.15, cy - 0.15, 0.9, 0.9], bg);
    host.fill(batch, [cx - 0.45, cy - 0.45, 0.9, 0.9], fg);
}

/// 1x refleks / red-dot (`scope == 1`) için mikro kırmızı nokta çizer.
pub fn draw_red_dot(host: &dyn Host, batch: &mut HudBatch) {
    let (cx, cy) = batch_center(batch);
    host.fill(batch, [cx - 1.2, cy - 1.2, 2.4, 2.4], 0x38FF_1818);
    host.fill(batch, [cx - 0.6, cy - 0.6, 1.2, 1.2], 0xF5FF_2626);
}

/// Yüksek yakınlaştırmalı dürbün (`2.5x+`) için dairesel maske ve mil-dot retikülü çizer.
pub fn draw_scope_overlay(host: &dyn Host, batch: &mut HudBatch) {
    let (w, h) = (batch.width, batch.height);
    let (cx, cy) = batch_center(batch);
    let r = (h.min(w) * 0.42).max(40.0);
    let dark = 0xF004_0608u32;

    // Daire dışındaki dört kenar dikdörtgen maskesi.
    host.fill(batch, [0.0, 0.0, w, (cy - r).max(0.0)], dark);
    host.fill(batch, [0.0, cy + r, w, (h - (cy + r)).max(0.0)], dark);
    host.fill(batch, [0.0, cy - r, (cx - r).max(0.0), r * 2.0], dark);
    host.fill(batch, [cx + r, cy - r, (w - (cx + r)).max(0.0), r * 2.0], dark);

    // 64 yatay şeritle pürüzsüz dairesel kenar kapatması.
    let steps = 64i32;
    let step_h = (r * 2.0) / steps as f32;
    for i in 0..steps {
        let y0 = cy - r + i as f32 * step_h;
        let dy = ((y0 + step_h * 0.5) - cy).abs().min(r);
        let dx = (r * r - dy * dy).max(0.0).sqrt();
        let left_w = (cx - dx) - (cx - r);
        if left_w > 0.25 {
            // Küçük üst üste binme ölçekli HUD koordinatlarında yatay dikiş boşluğunu önler.
            host.fill(batch, [cx - r, y0, left_w, step_h + 0.5], dark);
            host.fill(batch, [cx + dx, y0, left_w, step_h + 0.5], dark);
        }
    }

    // Daire içi ince artı çizgileri ve dış duplex kollar.
    let line_c = 0xCC00_0000u32;
    host.fill(batch, [cx - r, cy - 0.3, r * 2.0, 0.6], line_c);
    host.fill(batch, [cx - 0.3, cy - r, 0.6, r * 2.0], line_c);
    let post = r * 0.42;
    host.fill(batch, [cx - r, cy - 0.8, post, 1.6], line_c);
    host.fill(batch, [cx + r - post, cy - 0.8, post, 1.6], line_c);
    host.fill(batch, [cx - 0.8, cy + r - post, 1.6, post], line_c);

    // Mil-dot çentikleri.
    for k in 1..=4 {
        let d = k as f32 * (r * 0.11);
        host.fill(batch, [cx + d - 0.3, cy - 1.5, 0.6, 3.0], line_c);
        host.fill(batch, [cx - d - 0.3, cy - 1.5, 0.6, 3.0], line_c);
        host.fill(batch, [cx - 1.5, cy + d - 0.3, 3.0, 0.6], line_c);
        host.fill(batch, [cx - 1.5, cy - d - 0.3, 3.0, 0.6], line_c);
    }

    host.fill(batch, [cx - 0.6, cy - 0.6, 1.2, 1.2], 0xF5FF_2424);
}

/// İsabet / kafa vuruşu / öldürme için 260ms animasyonlu ince çarpı hitmarker çizer.
pub fn draw_hitmarker(host: &dyn Host, batch: &mut HudBatch, marker: Option<(Instant, bool, bool)>) {
    let Some((at, head, killed)) = marker else {
        return;
    };
    let secs = at.elapsed().as_secs_f32();
    if secs >= 0.26 {
        return;
    }
    let u = (secs / 0.26).clamp(0.0, 1.0);
    let fade = if u < 0.60 { 1.0 } else { 1.0 - (u - 0.60) / 0.40 };
    let a = (fade * 255.0).clamp(0.0, 255.0) as u32;
    let a_bg = (fade * 110.0).clamp(0.0, 255.0) as u32;
    let gap = 3.0 + 3.0 * (1.0 - u).powi(2);
    let steps = if killed { 6 } else { 5 };
    let dot = if killed { 1.3 } else if head { 1.15 } else { 1.0 };
    let rgb = if killed {
        0xFF_2B2B
    } else if head {
        0xFF_BB22
    } else {
        0xFF_FFFF
    };
    let fg = (a << 24) | rgb;
    let bg = a_bg << 24;
    let (cx, cy) = batch_center(batch);

    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        for i in 0..steps {
            let d = gap + i as f32 * 0.9;
            let px = cx + sx * d - dot * 0.5;
            let py = cy + sy * d - dot * 0.5;
            fill_shadowed(host, batch, [px, py, dot, dot], fg, bg, 0.5);
        }
    }
}

/// Güdümlü füze kilitlenme durumunu (`LOCKING` / `LOCKED`) ekran merkezinde çizer.
/// `pulse` parametresi `[0.0, 1.0]` arası yanıp sönme yoğunluğunu kontrol eder.
pub fn draw_lock_indicator(host: &dyn Host, batch: &mut HudBatch, lock: LockMsg, pulse: f32) {
    if lock.state == 0 {
        return;
    }
    let (cx, cy) = batch_center(batch);
    if lock.state == 1 {
        let prog = (f32::from(lock.progress) / 100.0).clamp(0.0, 1.0);
        let rad = 28.0 - 12.0 * prog;
        let col = 0xDDFF_BB33u32;
        draw_corner_brackets(host, batch, cx, cy, rad, 6.0, 1.0, col);

        let bar_w = 44.0f32;
        let bar_h = 2.0f32;
        let bx = cx - bar_w * 0.5;
        let by = cy + rad + 6.0;
        host.fill(batch, [bx, by, bar_w, bar_h], 0x7000_0000);
        let fill_w = (bar_w * prog).clamp(0.0, bar_w);
        if fill_w > 0.0 {
            host.fill(batch, [bx, by, fill_w, bar_h], col);
        }
    } else {
        let col = 0xEEFF_3333u32;
        draw_corner_brackets(host, batch, cx, cy, 14.0, 6.0, 1.2, col);
        let p = pulse.clamp(0.0, 1.0);
        let a = (110.0 + 135.0 * p) as u32;
        host.fill(batch, [cx - 1.5, cy - 1.5, 3.0, 3.0], (a << 24) | 0xFF_3333);
    }
}

/// Roket ve füze gövdelerini, kuyruk izlerini ve kilitli hedef kutusunu çizer.
pub fn draw_ordnance_primitives(
    primitives: &mut WorldPrimitives,
    items: &[OrdnanceSnap],
    lock: Option<LockMsg>,
) {
    for it in items {
        if grenade_item(it.kind).is_some() {
            continue;
        }
        let vdir = dir_or_up(it.vel);
        let (h, body_col, has_trail) = ordnance_style(it.kind);
        let min = std::array::from_fn(|i| it.pos[i] - h);
        let max = std::array::from_fn(|i| it.pos[i] + h);
        primitives.filled_box(min, max, body_col);

        if has_trail {
            let flame_end = std::array::from_fn(|i| it.pos[i] - vdir[i] * 1.1);
            let trail_end = std::array::from_fn(|i| it.pos[i] - vdir[i] * 2.6);
            primitives.line(it.pos, flame_end, 0xEEFF_8822, 2.5);
            primitives.line(flame_end, trail_end, 0x99CC_CCCC, 1.4);
        }

    }

    if let Some(lk) = lock
        && lk.has_target
        && lk.state > 0
    {
        let min = std::array::from_fn(|i| lk.target_pos[i] - f64::from(lk.target_half[i]));
        let max = std::array::from_fn(|i| lk.target_pos[i] + f64::from(lk.target_half[i]));
        let col = if lk.state == 2 {
            0xEEFF_3333
        } else {
            0xDDFF_CC33
        };
        primitives.box_outline(min, max, col, 1.5).through_walls();
    }
}

/// Direksiyon simidi ikonu (9x9), fill ile.
fn draw_steering_icon(host: &dyn Host, batch: &mut HudBatch, x: f32, y: f32, col: u32) {
    for r in [
        [2.0, 0.0, 5.0, 1.0], [2.0, 8.0, 5.0, 1.0], [0.0, 2.0, 1.0, 5.0], [8.0, 2.0, 1.0, 5.0],
        [1.0, 1.0, 1.0, 1.0], [7.0, 1.0, 1.0, 1.0], [1.0, 7.0, 1.0, 1.0], [7.0, 7.0, 1.0, 1.0],
        [1.0, 4.0, 7.0, 1.0], [4.0, 5.0, 1.0, 3.0],
    ] {
        host.fill(batch, [x + r[0], y + r[1], r[2], r[3]], col);
    }
}

/// Mermi ikonu (7x9), fill ile.
fn draw_bullet_icon(host: &dyn Host, batch: &mut HudBatch, x: f32, y: f32, alpha: u32) {
    let tip = (alpha << 24) | 0xC8_7A_30;
    let brass = (alpha << 24) | 0xE0_B0_40;
    host.fill(batch, [x + 2.0, y, 3.0, 1.0], tip);
    host.fill(batch, [x + 1.0, y + 1.0, 5.0, 2.0], tip);
    host.fill(batch, [x + 1.0, y + 3.0, 5.0, 5.0], brass);
    host.fill(batch, [x, y + 8.0, 7.0, 1.0], brass);
}

/// Arac koltuk listesi (orta sag): numara, simge (surucu = direksiyon, silahli = mermi), oturan.
/// `occupant` = oyuncunun kendi koltugunda gosterilen ad; diger koltuklar bos.
pub fn draw_seat_list(host: &dyn Host, batch: &mut HudBatch, seat: u8, seat_count: u8, armed_mask: u16, occupant: &str) {
    const ROW: f32 = 12.0;
    let title = "Koltuk (Alt+sayi)";
    let name_w = (0..seat_count)
        .map(|i| if i == seat { host.text_width(occupant) } else { host.text_width("bos") })
        .fold(host.text_width(title) - 32.0, f32::max);
    let w = name_w + 40.0;
    let h = (seat_count as f32 + 1.0) * ROW + 4.0;
    let (x, y) = (batch.width - w - 4.0, (batch.height - h) * 0.5);
    host.fill(batch, [x, y, w, h], 0x6000_0000);
    host.text(batch, title, [x + 4.0, y + 3.0], 0xCC_CC_CC, true);
    for i in 0..seat_count {
        let ry = y + 3.0 + (i as f32 + 1.0) * ROW;
        let mine = i == seat;
        if mine {
            host.fill(batch, [x + 1.0, ry - 1.0, w - 2.0, ROW], 0x9030_7030);
        }
        let (text_col, icon_col, alpha) = if mine { (0xFF_FF_55, 0xFF_FF_FF_55, 0xFF) } else { (0xAA_AA_AA, 0xFF_AA_AA_AA, 0xAA) };
        host.text(batch, &(i + 1).to_string(), [x + 4.0, ry + 1.0], text_col, true);
        if i == 0 {
            draw_steering_icon(host, batch, x + 13.0, ry, icon_col);
        }
        if armed_mask & (1 << i) != 0 {
            draw_bullet_icon(host, batch, x + 24.0, ry, alpha);
        }
        host.text(batch, if mine { occupant } else { "bos" }, [x + 35.0, ry + 1.0], text_col, true);
    }
}

/// Arac silahi mermi gostergesi (sag alt): silah adi, durum ve doldurma cubugu (`reload` 0..1, None = hazir).
pub fn draw_vehicle_ammo(host: &dyn Host, batch: &mut HudBatch, name: &str, status: &str, reload: Option<f32>) {
    let w = host.text_width(name).max(host.text_width(status)) + 28.0;
    let (x, y) = (batch.width - w - 4.0, batch.height - 52.0);
    host.fill(batch, [x, y, w, 30.0], 0x6000_0000);
    draw_bullet_icon(host, batch, x + 4.0, y + 4.0, 0xFF);
    host.text(batch, name, [x + 16.0, y + 3.0], 0xFF_FF_FF, true);
    let col = if reload.is_some() { 0xFF_AA_55 } else { 0x55_FF_55 };
    host.text(batch, status, [x + 16.0, y + 14.0], col, true);
    if let Some(f) = reload {
        host.fill(batch, [x + 2.0, y + 26.0, (w - 4.0) * f.clamp(0.0, 1.0), 2.0], 0xFF_FF_AA_55);
    }
}
