#!/usr/bin/env python3
"""Yerel SBW arşivinden Horizon için kara araçları ve top mermisi içeriğini üretir."""

import copy
import json
from pathlib import Path
import shutil

from geo_to_item_model import convert_parts

ROOT = Path(__file__).resolve().parents[1]
EXTRACTED = ROOT / "extracted/assets/superbwarfare"
CONTENT = ROOT / "mod/content"
ASSETS = CONTENT / "assets/sbw"
DATA = CONTENT / "data/sbw/horizon"

# Hareketli parçalar: kemik -> parça. Pikapların hepsinde aynı kemikler var.
SODAYO_PARTS = {
    "wheelL0Turn": "wheel_fl", "wheelR0Turn": "wheel_fr",
    "wheelL1": "wheel_rl", "wheelR1": "wheel_rr",
    "move_control": "steer",
    # Taret ve namlu (yalnız silahlı pikaplarda var; yoksa pivot basılmaz). Namlu taretin çocuğu.
    "turret": "turret", "barrel": "barrel",
}
DEFAULT_HIDE = ("senpai",)

def tank_parts(wheel_count):
    parts = {
        "turret": "turret",
        "barrel": "barrel",
        "passengerWeaponStationYaw": "cmd_yaw",
        "passengerWeaponStationPitch": "cmd_pitch",
    }
    for i in range(wheel_count):
        parts[f"wheelL{i}"] = f"wheel_l{i}"
        parts[f"wheelR{i}"] = f"wheel_r{i}"
    return parts

SPEEDBOAT_PARTS = {
    "move_control": "steer",
    "move_rudder": "rudder",
    "move_propeller": "prop_l",
    "move_propeller2": "prop_r",
    "turret": "turret",
    "barrel": "barrel",
}
TINY_SPEEDBOAT_PARTS = {
    "move_control": "steer",
    "move_rudder": "rudder",
}
LAV25_PARTS = {
    "wheelL0Turn": "wheel_l0", "wheelR0Turn": "wheel_r0",
    "wheelL1Turn": "wheel_l1", "wheelR1Turn": "wheel_r1",
    "wheelL2": "wheel_l2", "wheelR2": "wheel_r2",
    "wheelL3": "wheel_l3", "wheelR3": "wheel_r3",
    "turret": "turret", "barrel": "barrel",
}
LAV150_PARTS = {
    "wheelL0Turn": "wheel_l0", "wheelR0Turn": "wheel_r0",
    "wheelL1": "wheel_l1", "wheelR1": "wheel_r1",
    "turret": "turret", "barrel": "barrel",
}
TRUCK_PARTS = {
    "wheelL0Turn": "wheel_l0", "wheelR0Turn": "wheel_r0",
    "wheelL1": "wheel_l1", "wheelR1": "wheel_r1",
    "wheelL2": "wheel_l2", "wheelR2": "wheel_r2",
    "move_control": "steer",
}
AH6_PARTS = {
    "move_propeller": "main_rotor",
    "move_tailPropeller": "tail_rotor",
}
MI28_PARTS = {
    "move_propeller": "main_rotor",
    "move_tailPropeller": "tail_rotor",
    "turret": "turret",
    "barrel": "barrel",
}
FH77_PARTS = {
    **TRUCK_PARTS,
    "turret": "turret",
    "barrel": "barrel",
}
TURRET_ONLY_PARTS = {
    "turret": "turret",
    "barrel": "barrel",
}

TANK_HUD_SPRITES = {
    "ru_apc": "textures/overlay/vehicle/crosshair/ru_apc.png",
    "us_tank": "textures/overlay/vehicle/crosshair/us_tank.png",
    "cn_tank": "textures/overlay/vehicle/crosshair/cn_tank.png",
    "compass": "textures/overlay/vehicle/base/compass.png",
    "tv_frame": "textures/overlay/vehicle/land/tv_frame.png",
    "line": "textures/overlay/vehicle/land/line.png",
    "weapon_frame": "textures/overlay/vehicle/weapon/frame/frame_1.png",
    "weapon_selected": "textures/overlay/vehicle/weapon/frame/selected.png",
}

# Parametreli araç tablosu: yeni araç (ör. t_90a, m_1a2, ztz_99a) sadece tablo satırı eklenerek üretilir.
# Opsiyonel alanlar: hide, geo, texture, icon (yoksa varsayılan araç kimliğinden türetilir).
VEHICLES = {
    "sodayo_pick_up": {
        "en": "Sodayo TenEven9 Pickup",
        "tr": "Sodayo TenEven9 Pikap",
        "health": 175.0,
        "parts": SODAYO_PARTS,
        "hide": DEFAULT_HIDE,
        "sounds": ("sodayo_pick_up_engine",),
    },
    "sodayo_pick_up_hmg": {
        "en": "Sodayo Pickup (Heavy MG)",
        "tr": "Sodayo Pikap (Ağır Makineli)",
        "health": 175.0,
        "parts": SODAYO_PARTS,
        "hide": DEFAULT_HIDE,
        "sounds": ("sodayo_pick_up_engine",),
    },
    "sodayo_pick_up_rocket": {
        "en": "Sodayo Pickup (Rocket Launcher)",
        "tr": "Sodayo Pikap (Roketatar)",
        "health": 175.0,
        "parts": SODAYO_PARTS,
        "hide": DEFAULT_HIDE,
        "sounds": ("sodayo_pick_up_engine", "medium_rocket_fire"),
    },
    "sodayo_pick_up_tow": {
        "en": "Sodayo Pickup (TOW)",
        "tr": "Sodayo Pikap (TOW)",
        "health": 175.0,
        "parts": SODAYO_PARTS,
        "hide": DEFAULT_HIDE,
        "sounds": ("sodayo_pick_up_engine", "bmp_2_missile_fire_3p"),
    },
    "t_90a": {
        "en": "T-90A Main Battle Tank",
        "tr": "T-90A Ana Muharebe Tankı",
        "health": 1500.0,
        "parts": tank_parts(8),
        "hide": ("senpai", "flare", "flare2", "body_left_dogTag_8x8", "body_right_dogTag_8x8"),
        "sounds": ("t_90a_engine", "t_90a_fire_3p", "t_90a_reload", "coax_fire_1p", "decoy_release"),
    },
    "m_1a_2": {
        "en": "M1A2 Abrams Main Battle Tank",
        "tr": "M1A2 Abrams Ana Muharebe Tankı",
        "health": 1500.0,
        "parts": tank_parts(9),
        "hide": ("senpai", "flare", "flare2", "turret_left_dogTag_8x8", "turret_right_dogTag_8x8"),
        "sounds": ("yx_100_engine", "m_1a_2_fire_3p", "m_1a_2_reload", "coax_fire_1p", "decoy_release"),
    },
    "ztz_99a": {
        "en": "ZTZ-99A Main Battle Tank",
        "tr": "ZTZ-99A Ana Muharebe Tankı",
        "health": 1500.0,
        "parts": tank_parts(8),
        "hide": ("senpai", "flare", "flare2", "body_left_dogTag_12x12", "body_right_dogTag_12x12"),
        "sounds": ("ztz_99a_engine", "ztz_99a_fire_3p", "ztz_99a_reload", "coax_fire_1p", "decoy_release"),
    },
    "speedboat": {
        "en": "Speedboat",
        "tr": "Sürat Teknesi",
        "health": 200.0,
        "parts": SPEEDBOAT_PARTS,
        "hide": ("waterMask", "flare", "body_left_dogTag_7x7", "body_right_dogTag_7x7"),
        "sounds": ("speedboat_engine",),
    },
    "tiny_speedboat": {
        "en": "Tiny Speedboat",
        "tr": "Küçük Sürat Teknesi",
        "health": 80.0,
        "parts": TINY_SPEEDBOAT_PARTS,
        "hide": ("waterMask",),
        "sounds": ("tiny_speedboat_engine",),
    },
    "bmp_2": {
        "en": "BMP-2 IFV",
        "tr": "BMP-2 Zırhlı Muharebe Aracı",
        "health": 600.0,
        "parts": tank_parts(8),
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("bmp_2_engine", "bmp_2_cannon_fire_3p", "bmp_2_missile_fire_3p", "coax_fire_1p", "decoy_release"),
    },
    "bradley": {
        "en": "M2A2 Bradley IFV",
        "tr": "M2A2 Bradley Zırhlı Muharebe Aracı",
        "health": 600.0,
        "parts": tank_parts(8),
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("bradley_engine", "bradley_cannon_fire_3p", "bmp_2_missile_fire_3p", "coax_fire_1p", "decoy_release"),
    },
    "lav_25": {
        "en": "LAV-25 IFV",
        "tr": "LAV-25 Zırhlı Muharebe Aracı",
        "health": 600.0,
        "parts": LAV25_PARTS,
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("lav_150_engine", "bradley_cannon_fire_3p", "bmp_2_missile_fire_3p", "coax_fire_1p", "decoy_release"),
    },
    "lav_150": {
        "en": "LAV-150 APC",
        "tr": "LAV-150 Zırhlı Personel Taşıyıcı",
        "health": 500.0,
        "parts": LAV150_PARTS,
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("lav_150_engine", "lav_150_cannon_fire_3p", "coax_fire_1p", "decoy_release"),
    },
    "truck": {
        "en": "Military Truck",
        "tr": "Askeri Kamyon",
        "health": 300.0,
        "parts": TRUCK_PARTS,
        "hide": ("senpai",),
        "sounds": ("truck_engine",),
    },
    "lav_ad": {
        "en": "LAV-AD Anti-Air",
        "tr": "LAV-AD Hava Savunma Aracı",
        "health": 600.0,
        "parts": LAV25_PARTS,
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("lav_150_engine", "lav_ad_fire", "decoy_release"),
    },
    "yx_100": {
        "en": "YX-100 Heavy Tank",
        "tr": "YX-100 Ağır Muharebe Tankı",
        "health": 2000.0,
        "parts": tank_parts(9),
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("yx_100_engine", "yx_100_fire_3p", "t_90a_reload", "coax_fire_1p", "decoy_release"),
    },
    "ah_6": {
        "en": "AH-6 Little Bird",
        "tr": "AH-6 Little Bird Helikopter",
        "health": 450.0,
        "parts": AH6_PARTS,
        "hide": ("senpai", "flare", "flare2", "flare3"),
        "sounds": ("ah_6_engine", "ah_6_cannon_fire_3p", "medium_rocket_fire"),
    },
    "mi_28": {
        "en": "Mi-28 Havoc Attack Helicopter",
        "tr": "Mi-28 Havoc Saldırı Helikopteri",
        "health": 650.0,
        "parts": MI28_PARTS,
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("mi_28_engine", "mi_28_cannon_fire_1p", "medium_rocket_fire", "bmp_2_missile_fire_3p"),
    },
    "a_10a": {
        "en": "A-10A Thunderbolt II",
        "tr": "A-10A Thunderbolt II Saldırı Uçağı",
        "health": 700.0,
        # Turbofan ön fan milleri (Z ekseni).
        "parts": {"move_qianzhou": "fan_l", "move_qianzhou2": "fan_r"},
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("a_10a_engine", "a_10a_fire", "medium_rocket_fire"),
    },
    "j_16": {
        "en": "J-16 Fighter Jet",
        "tr": "J-16 Savaş Uçağı",
        "health": 650.0,
        "icon": "textures/vehicle_icon/container/a_10a.png",
        "parts": {},
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("a_10a_engine", "a_10a_fire", "bmp_2_missile_fire_3p"),
    },
    "plz_05": {
        "en": "PLZ-05 Self-Propelled Howitzer",
        "tr": "PLZ-05 Paletli Obüs",
        "health": 900.0,
        "parts": tank_parts(6),
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("plz_05_engine", "plz_05_fire_3p", "plz_05_reload", "decoy_release"),
    },
    "fh_77bw": {
        "en": "FH-77BW Archer Howitzer",
        "tr": "FH-77BW Tekerlekli Obüs",
        "health": 800.0,
        "parts": FH77_PARTS,
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("truck_engine", "plz_05_fire_3p", "plz_05_reload", "decoy_release"),
    },
    "prism_tank": {
        "en": "Prism Laser Tank",
        "tr": "Prizma Lazer Tankı",
        "health": 1000.0,
        "parts": tank_parts(7),
        "hide": ("senpai", "flare", "flare2"),
        "sounds": ("prism_tank_engine", "prism_tank_fire_high_3p", "decoy_release"),
    },
    "tow": {
        "en": "TOW Anti-Tank Launcher",
        "tr": "TOW Tanksavar Rampası",
        "health": 120.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("bmp_2_missile_fire_3p",),
    },
    "mk_42": {
        "en": "Mk-42 Naval Gun",
        "tr": "Mk-42 127mm Kıyı Topu",
        "health": 500.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("plz_05_fire_3p", "plz_05_reload"),
    },
    "mle_1934": {
        "en": "Mle-1934 Naval Cannon",
        "tr": "Mle-1934 Çift Namlu Top",
        "health": 550.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("yx_100_fire_3p", "t_90a_reload"),
    },
    "bl_132": {
        "en": "BL-132 Heavy Artillery",
        "tr": "BL-132 Ağır Kıyı Topu",
        "health": 600.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("plz_05_fire_3p", "plz_05_reload"),
    },
    "hpj_11": {
        "en": "H/PJ-11 CIWS Turret",
        "tr": "H/PJ-11 CIWS Hava Savunma Kulesi",
        "health": 450.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("a_10a_fire",),
    },
    "type_63": {
        "en": "Type-63 Rocket Launcher",
        "tr": "Type-63 Çok Namlulu Roketatar",
        "health": 200.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("medium_rocket_fire",),
    },
    "laser_tower": {
        "en": "Laser Defense Tower",
        "tr": "Lazer Savunma Kulesi",
        "health": 250.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("prism_tank_fire_high_3p",),
    },
    "ac_130h": {
        "en": "AC-130H Spectre Gunship",
        "tr": "AC-130H Spectre Silahlı Nakliye Uçağı",
        "health": 1000.0,
        "parts": {"move_prop1": "prop1", "move_prop2": "prop2", "move_prop3": "prop3", "move_prop4": "prop4"},
        "hide": ("senpai", "flare"),
        "sounds": ("ac_130h_engine", "a_10a_fire", "plz_05_fire_3p"),
    },
    "ju_87": {
        "en": "Ju-87 Stuka Dive Bomber",
        "tr": "Ju-87 Stuka Dalış Bombardıman Uçağı",
        "health": 250.0,
        "parts": {**TURRET_ONLY_PARTS, "move_propeller": "prop"},
        "hide": ("senpai", "flare"),
        "sounds": ("ju_87_engine", "stuka"),
    },
    "kirov": {
        "en": "Kirov Airship",
        "tr": "Kirov Zeplini",
        "health": 4000.0,
        # prop1-3 Z ekseni, prop4-5 (üst motorlar, -90° X) Y ekseni.
        "parts": {f"move_prop{i}": f"prop{i}" for i in range(1, 6)},
        "hide": ("senpai", "flare"),
        "sounds": ("kirov_engine",),
    },
    "drone": {
        "en": "FPV Drone",
        "tr": "FPV Dron",
        "health": 5.0,
        "geo": "geo/drone.geo.json",
        "texture": "textures/entity/drone.png",
        "icon": "textures/item/drone.png",
        "parts": {"wingFL": "wing_fl", "wingFR": "wing_fr", "wingBR": "wing_br", "wingBL": "wing_bl"},
        "hide": ("senpai",),
        "sounds": ("drone_engine", "yx_100_swarm_drone_release"),
    },
    "air_sheep": {
        "en": "Air Sheep",
        "tr": "Uçan Koyun Zeplini",
        "health": 50.0,
        "parts": {},
        "hide": ("senpai",),
        "sounds": (),
    },
    "happiest_ghast": {
        "en": "Happiest Ghast Gunship",
        "tr": "Happiest Ghast Hava Gemisi",
        "health": 350.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("happiest_ghast_missile_fire", "happiest_ghast_kalibr_missile_fire"),
    },
    "kv_16": {
        "en": "KV-16 Experimental Aircraft",
        "tr": "KV-16 Deneysel Uçak",
        "health": 100.0,
        "parts": {},
        "hide": ("senpai", "flare"),
        "sounds": ("kv_16_engine",),
    },
    "wheel_chair": {
        "en": "Wheelchair",
        "tr": "Tekerlekli Sandalye",
        "health": 30.0,
        "parts": {},
        "hide": ("senpai",),
        "sounds": ("wheel_chair_engine", "wheel_chair_jump"),
    },
    "mortar": {
        "en": "Mortar",
        "tr": "Havan Topu",
        "health": 40.0,
        "icon": "textures/item/mortar_barrel.png",
        "parts": {},
        "hide": ("senpai",),
        "sounds": ("mortar_fire", "mortar_load"),
    },
    "annihilator": {
        "en": "Annihilator Super Cannon",
        "tr": "Annihilator Süper Top",
        "health": 1200.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("annihilator_fire_3p", "annihilator_fire_1p"),
    },
    "waveforce_tower": {
        "en": "Waveforce Defense Tower",
        "tr": "Dalga Kuvveti Savunma Kulesi",
        "health": 400.0,
        "parts": TURRET_ONLY_PARTS,
        "hide": ("senpai", "flare"),
        "sounds": ("waveforce_tower_fire",),
    },
    "tom_6": {
        "en": "Tom-6 Glider",
        "tr": "Tom-6 Planör",
        "health": 40.0,
        "parts": {},
        "hide": ("senpai",),
        "sounds": ("tom_6_engine",),
    },
    "vehicle_assembling_table": {
        "en": "Vehicle Assembling Table",
        "tr": "Araç Montaj Masası",
        "health": 100.0,
        "icon": "textures/bedrock/vehicle/vehicle_assembling_table.png",
        "parts": {},
        "hide": ("senpai",),
        "sounds": (),
    },
}

# Tank topu mermileri (APFSDS için mevcut large_shell_bs.png dokusu kullanılır).
SHELL_ITEMS = {
    "large_shell_ap": {
        "en": "Large Caliber Armor Piercing Shell",
        "tr": "Zırh Delici Top Mermisi (AP)",
        "texture": "textures/item/large_shell_ap.png",
        "max_stack_size": 16,
    },
    "large_shell_he": {
        "en": "Large Caliber High Explosive Shell",
        "tr": "Yüksek Patlayıcı Top Mermisi (HE)",
        "texture": "textures/item/large_shell_he.png",
        "max_stack_size": 16,
    },
    "large_shell_gs": {
        "en": "Large Caliber Grapeshot Shell",
        "tr": "Şarapnel Top Mermisi (GS)",
        "texture": "textures/item/large_shell_gs.png",
        "max_stack_size": 16,
    },
    "large_shell_apfsds": {
        "en": "Large Caliber APFSDS Shell",
        "tr": "APFSDS Top Mermisi",
        "texture": "textures/item/large_shell_bs.png",
        "max_stack_size": 16,
    },
    # Eksik el aletleri, yerleştirilebilir patlayıcılar ve taktik eşyalar:
    "repair_tool": {
        "en": "Repair Tool",
        "tr": "Araç Tamir Aleti",
        "texture": "textures/item/repair_tool_icon.png",
        "max_stack_size": 1,
    },
    "c4_bomb": {
        "en": "C4 Explosive",
        "tr": "C4 Patlayıcı",
        "texture": "textures/item/c4.png",
        "max_stack_size": 8,
    },
    "c4_detonator": {
        "en": "C4 Detonator",
        "tr": "C4 Kumandası",
        "texture": "textures/item/detonator.png",
        "max_stack_size": 1,
    },
    "claymore_mine": {
        "en": "Claymore Mine",
        "tr": "Claymore Mayını",
        "texture": "textures/item/claymore.png",
        "max_stack_size": 8,
    },
    "blu_43_mine": {
        "en": "BLU-43 Anti-Personnel Mine",
        "tr": "BLU-43 Anti-Personel Mayını",
        "texture": "textures/item/blu_43_mine.png",
        "max_stack_size": 16,
    },
    "tm_62": {
        "en": "TM-62 Anti-Tank Mine",
        "tr": "TM-62 Anti-Tank Mayını",
        "texture": "textures/bedrock/projectile/tm_62.png",
        "max_stack_size": 8,
    },
    "ptkm_1r": {
        "en": "PTKM-1R Top-Attack Mine",
        "tr": "PTKM-1R Üstten Vuran Mayın",
        "texture": "textures/item/ptkm_1r.png",
        "max_stack_size": 4,
    },
    "drone_controller": {
        "en": "Drone Controller",
        "tr": "Dron Kumandası",
        "texture": "textures/item/monitor_linked.png",
        "max_stack_size": 1,
    },
    "monitor": {
        "en": "Tactical Monitor",
        "tr": "Taktik Monitör",
        "texture": "textures/item/monitor.png",
        "max_stack_size": 1,
    },
    "artillery_indicator": {
        "en": "Artillery Target Indicator",
        "tr": "Topçu Hedef İşaretleyici",
        "texture": "textures/item/artillery_indicator.png",
        "max_stack_size": 1,
    },
    "crowbar": {
        "en": "Crowbar",
        "tr": "Levye",
        "texture": "textures/item/crowbar.png",
        "max_stack_size": 1,
    },
    "medical_kit": {
        "en": "Medical Kit",
        "tr": "İlk Yardım Çantası",
        "texture": "textures/item/medical_kit.png",
        "max_stack_size": 4,
    },
}

# Araç sekmesinde araçlardan sonra gelen diğer eşyalar (yakıt bidonu + tank topu mermileri).
EXTRA_TAB_ITEMS = ["sbw:jerry_can", "sbw:jerry_can_empty"] + [f"sbw:{s}" for s in SHELL_ITEMS]


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write_json(path, value, compact=False):
    path.parent.mkdir(parents=True, exist_ok=True)
    formatting = {"separators": (",", ":")} if compact else {"indent": 2}
    path.write_text(json.dumps(value, ensure_ascii=False, **formatting) + "\n", encoding="utf-8")


def add_entries(path, entries):
    data = read_json(path) if path.exists() else {}
    data.update(entries)
    write_json(path, data)


def copy_asset(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(EXTRACTED / source, target)


def item_model(name):
    return {"type": "minecraft:model", "model": f"sbw:item/{name}"}


def build_vehicle(vehicle_id, spec):
    item_id = f"sbw:{vehicle_id}"
    geo_rel = spec.get("geo", f"models/bedrock/vehicle/{vehicle_id}.geo.json")
    tex_rel = spec.get("texture", f"textures/bedrock/vehicle/{vehicle_id}.png")
    icon_rel = spec.get("icon", f"textures/vehicle_icon/container/{vehicle_id}.png")
    hide = set(spec.get("hide", DEFAULT_HIDE))
    part_map = spec.get("parts", {})
    health = float(spec.get("health", 175.0))

    geometry = read_json(EXTRACTED / geo_rel)
    # Modeldeki örnek yolcu iskeleti gerçek oyuncuyla çakışmasın.
    model, parts, pivots, stats = convert_parts(geometry, f"sbw:item/{vehicle_id}_model", hide, part_map)
    if not stats["elements"] or stats["out_of_bounds"]:
        raise ValueError(f"{vehicle_id}: geçersiz Horizon model geometrisi (OOB={stats['out_of_bounds']})")
    write_json(ASSETS / f"models/item/{vehicle_id}_3d.json", model, compact=True)
    for part, part_model in parts.items():
        name = f"{vehicle_id}_{part}"
        write_json(ASSETS / f"models/item/{name}.json", part_model, compact=True)
        write_json(ASSETS / f"items/{name}.json", {"model": item_model(name)})
        write_json(DATA / f"item/{name}.json", {"template": "minecraft:stick", "max_stack_size": 1})
    print(f"{vehicle_id} pivotlar (model px): {pivots}")
    tex_out = ASSETS / f"textures/item/{vehicle_id}_model.png"
    layer_rel = spec.get("texture_layer") or (
        f"{tex_rel[:-4]}_layer.png" if tex_rel.endswith(".png") and (EXTRACTED / f"{tex_rel[:-4]}_layer.png").exists() else None
    )
    if layer_rel and (EXTRACTED / layer_rel).exists():
        from PIL import Image
        tex_out.parent.mkdir(parents=True, exist_ok=True)
        base_img = Image.open(EXTRACTED / tex_rel).convert("RGBA")
        layer_img = Image.open(EXTRACTED / layer_rel).convert("RGBA")
        if layer_img.size != base_img.size:
            layer_img = layer_img.resize(base_img.size, Image.Resampling.NEAREST)
        Image.alpha_composite(base_img, layer_img).save(tex_out)
    else:
        copy_asset(tex_rel, tex_out)

    if vehicle_id != "vehicle_assembling_table":
        write_json(ASSETS / f"models/item/{vehicle_id}.json", {
            "parent": "minecraft:item/generated",
            "textures": {"layer0": f"sbw:item/{vehicle_id}"},
        })
        copy_asset(icon_rel, ASSETS / f"textures/item/{vehicle_id}.png")
        write_json(ASSETS / f"items/{vehicle_id}.json", {
            "model": {
                "type": "minecraft:select",
                "property": "minecraft:display_context",
                "cases": [{"when": "none", "model": item_model(f"{vehicle_id}_3d")}],
                "fallback": item_model(vehicle_id),
            },
        })
        write_json(DATA / f"item/{vehicle_id}.json", {"template": "minecraft:stick", "max_stack_size": 1})
    write_json(DATA / f"entity_type/{vehicle_id}.json", {
        "template": "minecraft:wandering_trader",
        "attributes": {"minecraft:max_health": health},
    })

    for locale, key in (("en_us", "en"), ("tr_tr", "tr")):
        name = spec[key]
        add_entries(ASSETS / f"lang/{locale}.json", {
            f"item.sbw.{vehicle_id}": name,
            f"entity.sbw.{vehicle_id}": name,
        })
    print(
        f"{item_id} · {stats['elements']} parça · OOB={stats['out_of_bounds']} "
        f"· dünya ölçeği: {1 / stats['auto_scale']:.5f}"
    )


def build_shell(shell_id, spec):
    copy_asset(spec["texture"], ASSETS / f"textures/item/{shell_id}.png")
    write_json(ASSETS / f"models/item/{shell_id}.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": f"sbw:item/{shell_id}"},
    })
    write_json(ASSETS / f"items/{shell_id}.json", {"model": item_model(shell_id)})
    write_json(DATA / f"item/{shell_id}.json", {
        "template": "minecraft:stick",
        "max_stack_size": int(spec.get("max_stack_size", 16)),
    })
    for locale, key in (("en_us", "en"), ("tr_tr", "tr")):
        add_entries(ASSETS / f"lang/{locale}.json", {f"item.sbw.{shell_id}": spec[key]})
    print(f"sbw:{shell_id} · mermi üretildi ({spec['texture']})")


def collect_sound_events():
    events = []
    seen = set()
    for spec in VEHICLES.values():
        for event in spec.get("sounds", ()):
            if event not in seen:
                seen.add(event)
                events.append(event)
    return events


def build_cannon_shell_3d():
    name = "cannon_shell_model"
    geometry = read_json(EXTRACTED / "models/bedrock/projectile/cannon_shell.geo.json")
    model, _, _, stats = convert_parts(geometry, f"sbw:item/{name}", set(), {})
    if not stats["elements"] or stats["out_of_bounds"]:
        raise ValueError(f"{name}: geçersiz Horizon model geometrisi (OOB={stats['out_of_bounds']})")
    copy_asset("textures/bedrock/projectile/cannon_shell.png", ASSETS / f"textures/item/{name}.png")
    write_json(ASSETS / f"models/item/{name}.json", model, compact=True)
    write_json(ASSETS / f"items/{name}.json", {"model": item_model(name)})
    write_json(DATA / f"item/{name}.json", {"template": "minecraft:stick", "max_stack_size": 1})
    print(f"sbw:{name} · 3B top mermisi üretildi ({stats['elements']} parça, ölçek {1 / stats['auto_scale']:.3f})")


def main():
    for vehicle_id, spec in VEHICLES.items():
        build_vehicle(vehicle_id, spec)
    for shell_id, spec in SHELL_ITEMS.items():
        build_shell(shell_id, spec)
    build_cannon_shell_3d()
    for sprite_name, rel in TANK_HUD_SPRITES.items():
        copy_asset(rel, ASSETS / f"textures/gui/hud/{sprite_name}.png")
    print(f"Tank HUD sprite'ları kopyalandı: {len(TANK_HUD_SPRITES)} PNG (assets/sbw/textures/gui/hud/)")
    write_json(DATA / "creative_tab/vehicles.json", {
        "title": "itemGroup.sbw.vehicles",
        "icon": "sbw:sodayo_pick_up",
        "items": [f"sbw:{vehicle}" for vehicle in VEHICLES] + EXTRA_TAB_ITEMS,
    })
    sounds = read_json(EXTRACTED / "sounds.json")
    for event in collect_sound_events():
        sound = copy.deepcopy(sounds[event])
        for clip in sound["sounds"]:
            relative = clip["name"].split(":", 1)[1]
            clip["name"] = f"sbw:{relative}"
            copy_asset(f"sounds/{relative}.ogg", ASSETS / f"sounds/{relative}.ogg")
        add_entries(ASSETS / "sounds.json", {event: sound})
    for locale, tab in (("en_us", "Superb Warfare: Vehicles"), ("tr_tr", "Superb Warfare: Araçlar")):
        add_entries(ASSETS / f"lang/{locale}.json", {"itemGroup.sbw.vehicles": tab})
    # Patlayıcıların 3B modelleri yukarıdaki düz ikon modellerinin üzerine yazılır.
    import build_payload_content
    build_payload_content.main()


if __name__ == "__main__":
    main()
