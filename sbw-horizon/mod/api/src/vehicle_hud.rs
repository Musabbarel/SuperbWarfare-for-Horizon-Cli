//! Tank ve zırhlı araç HUD'u (Kayıt 28–29, 32):
//! - Orijinal PNG nişangâh dokuları (`sbw:gui/hud/{ru_apc,us_tank,cn_tank}`, `tv_frame`, `compass`)
//! - 512 blok lazer mesafe ölçer (`>500 m` -> `"--- m"`)
//! - Hız (km/h), pusula, taret/gövde yön göstergesi
//! - Basit termal renk filtresi (`[K]`) + tarama çizgileri (canlı çerçevesi `world_primitives`'te).

use horizon_client::mod_api::{Host, HudBatch};

use crate::engine::vehicle_weapon::{
    W_ANNIHILATOR_CANNON, W_AUTOCANNON_20MM, W_AUTOCANNON_25MM, W_AUTOCANNON_25MM_AA,
    W_AUTOCANNON_30MM, W_BOFORS_40MM, W_CANNON_M1A2, W_CANNON_T90, W_CANNON_YX100,
    W_CANNON_ZTZ99A, W_COAX_MG, W_COMMANDER_MG, W_HOWITZER_155MM, W_M102_105MM, W_PRISM_LASER,
    W_WAVEFORCE_BEAM,
};
use crate::engine::vnet::{RADAR_AIR, RADAR_DISCOVERED, RADAR_PLAYER, RADAR_VEHICLE, RadarContact};
use crate::world_bridge::{self as wb, VehicleFeed};

/// HUD çizgisi (kalın dörtgen).
fn line(host: &dyn Host, batch: &mut HudBatch, a: [f32; 2], b: [f32; 2], width: f32, color: u32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (nx, ny) = (-dy / l * width * 0.5, dx / l * width * 0.5);
    host.quad(batch, [[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]], color);
}

/// Dolu daire (üçgen dilimler).
fn disc(host: &dyn Host, batch: &mut HudBatch, c: [f32; 2], r: f32, color: u32) {
    const N: usize = 24;
    let p = |i: usize| {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        [c[0] + a.cos() * r, c[1] + a.sin() * r]
    };
    for i in 0..N {
        host.quad(batch, [c, c, p(i), p(i + 1)], color);
    }
}

fn ring(host: &dyn Host, batch: &mut HudBatch, c: [f32; 2], r: f32, width: f32, color: u32) {
    const N: usize = 32;
    let p = |i: usize| {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        [c[0] + a.cos() * r, c[1] + a.sin() * r]
    };
    for i in 0..N {
        line(host, batch, p(i), p(i + 1), width, color);
    }
}

/// Minecraft yönünden yaw (derece): `[-sin(y), _, cos(y)]`.
fn yaw_of(v: [f64; 3]) -> f32 {
    (-v[0]).atan2(v[2]).to_degrees() as f32
}

fn wrap(a: f32) -> f32 {
    (a + 540.0).rem_euclid(360.0) - 180.0
}

/// Gövdeye göre açı (saat yönü, yukarı = burun) -> ekran noktası.
fn polar(c: [f32; 2], rel_deg: f32, r: f32) -> [f32; 2] {
    let a = rel_deg.to_radians();
    [c[0] + a.sin() * r, c[1] - a.cos() * r]
}

/// Yön göstergesi (sol alt, can/yakıt çubuğunun üstü): gövde yukarı sabit; sarı = silah/taret, mavi = bakış,
/// "K" = kuzey. Altında gövdenin pusula yönü.
fn draw_heading(host: &dyn Host, batch: &mut HudBatch, feed: &VehicleFeed) {
    let r = 32.0f32;
    let c = [12.0 + r + 6.0, (batch.height - 72.0 - r).max(r + 4.0)];
    disc(host, batch, c, r + 3.0, 0x7000_0000);
    ring(host, batch, c, r, 1.2, 0xAA88_CC88);
    let hull = feed.hull_yaw;
    // Kuzey: yaw 180.
    let n = polar(c, wrap(180.0 - hull), r - 7.0);
    host.text(batch, "K", [n[0] - 2.5, n[1] - 4.0], 0xFF_66_55, true);
    // Gövde (burun yukarı).
    host.quad(batch, [[c[0] - 6.0, c[1] - 9.0], [c[0] + 6.0, c[1] - 9.0], [c[0] + 6.0, c[1] + 10.0], [c[0] - 6.0, c[1] + 10.0]], 0xCC90_B090);
    host.quad(batch, [[c[0], c[1] - 15.0], [c[0], c[1] - 15.0], [c[0] + 6.0, c[1] - 9.0], [c[0] - 6.0, c[1] - 9.0]], 0xEED0_F0D0);
    // Bakış (kamera).
    let look = wrap(yaw_of(feed.look) - hull);
    line(host, batch, c, polar(c, look, r - 2.0), 1.4, 0xDD55_CCFF);
    // Silah / taret namlusu.
    if feed.armed_seat {
        let gun = wrap(yaw_of(feed.dir) - hull);
        line(host, batch, c, polar(c, gun, r - 4.0), 2.6, 0xFFFF_D040);
        disc(host, batch, c, 3.5, 0xFFFF_D040);
    }
    let heading = (hull + 180.0).rem_euclid(360.0).round() as i32 % 360;
    let label = format!("GOVDE {heading:03}°");
    let tw = host.text_width(&label);
    host.text(batch, &label, [c[0] - tw * 0.5, c[1] + r + 5.0], 0xCC_EE_CC, true);
}

/// Radar (sağ üst, 300 blok, gövde yukarı): sarı = havada, kırmızı = keşfedilmiş, turuncu = araç, mavi = oyuncu,
/// küçük yeşil = yerdeki canlı. Yer altındakileri sunucu hiç yollamaz.
fn draw_radar(host: &dyn Host, batch: &mut HudBatch, feed: &VehicleFeed, contacts: &[RadarContact], jammed: bool) {
    const RANGE: f32 = 300.0;
    let r = 56.0f32;
    let c = [batch.width - r - 10.0, r + 10.0];
    disc(host, batch, c, r + 2.0, 0x8806_1A0E);
    for k in [1.0f32, 2.0, 3.0] {
        ring(host, batch, c, r * k / 3.0, 1.0, if k == 3.0 { 0xCC40_D060 } else { 0x5540_D060 });
    }
    line(host, batch, [c[0] - r, c[1]], [c[0] + r, c[1]], 1.0, 0x4040_D060);
    line(host, batch, [c[0], c[1] - r], [c[0], c[1] + r], 1.0, 0x4040_D060);
    if jammed {
        let blink = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() / 300)
            .is_multiple_of(2);
        let t = "JAMMED";
        let tw = host.text_width(t);
        host.text(batch, t, [c[0] - tw * 0.5, c[1] - 4.0], if blink { 0xFF_40_40 } else { 0x88_20_20 }, true);
        return;
    }
    let hull = f64::from(feed.hull_yaw).to_radians();
    let (fx, fz) = (-hull.sin(), hull.cos());
    let (rx, rz) = (-hull.cos(), -hull.sin());
    let s = r / RANGE;
    let mut sorted: Vec<&RadarContact> = contacts.iter().collect();
    // Önemliler (hava, keşif) en üstte çizilsin.
    sorted.sort_by_key(|k| k.flags & (RADAR_AIR | RADAR_DISCOVERED));
    for k in sorted {
        let (dx, dz) = (f64::from(k.dx), f64::from(k.dz));
        let (fwd, right) = ((dx * fx + dz * fz) as f32, (dx * rx + dz * rz) as f32);
        let p = [c[0] + right * s, c[1] - fwd * s];
        let (size, color) = if k.flags & RADAR_DISCOVERED != 0 {
            (if k.flags & RADAR_AIR != 0 { 4.0 } else { 3.0 }, 0xFFFF_4040)
        } else if k.flags & RADAR_AIR != 0 {
            (3.5, 0xFFFF_DD33)
        } else if k.flags & RADAR_VEHICLE != 0 {
            (2.4, 0xFFE0_9040)
        } else if k.flags & RADAR_PLAYER != 0 {
            (2.0, 0xFF40_C0FF)
        } else {
            (1.3, 0xCCA0_E0A0)
        };
        host.fill(batch, [p[0] - size * 0.5, p[1] - size * 0.5, size, size], color);
    }
    // Bakış yönü ve kendi aracı.
    let look = wrap(yaw_of(feed.look) - feed.hull_yaw);
    line(host, batch, c, polar(c, look, r), 1.0, 0x8855_CCFF);
    host.quad(batch, [[c[0], c[1] - 4.0], [c[0], c[1] - 4.0], [c[0] + 3.0, c[1] + 3.0], [c[0] - 3.0, c[1] + 3.0]], 0xFFFF_FFFF);
    let t = "RADAR 300m";
    let tw = host.text_width(t);
    host.text(batch, t, [c[0] - tw * 0.5, c[1] + r + 4.0], 0xAA_EE_AA, true);
}

/// Bu silah kimliği tank/ZMA HUD nişangâhını (ve termali) kullanır mı?
pub(crate) fn is_tank_weapon(weapon: u8) -> bool {
    matches!(
        weapon,
        W_CANNON_T90
            | W_CANNON_M1A2
            | W_CANNON_ZTZ99A
            | W_CANNON_YX100
            | W_HOWITZER_155MM
            | W_PRISM_LASER
            | W_AUTOCANNON_30MM
            | W_AUTOCANNON_25MM
            | W_AUTOCANNON_25MM_AA
            | W_AUTOCANNON_20MM
            | W_COAX_MG
            | W_COMMANDER_MG
            | W_ANNIHILATOR_CANNON
            | W_WAVEFORCE_BEAM
            | W_BOFORS_40MM
            | W_M102_105MM
    )
}

fn crosshair_sprite(weapon: u8) -> (&'static str, u32) {
    match weapon {
        W_CANNON_M1A2 | W_AUTOCANNON_25MM | W_AUTOCANNON_25MM_AA => ("sbw:gui/hud/us_tank", 0xFF66_FF00),
        W_CANNON_ZTZ99A | W_CANNON_YX100 | W_HOWITZER_155MM | W_PRISM_LASER => ("sbw:gui/hud/cn_tank", 0xFF66_FF00),
        _ => ("sbw:gui/hud/ru_apc", 0xFFFF_C700),
    }
}

fn draw_full_sprite(host: &dyn Host, batch: &mut HudBatch, name: &str, size: [f32; 2], dst: [f32; 4]) -> bool {
    host.sprite(batch, name, [0.0, 0.0, size[0], size[1]], dst)
}

/// 512 blok boyunca namlu/bakış ışınında ilk katı bloğun mesafesini ölçer (istemci blok sorgusu).
fn measure_range(host: &dyn Host, origin: [f64; 3], dir: [f64; 3]) -> Option<f64> {
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    if !len.is_finite() || len < 1e-6 {
        return None;
    }
    let d = [dir[0] / len, dir[1] / len, dir[2] / len];
    let mut dist = 2.0f64;
    let mut last = [i32::MIN; 3];
    while dist <= 512.0 {
        let p = [
            (origin[0] + d[0] * dist).floor() as i32,
            (origin[1] + d[1] * dist).floor() as i32,
            (origin[2] + d[2] * dist).floor() as i32,
        ];
        if p != last {
            last = p;
            if !host.block_collision(p).is_empty() {
                return Some(dist);
            }
        }
        dist += if dist < 64.0 { 0.5 } else if dist < 200.0 { 1.0 } else { 2.0 };
    }
    None
}

fn draw_fallback_reticle(host: &dyn Host, batch: &mut HudBatch, cx: f32, cy: f32, side: f32, color: u32) {
    let r = side * 0.28;
    host.fill(batch, [cx - r, cy - 0.5, r * 2.0, 1.0], color);
    host.fill(batch, [cx - 0.5, cy - r * 0.45, 1.0, r * 1.45], color);
    for k in 1..=3 {
        let dy = k as f32 * (r * 0.22);
        let hw = (14.0 - k as f32 * 2.5).max(4.0);
        host.fill(batch, [cx - hw, cy + dy, hw * 2.0, 1.0], color);
    }
}

fn draw_compass(host: &dyn Host, batch: &mut HudBatch, yaw_deg: f32, color: u32) {
    let cx = batch.width * 0.5;
    let y = 10.0f32;
    let heading = (yaw_deg.rem_euclid(360.0)).round() as i32 % 360;
    let card = match ((heading + 22) / 45) % 8 {
        0 => "S",
        1 => "SW",
        2 => "W",
        3 => "NW",
        4 => "N",
        5 => "NE",
        6 => "E",
        _ => "SE",
    };

    const SW: f32 = 1024.0;
    const SH: f32 = 32.0;
    let box_w = 180.0f32;
    let x0 = cx - box_w * 0.5;
    host.fill(batch, [x0 - 2.0, y - 1.0, box_w + 4.0, 18.0], 0x5500_0000);
    let u_center = (SW * 0.5 + (yaw_deg / 360.0) * SW).rem_euclid(SW);
    let slice = SW * 0.35;
    let sx = (u_center - slice * 0.5).clamp(0.0, SW - slice);
    let _ = host.sprite(batch, "sbw:gui/hud/compass", [sx, 0.0, slice, SH], [x0, y, box_w, 14.0]);

    let label = format!("{card}  {heading:03}°");
    let tw = host.text_width(&label);
    host.fill(batch, [cx - tw * 0.5 - 4.0, y + 16.0, tw + 8.0, 11.0], 0x7000_0000);
    host.text(batch, &label, [cx - tw * 0.5, y + 18.0], color & 0x00FF_FFFF, true);
}

pub(crate) fn draw(
    host: &dyn Host,
    batch: &mut HudBatch,
    feed: &VehicleFeed,
    vision_mode: u8,
    manual_locked: bool,
    drone_bomb_used: bool,
    radar: &[RadarContact],
    jammed: bool,
) {
    let (w, h) = (batch.width, batch.height);
    let (cx, cy) = (w * 0.5, h * 0.5);
    let view = wb::client_view(feed.vehicle);
    let kmh = (view.speed.abs() * 72.0).round() as i32;
    let is_tank = feed.armed_seat && is_tank_weapon(feed.weapon);

    // 1. Termal (1 = FLIR) veya Gece Görüşü (2 = NVG): görüntü işleme `render_fx.rs` world_drawn shader'ında yapılır;
    // burada yalnızca üst bilgi etiketi çizilir.
    if !feed.no_avionics {
        if vision_mode == 1 {
            let tag = "[K] TERMAL (FLIR)  |  [K] Gece Gorusu";
            let tw = host.text_width(tag);
            host.fill(batch, [cx - tw * 0.5 - 4.0, 32.0, tw + 8.0, 12.0], 0x8800_0000);
            host.text(batch, tag, [cx - tw * 0.5, 34.0], 0x66FF_88, true);
        } else if vision_mode == 2 {
            let tag = "[K] GECE GORUSU (NVG)  |  [K] Kapat";
            let tw = host.text_width(tag);
            host.fill(batch, [cx - tw * 0.5 - 4.0, 32.0, tw + 8.0, 12.0], 0x8800_0000);
            host.text(batch, tag, [cx - tw * 0.5, 34.0], 0x88FF_99, true);
        }

        // Radar: aviyonikli araçlar ve dronlar.
        draw_radar(host, batch, feed, radar, jammed);
    }
    draw_heading(host, batch, feed);
    if jammed {
        let tag = "!! KARISTIRMA: KILIT / TERMAL / RADAR DEVRE DISI !!";
        let tw = host.text_width(tag);
        host.fill(batch, [cx - tw * 0.5 - 4.0, 62.0, tw + 8.0, 12.0], 0x9930_0000);
        host.text(batch, tag, [cx - tw * 0.5, 64.0], 0xFF_50_40, true);
    }

    if manual_locked {
        let tag = "[X] MANUEL KILIT: AKTIF  (YESIL KUTU = ONLEME)";
        let tw = host.text_width(tag);
        host.fill(batch, [cx - tw * 0.5 - 4.0, 48.0, tw + 8.0, 12.0], 0x9920_0000);
        host.text(batch, tag, [cx - tw * 0.5, 50.0], 0xFF_55_44, true);
    }

    if feed.is_drone {
        // FPV Dron kamera vizörü (hotbar ve el gizlidir).
        let c = 0xCC_80FF90;
        let m = 28.0f32;
        let len = 22.0f32;
        host.fill(batch, [m, m, len, 1.5], c);
        host.fill(batch, [m, m, 1.5, len], c);
        host.fill(batch, [w - m - len, m, len, 1.5], c);
        host.fill(batch, [w - m - 1.5, m, 1.5, len], c);
        host.fill(batch, [m, h - m - 1.5, len, 1.5], c);
        host.fill(batch, [m, h - m - len, 1.5, len], c);
        host.fill(batch, [w - m - len, h - m - 1.5, len, 1.5], c);
        host.fill(batch, [w - m - 1.5, h - m - len, 1.5, len], c);
        let bomb_txt = if drone_bomb_used { "BOMBA: 0/1 (ATILDI)" } else { "BOMBA: 1/1 [Sol Tik]" };
        let hdr = if feed.camera_drone {
            format!("KAMERA DRON  |  ALT {:.0} m  |  WASD Ucus  |  [Sag Tik] / [Shift] Araca Don", feed.altitude)
        } else {
            format!("FPV DRON CAM  |  ALT {:.0} m  |  {}  |  [Shift] Cikis", feed.altitude, bomb_txt)
        };
        let hw = host.text_width(&hdr);
        host.fill(batch, [cx - hw * 0.5 - 6.0, h - 32.0, hw + 12.0, 14.0], 0x8800_0000);
        host.text(batch, &hdr, [cx - hw * 0.5, h - 30.0], if drone_bomb_used { 0xFF_AA_44 } else { 0x88_FF_99 }, true);
        return;
    }

    // 2. Tank nişangâhı + TV çerçevesi + mesafe ölçer + pusula.
    if is_tank {
        let (sprite_name, accent) = crosshair_sprite(feed.weapon);
        let zoomed = wb::client_input().aim;
        if zoomed {
            let _ = draw_full_sprite(host, batch, "sbw:gui/hud/tv_frame", [1920.0, 1080.0], [0.0, 0.0, w, h]);
        }
        let scale = if zoomed { 0.88 } else { 0.68 };
        let side = h.min(w) * scale;
        let dst = [cx - side * 0.5, cy - side * 0.5, side, side];
        if !draw_full_sprite(host, batch, sprite_name, [1024.0, 1024.0], dst) {
            draw_fallback_reticle(host, batch, cx, cy, side, accent);
        }

        let turret_yaw = view.turrets.get(usize::from(feed.turret_idx)).map_or(0.0, |t| t[0]);
        draw_compass(host, batch, feed.hull_yaw + turret_yaw, accent);

        // Mesafe ölçer (Kayıt 29 §3: 512 blok, >500 "--- m", y = h - 53).
        let range_text = match measure_range(host, feed.muzzle, feed.dir) {
            Some(d) if d <= 500.0 => format!("{d:.0} m"),
            _ => "--- m".to_owned(),
        };
        let rw = host.text_width(&range_text);
        let ry = (h - 53.0).max(40.0);
        host.fill(batch, [cx - rw * 0.5 - 4.0, ry - 2.0, rw + 8.0, 12.0], 0x7800_0000);
        host.text(batch, &range_text, [cx - rw * 0.5, ry], accent & 0x00FF_FFFF, true);

        // Alt sağ-orta bilgi: km/h + duman + görüş + manuel kilit kısayolları.
        let info = format!("{kmh} km/h  |  [V] Duman  [K] FLIR/NVG  [X] Manuel Kilit");
        let iw = host.text_width(&info);
        let ix = (cx + 70.0).min(w - iw - 12.0).max(8.0);
        let iy = (h - 36.0).max(52.0);
        host.fill(batch, [ix - 4.0, iy - 2.0, iw + 8.0, 12.0], 0x7000_0000);
        host.text(batch, &info, [ix, iy], 0xDD_EE_DD, true);
    } else {
        // Diğer araçlar (Sodayo, tekneler, hava araçları): hız (+ hava aracıysa irtifa/eğim/pusula).
        if feed.is_aircraft {
            draw_compass(host, batch, feed.hull_yaw, 0xFF55_FF66);
            let spd_txt = format!("SPD {:>3} km/h", kmh);
            let alt_txt = format!("ALT {:>4.0} m", feed.altitude);
            let att_txt = format!("P {:+02.0}°  R {:+02.0}°  |  [V] Flare  [K] FLIR", view.pitch_deg, view.roll_deg);
            let sw = host.text_width(&spd_txt);
            let aw = host.text_width(&alt_txt);
            let tw = host.text_width(&att_txt);
            host.fill(batch, [cx - 125.0 - 4.0, cy - 8.0, sw + 8.0, 12.0], 0x6000_0000);
            host.text(batch, &spd_txt, [cx - 125.0, cy - 6.0], 0x55_FF_66, true);
            host.fill(batch, [cx + 75.0 - 4.0, cy - 8.0, aw + 8.0, 12.0], 0x6000_0000);
            host.text(batch, &alt_txt, [cx + 75.0, cy - 6.0], 0x55_FF_66, true);
            if feed.hover_locked {
                let t = "[H] ASKI KİLİDİ AÇIK";
                let w = host.text_width(t);
                host.fill(batch, [cx - w * 0.5 - 4.0, cy + 22.0, w + 8.0, 12.0], 0x6000_0000);
                host.text(batch, t, [cx - w * 0.5, cy + 24.0], 0xFF_D0_40, true);
            }
            // Yapay ufuk + pitch merdiveni (roll açısına göre eğilir).
            let rr = view.roll_deg.to_radians();
            let (rc, rs) = (rr.cos(), rr.sin());
            let pitch_y = (cy + view.pitch_deg * 1.4).clamp(cy - 65.0, cy + 65.0);
            for (deg_off, len) in [(0.0f32, 34.0f32), (-15.0, 18.0), (15.0, 18.0)] {
                let oy = (pitch_y + deg_off * 1.4).clamp(cy - 70.0, cy + 70.0);
                let col = if deg_off == 0.0 { 0xCC55_FF66 } else { 0x8855_FF66 };
                for sign in [-1.0f32, 1.0f32] {
                    let x0 = cx + sign * 12.0 * rc;
                    let y0 = oy + sign * 12.0 * rs;
                    let x1 = cx + sign * (12.0 + len) * rc;
                    let y1 = oy + sign * (12.0 + len) * rs;
                    line(host, batch, [x0, y0], [x1, y1], 1.1, col);
                }
            }
            // Düşük hız stall uyarısı (helikopter askı kilidi hariç, yüksek irtifada hız < 18 km/h).
            if !feed.hover_locked && !feed.is_drone && feed.altitude > 72.0 && kmh < 18 && view.pitch_deg > 10.0 {
                let st = "STALL — BURNU İNDİR";
                let sw2 = host.text_width(st);
                host.fill(batch, [cx - sw2 * 0.5 - 4.0, cy - 36.0, sw2 + 8.0, 12.0], 0x9930_0000);
                host.text(batch, st, [cx - sw2 * 0.5, cy - 34.0], 0xFF_44_44, true);
            }
            host.fill(batch, [cx - tw * 0.5 - 4.0, h - 48.0, tw + 8.0, 12.0], 0x6000_0000);
            host.text(batch, &att_txt, [cx - tw * 0.5, h - 46.0], 0x55_FF_66, true);
        } else {
            let info = format!("{kmh} km/h");
            let iw = host.text_width(&info);
            let ix = (cx - iw * 0.5).max(8.0);
            let iy = (h - 46.0).max(40.0);
            host.fill(batch, [ix - 4.0, iy - 2.0, iw + 8.0, 12.0], 0x7000_0000);
            host.text(batch, &info, [ix, iy], 0xEE_EE_EE, true);
        }
    }

    // 3. Araç can barı (alttaki vanilla kalpler yerine ayrı HUD barı; broken state destekli).
    if feed.max_health > 0.0 {
        let denom = if feed.broken { (feed.max_health * 0.10).max(1.0) } else { feed.max_health };
        let ratio = (feed.health / denom).clamp(0.0, 1.0);
        let bar_w = 136.0f32;
        let bar_h = 8.0f32;
        let bx = 12.0f32;
        let by = (h - 26.0).max(48.0);
        let label = if feed.broken {
            format!("HASARLI (ENKAZ)  {:.0}/{:.0}", feed.health.ceil().max(0.0), denom.ceil())
        } else {
            format!("ZIRH / CAN  {:.0}/{:.0}", feed.health.ceil().max(0.0), feed.max_health.ceil())
        };
        let fill_col = if feed.broken {
            0xEE_D83820
        } else if ratio > 0.5 {
            0xEE_38C848
        } else if ratio > 0.25 {
            0xEE_E8B828
        } else {
            0xEE_E03838
        };
        let text_col = if feed.broken { 0xFF_66_44 } else { 0xEE_FF_EE };
        host.fill(batch, [bx - 4.0, by - 13.0, bar_w + 8.0, 25.0], 0x8000_0000);
        host.text(batch, &label, [bx, by - 11.0], text_col, true);
        host.fill(batch, [bx, by, bar_w, bar_h], 0xCC_1E1E1E);
        if ratio > 0.0 {
            host.fill(batch, [bx, by, bar_w * ratio, bar_h], fill_col);
        }
        // Yakıt / enerji çubuğu (can barının hemen üstünde).
        let fr = feed.fuel_ratio.clamp(0.0, 1.0);
        let fy = by - 26.0;
        let fuel_label = format!("YAKIT / FE  {:>3.0}%", fr * 100.0);
        let fuel_col = if fr > 0.25 { 0xEE_38A8E8 } else { 0xEE_E85828 };
        host.fill(batch, [bx - 4.0, fy - 11.0, bar_w + 8.0, 19.0], 0x7000_0000);
        host.text(batch, &fuel_label, [bx, fy - 9.0], 0xCC_EE_FF, true);
        host.fill(batch, [bx, fy, bar_w, 5.0], 0xCC_1E1E1E);
        if fr > 0.0 {
            host.fill(batch, [bx, fy, bar_w * fr, 5.0], fuel_col);
        }
    }
    // Gelişmiş FLIR / NVG görüş köşe vizörü + durum etiketi (tüm araç ve sabit taretlerde [K] ile).
    if vision_mode > 0 {
        let c = if vision_mode == 2 { 0xCC_44FF66 } else { 0xCC_70FF90 };
        let m = 24.0f32;
        let len = 18.0f32;
        host.fill(batch, [m, m, len, 1.5], c);
        host.fill(batch, [m, m, 1.5, len], c);
        host.fill(batch, [w - m - len, m, len, 1.5], c);
        host.fill(batch, [w - m - 1.5, m, 1.5, len], c);
        host.fill(batch, [m, h - m - 1.5, len, 1.5], c);
        host.fill(batch, [m, h - m - len, 1.5, len], c);
        host.fill(batch, [w - m - len, h - m - 1.5, len, 1.5], c);
        host.fill(batch, [w - m - 1.5, h - m - len, 1.5, len], c);
        let lbl = if vision_mode == 2 { "NVG // GECE GORUSU  [K]" } else { "FLIR // WHITE-HOT  [K]" };
        host.text(batch, lbl, [m + 6.0, m + 5.0], 0x80_FF_A0, true);
    }
}

/// Yaya Termal Gözlük HUD'u: FOV konili mini radar (±45°), FLIR/NVG vizörü, X kilit,
/// sol alt hedef tarayıcı (ad/can/zırh), gelen destek geri sayımı ve Ü Gizli Destek paneli.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_goggles(
    host: &dyn Host,
    batch: &mut HudBatch,
    player_yaw: f32,
    vision_mode: u8,
    contacts: &[RadarContact],
    cg: &crate::goggles::ClientGoggles,
    confirm_catastrophic: bool,
) {
    let manual_locked = cg.lock.is_some();
    let (w, h) = (batch.width, batch.height);

    // 1. Sağ üst: FOV sınırlı mini radar (±45° görüş konisi; harici keşfedilenler 360° kırmızı).
    const RANGE: f32 = 300.0;
    let r = 54.0f32;
    let c = [w - r - 10.0, r + 10.0];
    disc(host, batch, c, r + 2.0, 0x8806_1A0E);
    for k in [1.0f32, 2.0, 3.0] {
        ring(host, batch, c, r * k / 3.0, 1.0, if k == 3.0 { 0xCC40_D060 } else { 0x4440_D060 });
    }
    // ±45° FOV tarama konisi sınır çizgileri (yukarı = bakış yönü).
    line(host, batch, c, polar(c, -45.0, r), 1.4, 0xAA66_FF88);
    line(host, batch, c, polar(c, 45.0, r), 1.4, 0xAA66_FF88);
    line(host, batch, c, polar(c, 0.0, r), 0.9, 0x4466_FF88);

    let yrad = f64::from(player_yaw).to_radians();
    let (fx, fz) = (-yrad.sin(), yrad.cos());
    let (rx, rz) = (-yrad.cos(), -yrad.sin());
    let s = r / RANGE;
    let mut sorted: Vec<&RadarContact> = contacts.iter().collect();
    sorted.sort_by_key(|k| k.flags & (RADAR_AIR | RADAR_DISCOVERED));
    for k in sorted {
        let (dx, dz) = (f64::from(k.dx), f64::from(k.dz));
        let (fwd, right) = ((dx * fx + dz * fz) as f32, (dx * rx + dz * rz) as f32);
        let p = [c[0] + right * s, c[1] - fwd * s];
        let (size, color) = if k.flags & RADAR_DISCOVERED != 0 {
            (if k.flags & RADAR_AIR != 0 { 4.0 } else { 3.0 }, 0xFFFF_4040)
        } else if k.flags & RADAR_AIR != 0 {
            (3.5, 0xFFFF_DD33)
        } else if k.flags & RADAR_VEHICLE != 0 {
            (2.4, 0xFFE0_9040)
        } else if k.flags & RADAR_PLAYER != 0 {
            (2.0, 0xFF40_C0FF)
        } else {
            (1.3, 0xCCA0_E0A0)
        };
        host.fill(batch, [p[0] - size * 0.5, p[1] - size * 0.5, size, size], color);
    }
    host.quad(batch, [[c[0], c[1] - 4.0], [c[0], c[1] - 4.0], [c[0] + 3.0, c[1] + 3.0], [c[0] - 3.0, c[1] + 3.0]], 0xFFFF_FFFF);
    let rt = "FOV RADAR 300m";
    let rtw = host.text_width(rt);
    host.text(batch, rt, [c[0] - rtw * 0.5, c[1] + r + 4.0], 0xAA_EE_AA, true);

    // 2. FLIR / NVG vizör çerçevesi ve gözlük durumu.
    if vision_mode > 0 {
        let col = if vision_mode == 2 { 0xCC_44FF66 } else { 0xCC_70FF90 };
        let m = 24.0f32;
        let len = 18.0f32;
        host.fill(batch, [m, m, len, 1.5], col);
        host.fill(batch, [m, m, 1.5, len], col);
        host.fill(batch, [w - m - len, m, len, 1.5], col);
        host.fill(batch, [w - m - 1.5, m, 1.5, len], col);
        host.fill(batch, [m, h - m - 1.5, len, 1.5], col);
        host.fill(batch, [m, h - m - len, 1.5, len], col);
        host.fill(batch, [w - m - len, h - m - 1.5, len, 1.5], col);
        host.fill(batch, [w - m - 1.5, h - m - len, 1.5, len], col);
        let lbl = if vision_mode == 2 {
            "NVG // GOZLUK  [K] Mod  [U] Destek  [Shift+K] Cikar"
        } else {
            "FLIR // GOZLUK  [K] Mod  [U] Destek  [Shift+K] Cikar"
        };
        host.text(batch, lbl, [m + 6.0, m + 5.0], 0x80_FF_A0, true);
    } else {
        host.text(batch, "GOZLUK TAKILI  [K] Termal  [Shift+K] Cikar", [14.0, 12.0], 0xAA_EE_AA, true);
    }

    if manual_locked {
        let lt = "[X] HEDEF KILITLI";
        let ltw = host.text_width(lt);
        host.text(batch, lt, [w * 0.5 - ltw * 0.5, 28.0], 0xFF_55_55, true);
    }

    // 2b. Gelen destek silahı geri sayımı (üst-orta, kask takılıyken her zaman görünür).
    if cg.incoming_wid != 0 {
        let wname = crate::engine::vehicle_weapon::weapon(cg.incoming_wid).map_or("Destek", |wd| wd.name);
        let secs = f32::from(cg.incoming_tenths) * 0.1;
        let extra = if cg.incoming_count > 1 {
            format!(" (+{})", cg.incoming_count - 1)
        } else {
            String::new()
        };
        let msg = format!("GELIYOR: {wname} - {secs:.1} sn{extra}");
        let tw = host.text_width(&msg);
        let bx = w * 0.5 - tw * 0.5 - 8.0;
        let by = if manual_locked { 42.0 } else { 28.0 };
        host.fill(batch, [bx, by, tw + 16.0, 16.0], 0xCC18_1006);
        host.fill(batch, [bx, by, tw + 16.0, 1.5], 0xFFFF_AA33);
        host.text(batch, &msg, [bx + 8.0, by + 4.0], 0xFF_CC_44, true);
    }

    // 2c. Sol alt: bakılan canlının adı, canı ve varsa zırh seviyesi.
    if let Some(t) = &cg.looked {
        let hp_cur = t.health.max(0.0);
        let hp_max = t.max_health.max(hp_cur).max(1.0);
        let hp_ratio = (hp_cur / hp_max).clamp(0.0, 1.0);
        let l1 = t.name.clone();
        let l2 = format!("CAN: {:.0} / {:.0}", hp_cur, hp_max);
        let l3 = if t.armor_tier > 0 {
            let tier = match t.armor_tier {
                3 => "YUKSEK",
                2 => "ORTA",
                _ => "DUSUK",
            };
            Some(format!("ZIRH SEVIYESI: {tier}"))
        } else if t.armor > 0.0 {
            Some(format!("ZIRH: {:.0}", t.armor))
        } else {
            None
        };
        let mut bw = host.text_width(&l1).max(host.text_width(&l2)).max(130.0);
        if let Some(ref s3) = l3 {
            bw = bw.max(host.text_width(s3));
        }
        bw += 16.0;
        let bh = if l3.is_some() { 52.0 } else { 40.0 };
        let bx = 12.0;
        let by = h - bh - 16.0;
        host.fill(batch, [bx, by, bw, bh], 0xB808_1610);
        host.fill(batch, [bx, by, bw, 1.5], 0xEE50_FF80);
        host.text(batch, &l1, [bx + 8.0, by + 5.0], 0xEE_FF_EE, true);
        host.text(batch, &l2, [bx + 8.0, by + 17.0], 0x80_FF_90, true);
        let bar_w = bw - 16.0;
        host.fill(batch, [bx + 8.0, by + 29.0, bar_w, 4.0], 0xAA20_2820);
        let hp_col = if hp_ratio > 0.5 {
            0xFF44_EE66
        } else if hp_ratio > 0.25 {
            0xFFFF_BB33
        } else {
            0xFFFF_4444
        };
        host.fill(batch, [bx + 8.0, by + 29.0, bar_w * hp_ratio, 4.0], hp_col);
        if let Some(ref s3) = l3 {
            host.text(batch, s3, [bx + 8.0, by + 37.0], 0x70_CC_FF, true);
        }
    }

    // 3. Gizli Destek Bölümü paneli (sağ alt).
    if cg.secret_open && vision_mode > 0 {
        let weapons = crate::goggles::SUPPORT_WEAPONS;
        let idx = usize::from(cg.weapon_idx) % weapons.len();
        let wid = weapons[idx];
        let (wname, sub) = if let Some(wd) = crate::engine::vehicle_weapon::weapon(wid) {
            let sub = wd
                .ammo
                .get(usize::from(cg.ammo_idx).min(wd.ammo.len().saturating_sub(1)))
                .map_or("", |a| a.name);
            (wd.name, sub)
        } else {
            ("Destek", "")
        };
        let credit_str = if cg.credits_left == crate::goggles::CREDITS_UNLIMITED {
            "KREDI: SINIRSIZ".to_owned()
        } else if cg.credits_left < crate::goggles::CREDIT_MAX && cg.next_credit_secs > 0 {
            format!(
                "KREDI: {}/{} (+1: {}d {:02}s)",
                cg.credits_left,
                crate::goggles::CREDIT_MAX,
                cg.next_credit_secs / 60,
                cg.next_credit_secs % 60
            )
        } else {
            format!("KREDI: {}/{}", cg.credits_left, crate::goggles::CREDIT_MAX)
        };
        let l1 = format!("GIZLI DESTEK ({}/{})  |  {credit_str}", idx + 1, weapons.len());
        let l2 = if sub.is_empty() { wname.to_owned() } else { format!("{wname}  [{sub}]") };
        let l3 = if cg.credits_left == 0 {
            "KREDI TUKENDI (10 dk'da 3 kredi)".to_owned()
        } else if cg.cooldown_pct > 0 {
            format!("HAZIRLANIYOR %{}", cg.cooldown_pct)
        } else {
            "Tekerlek: Silah | N: Tur | Bos El Sag Tik: Cagir (15-20s)".to_owned()
        };
        let bw = host.text_width(&l1).max(host.text_width(&l2)).max(host.text_width(&l3)).max(210.0) + 16.0;
        let bx = w - bw - 12.0;
        let by = h - 58.0;
        host.fill(batch, [bx, by, bw, 46.0], 0xB80A_1810);
        host.fill(batch, [bx, by, bw, 1.5], 0xEE50_FF80);
        host.text(batch, &l1, [bx + 8.0, by + 5.0], 0x70_FF_90, true);
        host.text(batch, &l2, [bx + 8.0, by + 18.0], 0xFF_EE_70, true);
        let l3_col = if cg.credits_left == 0 {
            0xFF_55_55
        } else if cg.cooldown_pct > 0 {
            0xFF_88_55
        } else {
            0xBB_DD_BB
        };
        host.text(batch, &l3, [bx + 8.0, by + 31.0], l3_col, true);
    }

    // 4. Katastrofik Bomba onay popup'ı (ekran ortası).
    if confirm_catastrophic {
        let p1 = "!! KATASTROFIK BOMBA ONAYI !!";
        let p2 = "EMIN MISINIZ? (Agir bombanin 20x gucu - Varis: 30 sn)";
        let p3 = "[ENTER] Atesle   |   [ESC / Sag Tik] Iptal";
        let pw = host.text_width(p1).max(host.text_width(p2)).max(host.text_width(p3)).max(240.0) + 28.0;
        let ph = 56.0;
        let px = (w - pw) * 0.5;
        let py = (h - ph) * 0.5;
        host.fill(batch, [px - 2.0, py - 2.0, pw + 4.0, ph + 4.0], 0xEEFF_3322);
        host.fill(batch, [px, py, pw, ph], 0xEE18_0606);
        let w1 = host.text_width(p1);
        let w2 = host.text_width(p2);
        let w3 = host.text_width(p3);
        host.text(batch, p1, [px + (pw - w1) * 0.5, py + 8.0], 0xFF_44_33, true);
        host.text(batch, p2, [px + (pw - w2) * 0.5, py + 23.0], 0xFF_EE_66, true);
        host.text(batch, p3, [px + (pw - w3) * 0.5, py + 38.0], 0xEE_EE_EE, true);
    }
}
