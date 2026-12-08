//! Kara araçları ve tank topu mermileri için eşya açıklamaları (tooltip).
//! Değerler: `kayitlar/27-arac-envanteri.md` ve `engine/src/vehicle_weapon.rs`.

use horizon_client::mod_api::Text;

use crate::engine::vehicle_weapon::W_SWARM_DRONE;

const COL_HEADER: u32 = 0xFF_FF_AA_00;
const COL_SEAT: u32 = 0xFF_88_CC_FF;
const COL_DAMAGE: u32 = 0xFF_FF_AA_55;
const COL_PASSENGER: u32 = 0xFF_AA_AA_AA;
const COL_HINT: u32 = 0xFF_55_FF_55;

fn push(lines: &mut Vec<(Text, u32)>, text: &str, color: u32) {
    lines.push((Text::literal(text), color));
}

pub(crate) fn append(item: &str, lines: &mut Vec<(Text, u32)>) {
    describe(item, lines);
    // Sürü dron koltukları araç tablosundan (sonradan eklenen kara araçları dahil).
    if let Some(def) = horizon_client::mobs::sbw_vehicle_defs::vehicle(item) {
        for (i, _) in def.seats.iter().enumerate().filter(|(_, s)| s.weapons.contains(&W_SWARM_DRONE)) {
            let text = format!("Koltuk {}: Suru Dron [N]: Saldiri / Kasif / 360 Radar / Jammer / Isik / Kamera", i + 1);
            push(lines, &text, COL_SEAT);
        }
    }
}

fn describe(item: &str, lines: &mut Vec<(Text, u32)>) {
    match item {
        // --- Ana Muharebe Tankları (Paletli) ---
        "sbw:t_90a" => {
            push(lines, "Paletli Tank | Can: 1500 HP | Mürettebat: 3", COL_HEADER);
            push(lines, "Koltuk 1: 125mm Top + 7.62mm Eş Eksenli MG (Hasar 9.5, 600 RPM)", COL_SEAT);
            push(lines, "  AP 700 (+80/4m) | HE 250 (+120/10m) | APFSDS 1300 (+15/2m) | Şarapnel 18x36", COL_DAMAGE);
            push(lines, "Koltuk 2: 12.7mm Komutan MG (Hasar 40, 450 RPM)", COL_SEAT);
            push(lines, "Koltuk 3: Dron Sistemleri (Sürü/Kaşif/Radar/Jammer/Kamera)", COL_SEAT);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:m_1a_2" => {
            push(lines, "Paletli Tank | Can: 1500 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: Ana Top + 7.62mm Eş Eksenli MG (Hasar 9.5, 600 RPM)", COL_SEAT);
            push(lines, "  AP 700 (+80/4m) | HE 250 (+120/10m) | APFSDS 1300 (+15/2m) | Şarapnel 18x36", COL_DAMAGE);
            push(lines, "Koltuk 2: 12.7mm Komutan MG (Hasar 40, 450 RPM)", COL_SEAT);
            push(lines, "Koltuk 3: Dron Sistemleri | Koltuk 4-5: Yolcu", COL_SEAT);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:ztz_99a" => {
            push(lines, "Paletli Tank | Can: 1500 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: Ana Top + 7.62mm Eş Eksenli MG (Hasar 9.5, 600 RPM)", COL_SEAT);
            push(lines, "  AP 700 (+80/4m) | HE 250 (+120/10m) | APFSDS 1300 (+15/2m) | Şarapnel 18x36", COL_DAMAGE);
            push(lines, "Koltuk 2: 12.7mm Komutan MG (Hasar 40, 450 RPM)", COL_SEAT);
            push(lines, "Koltuk 3: Dron Sistemleri | Koltuk 4-5: Yolcu", COL_SEAT);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:yx_100" => {
            push(lines, "Ağır Paletli Tank | Can: 2000 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: Ana Top + 12.7mm Eş Eksenli MG (Hasar 40, 450 RPM)", COL_SEAT);
            push(lines, "  Top: AP 1500 (+120/5m) | HE 750 (+200/11m) | Şarapnel 30x48", COL_DAMAGE);
            push(lines, "Koltuk 2: 30mm Komutan Topu (300 RPM)", COL_SEAT);
            push(lines, "  30mm: AP 60 (+6/2m) | HE 25 (+18/4.5m) | Şarapnel 10x16", COL_DAMAGE);
            push(lines, "Koltuk 3: Sürü Dron (Patlama 150/5m, 14 dron)", COL_SEAT);
            push(lines, "Koltuk 4-5: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:plz_05" => {
            push(lines, "Paletli Obüs | Can: 900 HP | Mürettebat: 4", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü (silahsız)", COL_PASSENGER);
            push(lines, "Koltuk 2: Ana Obüs (Doldurma: 120 tick)", COL_SEAT);
            push(lines, "  AP 1050 (+140/5m) | HE 450 (+260/14m) | Küme 600 (+240/7m) | WP 300 (+40/11m)", COL_DAMAGE);
            push(lines, "Koltuk 3-4: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[N] Mermi | [V] Duman", COL_HINT);
        }
        "sbw:prism_tank" => {
            push(lines, "Paletli Lazer Tankı | Can: 1000 HP | Mürettebat: 2", COL_HEADER);
            push(lines, "Koltuk 1: Prizma Lazeri (Enerji: FE)", COL_SEAT);
            push(lines, "  Ana Atış: 350 (+72/12m, 30 RPM) | Seri Atış: 15 (1200 RPM)", COL_DAMAGE);
            push(lines, "Koltuk 2: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[N] Mod | [V] Duman", COL_HINT);
        }

        // --- ZMA / ZPT / Hava Savunma ---
        "sbw:bmp_2" => {
            push(lines, "Paletli ZMA | Can: 600 HP | Mürettebat: 7", COL_HEADER);
            push(lines, "Koltuk 1: 30mm 2A42 + 7.62mm MG (9.5, 600 RPM) + Tel Güdümlü ATGM", COL_SEAT);
            push(lines, "  30mm (600 RPM): AP 45 (+8/2m) | HE 12 (+14/5m) | Şarapnel 7x12", COL_DAMAGE);
            push(lines, "  ATGM: Hasar 600 (+60/8m)", COL_DAMAGE);
            push(lines, "Koltuk 2-7: Ateş Deliği 7.62mm MG (Hasar 9.5, 600 RPM)", COL_SEAT);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:bradley" => {
            push(lines, "Paletli ZMA | Can: 600 HP | Mürettebat: 7", COL_HEADER);
            push(lines, "Koltuk 1: 25mm Top + 7.62mm MG (9.5, 600 RPM) + Tel Güdümlü ATGM", COL_SEAT);
            push(lines, "  25mm (250 RPM): AP 65 (+8/2m) | HE 15 (+18/5m) | Şarapnel 8x16", COL_DAMAGE);
            push(lines, "  ATGM: Hasar 600 (+60/8m, 2 füze)", COL_DAMAGE);
            push(lines, "Koltuk 2-3: Ateş Deliği 7.62mm MG (Hasar 9.5, 600 RPM)", COL_SEAT);
            push(lines, "Koltuk 4-7: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:lav_25" => {
            push(lines, "Tekerlekli ZMA | Can: 600 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: 25mm Top + 7.62mm MG (9.5, 600 RPM) + Tel Güdümlü ATGM", COL_SEAT);
            push(lines, "  25mm (250 RPM): AP 65 (+8/2m) | HE 15 (+18/5m) | Şarapnel 8x16", COL_DAMAGE);
            push(lines, "  ATGM: Hasar 600 (+60/8m)", COL_DAMAGE);
            push(lines, "Koltuk 2-5: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:lav_150" => {
            push(lines, "Tekerlekli ZPT | Can: 500 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: 20mm Top + 7.62mm Eş Eksenli MG (Hasar 9.5, 600 RPM)", COL_SEAT);
            push(lines, "  20mm (300 RPM): AP 45 (+6/2m) | HE 13 (+14/4m) | Şarapnel 8x12", COL_DAMAGE);
            push(lines, "Koltuk 2-5: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[N] Mermi | [Tekerlek] Silah | [V] Duman", COL_HINT);
        }
        "sbw:lav_ad" => {
            push(lines, "Tekerlekli Hava Savunma | Can: 600 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: 25mm AA Top + FIM-92 Hava Savunma Füzesi", COL_SEAT);
            push(lines, "  25mm AA: Hasar 20 (+2/1m, 1200 RPM) | FIM-92: 260 (+90/6m, 8 füze)", COL_DAMAGE);
            push(lines, "Koltuk 2-5: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[Tekerlek] Silah | [X] Hedef Kilidi | [V] Duman", COL_HINT);
        }
        "sbw:fh_77bw" => {
            push(lines, "Tekerlekli Obüs | Can: 800 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü (silahsız)", COL_PASSENGER);
            push(lines, "Koltuk 2: Ana Obüs (Doldurma: 80 tick)", COL_SEAT);
            push(lines, "  AP 1050 (+140/5m) | HE 450 (+260/14m) | Küme 600 (+240/7m) | WP 300 (+40/11m)", COL_DAMAGE);
            push(lines, "Koltuk 3: 12.7mm Makineli (Hasar 40, 450 RPM)", COL_SEAT);
            push(lines, "Koltuk 4-5: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[N] Mermi | [V] Duman", COL_HINT);
        }

        // --- Hava Araçları ---
        "sbw:ah_6" => {
            push(lines, "Saldırı Helikopteri | Can: 450 HP | Mürettebat: 4", COL_HEADER);
            push(lines, "Koltuk 1: 7.62mm Minigun (1200 RPM) + Roketatar", COL_SEAT);
            push(lines, "Koltuk 2-4: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "[Space] Yüksel | [Ctrl] Alçal | [W/S/A/D] Yatış | [Tekerlek] Silah", COL_HINT);
        }
        "sbw:mi_28" => {
            push(lines, "Saldırı Helikopteri | Can: 650 HP | Mürettebat: 2", COL_HEADER);
            push(lines, "Koltuk 1: Roketatar + TOW Güdümlü Füze", COL_SEAT);
            push(lines, "Koltuk 2: 30mm Taret Topu + TOW Füze", COL_SEAT);
            push(lines, "[Space] Yüksel | [Ctrl] Alçal | [Alt+2] Nişancı | [Tekerlek] Silah", COL_HINT);
        }
        "sbw:a_10a" => {
            push(lines, "Saldırı Uçağı | Can: 700 HP | Mürettebat: 1", COL_HEADER);
            push(lines, "Koltuk 1: 30mm GAU-8 Avenger (1800 RPM) + Roketatar", COL_SEAT);
            push(lines, "[W/S] Gaz | [Space/Ctrl] Burun | [A/D] Yatış | [Tekerlek] Silah", COL_HINT);
        }
        "sbw:j_16" => {
            push(lines, "Savaş Uçağı | Can: 650 HP | Mürettebat: 2", COL_HEADER);
            push(lines, "Koltuk 1: 30mm GAU-8 Top + Güdümlü Füze", COL_SEAT);
            push(lines, "Koltuk 2: Silah Sistem Subayı", COL_PASSENGER);
            push(lines, "[W/S] Gaz | [Space/Ctrl] Burun | [A/D] Yatış | [Tekerlek] Silah", COL_HINT);
        }

        // --- Su Araçları ---
        "sbw:speedboat" => {
            push(lines, "Sürat Teknesi | Can: 200 HP | Mürettebat: 5", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü (silahsız)", COL_PASSENGER);
            push(lines, "Koltuk 2: 12.7mm M2HB Makineli (Hasar 40, 450 RPM)", COL_SEAT);
            push(lines, "Koltuk 3: Dron Sistemleri | Koltuk 4-5: Yolcu", COL_SEAT);
            push(lines, "Suda yüzer | [V] Duman", COL_HINT);
        }
        "sbw:tiny_speedboat" => {
            push(lines, "Küçük Sürat Teknesi | Can: 80 HP | Mürettebat: 1", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü (silahsız)", COL_PASSENGER);
            push(lines, "Hafif ve çevik su aracı", COL_HINT);
        }

        // --- Sabit Silahlar ve Savunma Kuleleri ---
        "sbw:tow" => {
            push(lines, "Sabit Tanksavar Rampası | Can: 120 HP", COL_HEADER);
            push(lines, "Silah: Tel Güdümlü TOW Füze (Hasar 600 + 60/8m)", COL_SEAT);
        }
        "sbw:mk_42" => {
            push(lines, "Sabit Kıyı Topu | Can: 500 HP", COL_HEADER);
            push(lines, "Silah: 127mm/155mm Ağır Top (AP/HE/Küme)", COL_SEAT);
        }
        "sbw:mle_1934" => {
            push(lines, "Sabit Çift Namlu Top | Can: 550 HP", COL_HEADER);
            push(lines, "Silah: Ağır Kıyı Topu (AP/HE/APFSDS)", COL_SEAT);
        }
        "sbw:bl_132" => {
            push(lines, "Sabit Ağır Kıyı Topu | Can: 600 HP", COL_HEADER);
            push(lines, "Silah: 130mm/155mm Obüs Topu (AP/HE/Küme)", COL_SEAT);
        }
        "sbw:hpj_11" => {
            push(lines, "CIWS Hava Savunma Kulesi | Can: 450 HP", COL_HEADER);
            push(lines, "Silah: 30mm Döner Namlu (1800 RPM)", COL_SEAT);
        }
        "sbw:type_63" => {
            push(lines, "Çok Namlulu Roketatar | Can: 200 HP", COL_HEADER);
            push(lines, "Silah: 12 Tüplü Roket Salvosu", COL_SEAT);
        }
        "sbw:laser_tower" => {
            push(lines, "Lazer Savunma Kulesi | Can: 250 HP", COL_HEADER);
            push(lines, "Silah: Yüksek Güçlü Prizma Lazeri", COL_SEAT);
        }

        // --- Tekerlekli Hafif Araçlar ve Pikaplar ---
        "sbw:sodayo_pick_up" => {
            push(lines, "Tekerlekli Pikap | Can: 175 HP | Mürettebat: 8", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü | Koltuk 2-8: Yolcu (silahsız)", COL_PASSENGER);
        }
        "sbw:sodayo_pick_up_hmg" => {
            push(lines, "Silahlı Pikap (HMG) | Can: 175 HP | Mürettebat: 3", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü | Koltuk 2: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "Koltuk 3: 12.7mm Ağır Makineli (Hasar 40, 450 RPM)", COL_SEAT);
        }
        "sbw:sodayo_pick_up_rocket" => {
            push(lines, "Roketatarlı Pikap | Can: 175 HP | Mürettebat: 2", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü + Roketatar (12 tüp, AP/HE/Küme)", COL_SEAT);
            push(lines, "Koltuk 2: Yolcu (silahsız)", COL_PASSENGER);
        }
        "sbw:sodayo_pick_up_tow" => {
            push(lines, "TOW Füzeli Pikap | Can: 175 HP | Mürettebat: 3", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü | Koltuk 2: Yolcu (silahsız)", COL_PASSENGER);
            push(lines, "Koltuk 3: TOW Tel Güdümlü Füze (Doldurma: 150 tick)", COL_SEAT);
        }
        "sbw:truck" => {
            push(lines, "Tekerlekli Kamyon | Can: 300 HP | Mürettebat: 2", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü | Koltuk 2: Yolcu (silahsız)", COL_PASSENGER);
        }
        "sbw:wheel_chair" => {
            push(lines, "Tekerlekli Sandalye | Can: 30 HP | Mürettebat: 1", COL_HEADER);
            push(lines, "Koltuk 1: Sürücü (silahsız)", COL_PASSENGER);
        }

        // --- Tank Topu Mermileri (T-90A / M1A2 / ZTZ-99A temel değerleri) ---
        "sbw:large_shell_ap" => {
            push(lines, "Tank Topu Mermisi — Zırh Delici (AP)", COL_HEADER);
            push(lines, "Hasar: 700 | Patlama: 80 (4m)", COL_DAMAGE);
            push(lines, "Hız: 20 | Zırh Delme: 100 | Yerçekimi: 0.03", COL_SEAT);
            push(lines, "Blokları delip geçer | Tankta [N] ile seçilir", COL_HINT);
        }
        "sbw:large_shell_he" => {
            push(lines, "Tank Topu Mermisi — Yüksek Patlayıcı (HE)", COL_HEADER);
            push(lines, "Hasar: 250 | Patlama: 120 (10m)", COL_DAMAGE);
            push(lines, "Hız: 17 | Yerçekimi: 0.03", COL_SEAT);
            push(lines, "Geniş alan patlaması | Tankta [N] ile seçilir", COL_HINT);
        }
        "sbw:large_shell_apfsds" => {
            push(lines, "Tank Topu Mermisi — Kinetik Delici (APFSDS)", COL_HEADER);
            push(lines, "Hasar: 1300 | Patlama: 15 (2m)", COL_DAMAGE);
            push(lines, "Hız: 40 | Zırh Delme: 220 | Yerçekimi: 0.01", COL_SEAT);
            push(lines, "Yüksek hız ve blok delme | Tankta [N] ile seçilir", COL_HINT);
        }
        "sbw:ac_130h" => {
            push(lines, "AC-130H Spectre | Can: 1000 | Mürettebat: 7", COL_HEADER);
            push(lines, "2: 30mm GAU-8 | 3: 40mm Bofors | 4: 105mm Obüs", COL_SEAT);
            push(lines, "5: Roket/MLRS | 6: Güdümlü Füze | 7: Dron | [V] Flare", COL_DAMAGE);
        }
        "sbw:ju_87" => {
            push(lines, "Ju-87 Stuka | Can: 250 | Mürettebat: 2", COL_HEADER);
            push(lines, "Pilot: 12.7mm MG + MK-84 / MK-82 Bomba", COL_SEAT);
            push(lines, "Arka Nişancı: 7.62mm Taret | [V] Flare/Chaff", COL_DAMAGE);
        }
        "sbw:kirov" => {
            push(lines, "Kirov Zeplini | Can: 4000 | Mürettebat: 4", COL_HEADER);
            push(lines, "Kaptan: MK-84 Ağır Bomba (Hasar: 9600 + 6000)", COL_DAMAGE);
            push(lines, "Hava gemisi: Space yüksel, Shift alçal", COL_HINT);
        }
        "sbw:drone" => {
            push(lines, "FPV Dron | Can: 5 | Uzaktan / FPV Kontrol", COL_HEADER);
            push(lines, "Silah: MK-82 Patlayıcı Yük | Dron Kumandası ile bağlanır", COL_SEAT);
        }
        "sbw:air_sheep" => {
            push(lines, "Uçan Koyun Zeplini | Can: 50 | Mürettebat: 2", COL_HEADER);
            push(lines, "Hafif hava gemisi | Space yüksel, Shift alçal", COL_HINT);
        }
        "sbw:happiest_ghast" => {
            push(lines, "Happiest Ghast | Can: 350 | Mürettebat: 5", COL_HEADER);
            push(lines, "Taret: 30mm Otomatik Top + Roket + FIM-92 Hava Füzesi", COL_DAMAGE);
        }
        "sbw:kv_16" => {
            push(lines, "KV-16 Deneysel Uçak | Can: 100 | Mürettebat: 1", COL_HEADER);
            push(lines, "Pilot: 12.7mm MG + MK-82 Bomba | [V] Flare/Chaff", COL_DAMAGE);
        }
        "sbw:mortar" => {
            push(lines, "Havan Topu | Can: 40 | Dolaylı Atış", COL_HEADER);
            push(lines, "Mermi: Havan HE (180+140) / Havan Duman ([N])", COL_DAMAGE);
            push(lines, "Topçu İşaretleyici ile hedefe kilitlenebilir", COL_HINT);
        }
        "sbw:annihilator" => {
            push(lines, "Annihilator Süper Top | Can: 1200 | Mürettebat: 1", COL_HEADER);
            push(lines, "420mm Süper Top: Hasar 2400 | Patlama 900 (r=26)", COL_DAMAGE);
        }
        "sbw:waveforce_tower" => {
            push(lines, "Dalga Kuvveti Kulesi | Can: 400 | Sabit Kule", COL_HEADER);
            push(lines, "Dalga Kuvveti Işını: Hasar 480 | Patlama 110", COL_DAMAGE);
        }
        "sbw:tom_6" => {
            push(lines, "Tom-6 Planör | Can: 40 | Mürettebat: 1", COL_HEADER);
            push(lines, "Hafif planör + MK-82 bomba bırakma", COL_SEAT);
        }
        "sbw:vehicle_assembling_table" => {
            push(lines, "Araç Montaj Masası | Can: 100", COL_HEADER);
            push(lines, "Araç bakım ve montaj istasyonu", COL_HINT);
        }
        "sbw:repair_tool" => {
            push(lines, "Araç Tamir Aleti", COL_HEADER);
            push(lines, "Sağ tık: yakındaki araca +30 HP tamir", COL_SEAT);
            push(lines, "Enkaz (broken) araçları %25 cana çıkarıp kurtarır", COL_HINT);
        }
        "sbw:c4_bomb" => {
            push(lines, "C4 Patlayıcı | Hasar: 220 | Yarıçap: 7.5", COL_DAMAGE);
            push(lines, "Sağ tık: yerleştir | C4 Kumandası ile patlat", COL_HINT);
        }
        "sbw:c4_detonator" => {
            push(lines, "C4 Kumandası", COL_HEADER);
            push(lines, "Sağ tık: yerleştirdiğin tüm C4'leri patlatır", COL_HINT);
        }
        "sbw:claymore_mine" => {
            push(lines, "Claymore Yönlü Mayın | Hasar: 95 | Menzil: 4.5", COL_DAMAGE);
            push(lines, "Önüne yaklaşan düşmanlara patlar", COL_HINT);
        }
        "sbw:blu_43_mine" => {
            push(lines, "BLU-43 Anti-Personel Mayını | Hasar: 45", COL_DAMAGE);
            push(lines, "Üzerine basan düşmanlara patlar", COL_HINT);
        }
        "sbw:tm_62" => {
            push(lines, "TM-62 Anti-Tank Mayını | Hasar: 520 | r=7.0", COL_DAMAGE);
            push(lines, "Zırhlı araçların altında patlar", COL_HINT);
        }
        "sbw:ptkm_1r" => {
            push(lines, "PTKM-1R Üstten Vuran Mayın | Hasar: 480", COL_DAMAGE);
            push(lines, "11 blok menzildeki aracı üstten vurur", COL_HINT);
        }
        "sbw:drone_controller" => {
            push(lines, "Dron Kumandası", COL_HEADER);
            push(lines, "Sağ tık: FPV / termal tarama modunu aç/kapat", COL_HINT);
        }
        "sbw:monitor" => {
            push(lines, "Taktik Monitör", COL_HEADER);
            push(lines, "Sağ tık: termal görüşü aç/kapat", COL_HINT);
        }
        "sbw:artillery_indicator" => {
            push(lines, "Topçu Hedef İşaretleyici", COL_HEADER);
            push(lines, "Sağ tık: Havan / topçu hedef koordinatı işaretler", COL_HINT);
        }
        "sbw:crowbar" => {
            push(lines, "Levye", COL_HEADER);
            push(lines, "Sağ tık: enkazı hızlı söker veya aracı durdurur", COL_HINT);
        }
        "sbw:medical_kit" => {
            push(lines, "İlk Yardım Çantası | +10 HP", COL_HEADER);
            push(lines, "Sağ tık: can yeniler", COL_HINT);
        }
        "sbw:large_shell_gs" => {
            push(lines, "Tank Topu Mermisi — Şarapnel (Saçma)", COL_HEADER);
            push(lines, "Hasar: 18x36 (648) | Patlama: Yok", COL_DAMAGE);
            push(lines, "Hız: 15 | Saçılma: 5° | Yerçekimi: 0.03", COL_SEAT);
            push(lines, "Yakın mesafe saçma | Tankta [N] ile seçilir", COL_HINT);
        }
        _ => {}
    }
}
