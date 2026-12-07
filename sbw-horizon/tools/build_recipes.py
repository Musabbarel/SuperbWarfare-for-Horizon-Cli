#!/usr/bin/env python3
"""Faz 5: Superb Warfare -> Horizon Survival crafting tarifleri üreticisi.

`sbw-horizon/mod/content/data/sbw/recipe/*.json` dosyalarını standart
Minecraft 1.21.1 `minecraft:crafting_shaped` formatında üretir ve her hedef
eşyanın `data/sbw/horizon/item/<id>.json` olarak mevcut olduğunu doğrular.
"""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
CONTENT = ROOT / "mod/content"
ITEMS_DIR = CONTENT / "data/sbw/horizon/item"
RECIPE_DIR = CONTENT / "data/sbw/recipe"

I = "minecraft:iron_ingot"
IB = "minecraft:iron_block"
C = "minecraft:copper_ingot"
G = "minecraft:gunpowder"
R = "minecraft:redstone"
RB = "minecraft:redstone_block"
D = "minecraft:diamond"
N = "minecraft:netherite_ingot"
T = "minecraft:tnt"
P = "minecraft:glass_pane"
W = "minecraft:oak_planks"
S = "minecraft:stick"
O = "minecraft:obsidian"
A = "minecraft:gold_ingot"
B = "minecraft:oak_boat"
E = "minecraft:blaze_rod"
F = "minecraft:feather"

RECIPES = {
    # --- Mühimmat & Kutular ---
    "handgun_ammo": ([" C ", " G ", " C "], {"C": C, "G": G}, 16),
    "rifle_ammo": ([" I ", "CGC", " C "], {"I": I, "C": C, "G": G}, 16),
    "shotgun_ammo": ([" I ", "RGR", " C "], {"I": I, "R": R, "G": G, "C": C}, 12),
    "sniper_ammo": ([" I ", "IGI", " C "], {"I": I, "G": G, "C": C}, 8),
    "heavy_ammo": ([" I ", "IGI", "CCC"], {"I": I, "G": G, "C": C}, 8),
    "ammo_box": (["III", "IWI", "III"], {"I": I, "W": "minecraft:chest"}, 1),
    "rpg_rocket_standard": ([" I ", "ITI", " G "], {"I": I, "T": T, "G": G}, 2),
    "rpg_rocket_tbg": ([" E ", "ITI", " G "], {"E": E, "I": I, "T": T, "G": G}, 2),
    "grenade_40mm": ([" C ", "GTG", " I "], {"C": C, "G": G, "T": T, "I": I}, 4),
    "javelin_missile": ([" R ", "ITI", "AGA"], {"R": R, "I": I, "T": T, "A": A, "G": G}, 1),
    "medium_anti_air_missile": ([" P ", "ITI", "RGR"], {"P": P, "I": I, "T": T, "R": R, "G": G}, 1),
    "large_shell_ap": ([" I ", "IDI", "GGG"], {"I": I, "D": D, "G": G}, 2),
    "large_shell_he": ([" I ", "ITI", "GGG"], {"I": I, "T": T, "G": G}, 2),
    "large_shell_apfsds": ([" N ", "IDI", "GGG"], {"N": N, "I": I, "D": D, "G": G}, 2),
    "large_shell_gs": ([" C ", "IGI", "GGG"], {"C": C, "I": I, "G": G}, 2),

    # --- El Bombaları ---
    "hand_grenade": ([" I ", "IGI", " I "], {"I": I, "G": G}, 2),
    "rgo_grenade": ([" R ", "IGI", " I "], {"R": R, "I": I, "G": G}, 2),
    "m18_smoke_grenade": ([" I ", "GCG", " I "], {"I": I, "G": G, "C": "minecraft:coal"}, 2),

    # --- Temel Silahlar (Survival erişimi) ---
    "glock_17": (["III", "  I", "  S"], {"I": I, "S": S}, 1),
    "m_1911": (["III", "  W", "  S"], {"I": I, "W": W, "S": S}, 1),
    "ak_47": (["III", "IWW", " S "], {"I": I, "W": W, "S": S}, 1),
    "m_4": (["III", "IRI", " S "], {"I": I, "R": R, "S": S}, 1),
    "m_870": (["III", "WWI", "  W"], {"I": I, "W": W}, 1),
    "k_98": (["IIP", "WWW", "  W"], {"I": I, "P": P, "W": W}, 1),
    "svd": (["IIP", "IWW", " R "], {"I": I, "P": P, "W": W, "R": R}, 1),
    "m_98b": (["IDP", "III", " S "], {"I": I, "D": D, "P": P, "S": S}, 1),
    "m_249": (["III", "IBI", "S S"], {"I": I, "B": IB, "S": S}, 1),
    "rpg": (["  T", "III", "W  "], {"T": T, "I": I, "W": W}, 1),
    "m_79": (["II ", "IW ", "  W"], {"I": I, "W": W}, 1),
    "javelin": (["IPR", "IBI", "R  "], {"I": I, "P": P, "R": R, "B": IB}, 1),
    "igla_9k38": (["IPR", "III", "R  "], {"I": I, "P": P, "R": R}, 1),
    "bocek": ([" IS", "I S", " IS"], {"I": I, "S": "minecraft:string"}, 1),
    "taser": ([" C ", "CRC", " I "], {"C": C, "R": R, "I": I}, 1),

    # --- Araçlar: Tekerlekli ---
    "sodayo_pick_up": (["IPI", "BRB", "I I"], {"I": I, "P": P, "B": IB, "R": R}, 1),
    "sodayo_pick_up_hmg": ([" I ", "BSB", " R "], {"I": I, "B": IB, "S": "sbw:sodayo_pick_up", "R": R}, 1),
    "sodayo_pick_up_rocket": ([" T ", "BSB", " R "], {"T": T, "B": IB, "S": "sbw:sodayo_pick_up", "R": R}, 1),
    "sodayo_pick_up_tow": ([" D ", "BSB", " T "], {"D": D, "B": IB, "S": "sbw:sodayo_pick_up", "T": T}, 1),
    "truck": (["IPI", "BBB", "B B"], {"I": I, "P": P, "B": IB}, 1),
    "lav_150": (["IBI", "BRB", "I I"], {"I": I, "B": IB, "R": RB}, 1),
    "lav_25": (["DBI", "BRB", "B B"], {"D": D, "I": I, "B": IB, "R": RB}, 1),
    "lav_ad": (["RBR", "BDB", "B B"], {"R": RB, "B": IB, "D": D}, 1),
    "fh_77bw": (["TBT", "BRB", "B B"], {"T": T, "B": IB, "R": RB}, 1),

    # --- Araçlar: Paletli Tanklar & ZMA ---
    "bmp_2": (["IBI", "BTB", "OOO"], {"I": I, "B": IB, "T": T, "O": O}, 1),
    "bradley": (["DBI", "BTB", "OOO"], {"D": D, "I": I, "B": IB, "T": T, "O": O}, 1),
    "t_90a": (["BDB", "BRB", "OOO"], {"B": IB, "D": D, "R": RB, "O": O}, 1),
    "m_1a_2": (["BNB", "BRB", "OOO"], {"B": IB, "N": N, "R": RB, "O": O}, 1),
    "ztz_99a": (["DBD", "BRB", "OOO"], {"D": D, "B": IB, "R": RB, "O": O}, 1),
    "yx_100": (["NNN", "BRB", "OOO"], {"N": N, "B": IB, "R": RB, "O": O}, 1),
    "plz_05": (["TBT", "BRB", "OOO"], {"T": T, "B": IB, "R": RB, "O": O}, 1),
    "prism_tank": (["EDE", "BRB", "OOO"], {"E": E, "D": D, "B": IB, "R": RB, "O": O}, 1),

    # --- Araçlar: Su Araçları ---
    "tiny_speedboat": ([" I ", "RBR", "III"], {"I": I, "R": R, "B": B}, 1),
    "speedboat": (["IPI", "RBR", "BBB"], {"I": I, "P": P, "R": RB, "B": B}, 1),

    # --- Araçlar: Hava Araçları ---
    "ah_6": (["III", "PBP", " R "], {"I": I, "P": P, "B": IB, "R": RB}, 1),
    "mi_28": (["IBI", "DBD", " T "], {"I": I, "B": IB, "D": D, "T": T}, 1),
    "a_10a": (["FIF", "DBD", " T "], {"F": F, "I": I, "D": D, "B": IB, "T": T}, 1),
    "j_16": (["FNF", "DBD", " R "], {"F": F, "N": N, "D": D, "B": IB, "R": RB}, 1),

    # --- Sabit Silahlar ve Savunma Kuleleri ---
    "tow": ([" T ", "IRI", "I I"], {"T": T, "I": I, "R": R}, 1),
    "mk_42": (["III", "BTB", "BBB"], {"I": I, "B": IB, "T": T}, 1),
    "mle_1934": (["IDI", "BTB", "BBB"], {"I": I, "D": D, "B": IB, "T": T}, 1),
    "bl_132": (["ITI", "BRB", "BBB"], {"I": I, "T": T, "B": IB, "R": RB}, 1),
    "hpj_11": (["IRI", "BDB", "BBB"], {"I": I, "R": RB, "B": IB, "D": D}, 1),
    "type_63": (["TTT", "IRI", "I I"], {"T": T, "I": I, "R": R}, 1),
    "laser_tower": ([" E ", "DRD", "BBB"], {"E": E, "D": D, "R": RB, "B": IB}, 1),
}


def main():
    RECIPE_DIR.mkdir(parents=True, exist_ok=True)
    written = 0
    skipped = []
    for item_id, (pattern, key, count) in RECIPES.items():
        if not (ITEMS_DIR / f"{item_id}.json").exists():
            skipped.append(item_id)
            continue
        data = {
            "type": "minecraft:crafting_shaped",
            "pattern": pattern,
            "key": key,
            "result": {"id": f"sbw:{item_id}", "count": count},
        }
        (RECIPE_DIR / f"{item_id}.json").write_text(json.dumps(data, indent=2) + "\n")
        written += 1
    print(f"Tarifler üretildi: {written} (atlanan: {len(skipped)} -> {skipped})")


if __name__ == "__main__":
    main()
