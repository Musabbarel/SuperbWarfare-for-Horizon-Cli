#!/usr/bin/env python3
"""42 SBW silahini, 3 el bombasini ve 13 muhimmati Horizon content + mod/api manifestine donusturur.

Yalnizca python3 standart kutuphanesi + tools/geo_to_item_model.py kullanir.
Kullanim:
  python3 sbw-horizon/tools/build_gun_content.py
"""
import copy
import json
import math
import os
import re
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
EXTRACTED_ASSETS = os.path.join(ROOT, "extracted", "assets", "superbwarfare")
EXTRACTED_DATA = os.path.join(ROOT, "extracted", "data", "superbwarfare")
CONTENT = os.path.join(ROOT, "mod", "content")
API_DATA = os.path.join(ROOT, "mod", "api", "data")

sys.path.insert(0, HERE)
import geo_to_item_model as g2m

BULLET_TYPES = ("Rifle", "Smg", "Handgun", "Shotgun", "MachineGun", "Sniper")
SUPPORTED_TYPES = BULLET_TYPES + ("DirectLauncher", "CurvedLauncher", "Special")
SPECIAL_GUNS = {"bocek": "Bocek Yayı", "taser": "Şok Tabancası"}
DEFAULT_HIDE = {"Righthand", "Lefthand", "humu2", "shell"}
ATT_SLOTS = ("scope", "barrel", "mag", "stock", "grip")

ADS_ROT_MAP = {
    "m_60": [0.0, 0.0, -5.0],
    "rpg": [0.0, 0.0, -3.0],
    "igla_9k38": [0.0, 0.0, -8.0],
    "javelin": [0.0, 0.0, -4.75],
}

# SBW 0.8.9.2 bytecode'dan dogrulanmis ADS ofset tablosu: (px_spec, py_list[4], pz_list[4])
SBW_ADS_PX = {
    "aa_12": (2.105, [0.17] * 4, [0.1] * 4),
    "ak_12": (1.96, [0.781, 0.371, -0.021, -0.01], [3.0, 3.4, 4.1, 5.14]),
    "ak_47": ([1.962, 1.962, 1.852, 1.962], [1.071, 0.261, 0.162, 0.099], [2.8, 2.8, 4.74, 4.5]),
    "awm": (2.71, [0.15, 0.28, -0.06, 0.135], [3.5, 2.5, 5.5, 6.7]),
    "devotion": (2.17, [0.17] * 4, [8.8] * 4),
    "glock_17": (1.23, [1.43] * 4, [7.0] * 4),
    "glock_18": (1.23, [1.43] * 4, [7.0] * 4),
    "hk_416": (3.3055, [1.04, 0.52, 0.385, 0.46], [3.0, 3.5, 7.4, 7.5]),
    "homemade_shotgun": (3.725, [1.5] * 4, [1.2] * 4),
    "hunting_rifle": (1.975, [1.2] * 4, [4.0] * 4),
    "insidious": (4.23, [1.28] * 4, [6.2] * 4),
    "k_98": (2.11, [1.52] * 4, [10.0] * 4),
    "m_1911": (1.23, [1.30] * 4, [7.0] * 4),
    "m_2_hb": None,
    "m_4": (2.935, [0.65, 0.2225, 0.5625, 0.6525], [3.0, 3.5, 7.6, 8.4]),
    "m_60": (3.74, [-0.10] * 4, [3.24] * 4),
    "m_870": (1.70, [1.12, -0.10, 1.12, 1.12], [1.5] * 4),
    "m_98b": (2.30, [0.07, 0.008, 0.05, -0.20], [2.5, 2.5, 5.5, 6.0]),
    "marlin": (1.712, [1.06] * 4, [3.0] * 4),
    "minigun": None,
    "mk_14": (2.714, [1.68, 0.23, -0.05, -0.07], [2.0, 3.0, 5.0, 5.2]),
    "mosin_nagant": (2.105, [0.766] * 4, [12.95] * 4),
    "mp_443": (1.23, [1.53] * 4, [7.0] * 4),
    "mp_5": (2.71, [1.07, 0.37, -0.62, 1.07], [4.0, 5.1, 8.0, 4.0]),
    "ntw_20": (4.5525, [-0.25, -0.24, -0.50, -0.28], [7.0, 7.0, 9.8, 9.9]),
    "qbz_191": (3.21, [0.52, 0.63, 0.43, 0.27], [3.4, 3.5, 6.6, 6.4]),
    "qbz_95": (3.71, [0.535, -0.155, -0.975, -0.64], [10.6, 8.8, 14.51, 17.2]),
    "ql_1031": (2.71, [0.68, 0.0225, 0.4325, 0.29], [5.4, 5.5, 8.3, 9.15]),
    "rpk": (2.462, [1.071, -0.101, 0.11, 0.099], [3.3, 4.2, 4.4, 4.6]),
    "sentinel": (2.928, [-0.062] * 4, [10.0] * 4),
    "sks": (1.53, [0.34] * 4, [2.5] * 4),
    "svd": ([1.701, 1.701, 1.531, 1.708], [1.02, 0.04, 0.12, -0.13], [7.0, 7.5, 12.85, 14.08]),
    "trachelium": (3.48, [1.10, -0.18, -0.83, 1.10], [1.0, 6.0, 13.7, 1.0]),
    "vector": (2.356, [0.07, 0.74, 0.12, 0.07], [6.0] * 4),
    "rpg": (0.91, [-0.04] * 4, [0.5] * 4),
    "m_79": (2.2, [0.8] * 4, [0.6] * 4),
    "secondary_cataclysm": (0.9, [0.15] * 4, [6.0] * 4),
    "igla_9k38": (1.66, [3.485] * 4, [8.1] * 4),
    "javelin": (1.66, [5.5] * 4, [15.9] * 4),
    "super_star_shooter": (-0.046, [4.1] * 4, [8.0] * 4),
    "bocek": (0.15, [7.5] * 4, [1.5] * 4),
    "taser": (1.82, [1.3] * 4, [1.5] * 4),
}

SOUND_FIELDS = [
    ("fire_1p", "Fire1P"),
    ("fire_3p", "Fire3P"),
    ("far", "Fire3PFar"),
    ("veryfar", "Fire3PVeryFar"),
    ("fire_1p_s", "Fire1PSilent"),
    ("fire_3p_s", "Fire3PSilent"),
    ("far_s", "Fire3PFarSilent"),
    ("veryfar_s", "Fire3PVeryFarSilent"),
    ("reload_normal", "ReloadNormal"),
    ("reload_empty", "ReloadEmpty"),
    ("reload_prepare", "ReloadPrepare"),
    ("reload_prepare_empty", "ReloadPrepareEmpty"),
    ("reload_prepare_load", "ReloadPrepareLoad"),
    ("reload_loop", "ReloadLoop"),
    ("reload_end", "ReloadEnd"),
    ("bolt", "Bolt"),
    ("locking", "Locking"),
    ("locked", "Locked"),
]

SHARED_SOUND_EVENTS = (
    "explosion_close",
    "explosion_far",
    "explosion_very_far",
    "huge_explosion_close",
    "huge_explosion_far",
    "huge_explosion_very_far",
    "mini_explosion",
    "grenade_throw",
    "grenade_pull",
    "smoke_grenade_release",
    "missile_start",
    "bocek_pull_1p",
    "bocek_pull_3p",
)

GRENADE_ITEMS = [
    ("hand_grenade", "M67 Hand Grenade", "M67 El Bombası", "uncommon", 16),
    ("rgo_grenade", "RGO Impact Grenade", "RGO Çarpma Bombası", "uncommon", 16),
    ("m18_smoke_grenade", "M18 Smoke Grenade", "M18 Sis Bombası", "common", 16),
]

AMMO_ITEMS = [
    ("handgun_ammo", "Handgun Ammo", "Tabanca Mermisi", "common", 64),
    ("rifle_ammo", "Rifle Ammo", "Tüfek Mermisi", "common", 64),
    ("shotgun_ammo", "Shotgun Ammo", "Pompalı Fişeği", "common", 64),
    ("sniper_ammo", "Sniper Ammo", "Keskin Nişancı Mermisi", "common", 64),
    ("heavy_ammo", "Heavy Ammo", "Ağır Mühimmat", "common", 64),
    ("ammo_box", "Ammo Box", "Mermi Kutusu", "uncommon", 1),
    ("creative_ammo_box", "Creative Ammo Box", "Yaratıcı Mermi Kutusu", "epic", 1),
    ("rpg_rocket_tbg", "RPG Rocket Yasin 105 TBG", "RPG Roketi (Termobarik)", "uncommon", 16),
    ("rpg_rocket_standard", "RPG Rocket PG-7VM", "RPG Roketi (Zırh Delici)", "uncommon", 16),
    ("grenade_40mm", "40mm Grenade", "40mm Bombaatar Fişeği", "common", 32),
    ("javelin_missile", "Javelin Missile", "Javelin Füzesi", "rare", 8),
    ("medium_anti_air_missile", "Anti-Air Missile (Igla)", "Igla Uçaksavar Füzesi", "rare", 8),
    ("taser_electrode", "Taser Electrode", "Şok Tabancası Elektrodu", "common", 64),
]


def clamp(v, lo, hi):
    return max(lo, min(hi, v))


def ensure_dir(path):
    os.makedirs(path, exist_ok=True)


def write_json(path, obj, compact=False):
    ensure_dir(os.path.dirname(path))
    with open(path, "w", encoding="utf-8") as f:
        if compact:
            json.dump(obj, f, separators=(",", ":"), ensure_ascii=False)
        else:
            json.dump(obj, f, indent=2, ensure_ascii=False)
            f.write("\n")


def mode_to_int(mode):
    if isinstance(mode, dict):
        mode = mode.get("Mode", "Semi")
    return {"Semi": 0, "Burst": 1, "Auto": 2}.get(str(mode), 0)


def rarity_for(gun_type, name):
    if name in ("ql_1031", "sentinel", "minigun", "ntw_20"):
        return "epic"
    if gun_type in ("Sniper", "MachineGun") or name in (
        "igla_9k38",
        "javelin",
        "secondary_cataclysm",
        "super_star_shooter",
    ):
        return "rare"
    if gun_type in ("Rifle", "Shotgun", "DirectLauncher", "CurvedLauncher"):
        return "uncommon"
    return "common"


def compute_ads_and_muzzle(name, geo_doc, disp_raw, model_3d, stats):
    """Pismis display transformu, auto_scale ve SBW ADS tablosundan ADS/namlu koordinatlarini hesaplar."""
    s = stats["auto_scale"]
    fp_baked = (model_3d.get("display") or {}).get("firstperson_righthand", {})
    sc = fp_baked.get("scale", [1.0, 1.0, 1.0])
    rot = fp_baked.get("rotation", [0.0, 0.0, 0.0])
    tr = fp_baked.get("translation", [0.0, 0.0, 0.0])
    rm = g2m.rot_matrix([math.radians(a) for a in rot])

    def to_cam(piv):
        px_j = [-piv[0] + g2m.OFFSET[0], piv[1] + g2m.OFFSET[1], piv[2] + g2m.OFFSET[2]]
        px_s = [8.0 + (px_j[i] - 8.0) * s for i in range(3)]
        v0 = [px_s[i] / 16.0 - 0.5 for i in range(3)]
        v1 = [v0[i] * sc[i] for i in range(3)]
        v2 = g2m.mat_vec(rm, v1)
        v3 = [v2[i] + tr[i] / 16.0 for i in range(3)]
        return (v3[0] + 0.56, v3[1] - 0.52, v3[2] - 0.72)

    origin_cam_z = to_cam([0.0, 0.0, 0.0])[2]
    depth = max(0.35, -origin_cam_z)
    hip_x = round(clamp(0.15 * depth, 0.04, 0.55), 4)
    bones = {b["name"]: b for b in geo_doc["minecraft:geometry"][0]["bones"]}
    flare_bone = bones.get("flare")
    flare_piv = flare_bone["pivot"] if (flare_bone and "pivot" in flare_bone) else [0.0, 2.0, 0.0]
    fx, fy, fz = to_cam(flare_piv)
    hip = [
        round(clamp(fx, -0.8, 0.8), 4),
        round(clamp(fy, -0.8, 0.3), 4),
        round(clamp(-fz, 0.75, 4.0), 4),
    ]

    spec = SBW_ADS_PX[name]
    if spec is None:
        ads_offsets = [[-0.03, 0.015, 0.0] for _ in range(4)]
        ads_rot = [0.0, 0.0, 0.0]
    else:
        px_spec, py_list, pz_list = spec
        px_list = [px_spec] * 4 if isinstance(px_spec, (int, float)) else list(px_spec)
        S_orig = (disp_raw or {}).get("firstperson_righthand", {}).get("scale", [1.0, 1.0, 1.0])
        k_fp = stats["k_fp"]
        max_safe_az = max(0.02, -0.22 - origin_cam_z) if origin_cam_z < -0.24 else 0.02
        ads_offsets = []
        for si in range(4):
            if name == "ak_47" and si == 0:
                ads_offsets.append([-0.1225, 0.0694, 0.10])
            else:
                ax = round(-px_list[si] * (S_orig[0] / 16.0) * k_fp, 4)
                ay = round(+py_list[si] * (S_orig[1] / 16.0) * k_fp, 4)
                raw_az = min(pz_list[si], 4.5) * (S_orig[2] / 16.0) * k_fp
                az = round(clamp(raw_az, 0.02, min(0.22 * max(k_fp, 0.5), max_safe_az)), 4)
                ads_offsets.append([ax, ay, az])
        ads_rot = list(ADS_ROT_MAP.get(name, [0.0, 0.0, 0.0]))

    ads_m = [
        0.0,
        round(clamp(fy + ads_offsets[0][1], -0.4, 0.15), 4),
        round(clamp(hip[2] - ads_offsets[0][2], 0.6, 3.8), 4),
    ]
    return ads_offsets, ads_rot, hip, ads_m, hip_x


def register_sound(ev_raw, orig_sounds, out_sounds, copied_oggs):
    if not ev_raw or ":" not in ev_raw:
        return None
    ev = ev_raw.split(":", 1)[1]
    if ev == "k_98_prepare_empty" and ev not in orig_sounds:
        ev = "k_98_prepare"
    if ev not in orig_sounds:
        return None
    if ev not in out_sounds:
        entry = copy.deepcopy(orig_sounds[ev])
        new_list = []
        for s in entry.get("sounds", []):
            if isinstance(s, dict):
                sname = s["name"].split(":", 1)[-1]
                s2 = dict(s)
                s2["name"] = f"sbw:{sname}"
                new_list.append(s2)
            else:
                sname = s.split(":", 1)[-1]
                new_list.append({"name": f"sbw:{sname}", "stream": False})
            src_ogg = os.path.join(EXTRACTED_ASSETS, "sounds", f"{sname}.ogg")
            dst_ogg = os.path.join(CONTENT, "assets", "sbw", "sounds", f"{sname}.ogg")
            if os.path.exists(src_ogg) and dst_ogg not in copied_oggs:
                ensure_dir(os.path.dirname(dst_ogg))
                shutil.copy2(src_ogg, dst_ogg)
                copied_oggs.add(dst_ogg)
        entry["sounds"] = new_list
        out_sounds[ev] = entry
    return f"sbw:{ev}"


def verify_model_bounds(mjson, tag):
    for el in mjson.get("elements", []):
        assert all(-16.0 <= v <= 32.0 for v in el["from"] + el["to"]), (tag, el["from"], el["to"])
    for ctx_n, ctx in mjson.get("display", {}).items():
        if isinstance(ctx, dict) and "scale" in ctx:
            assert all(abs(sv) <= 4.0 for sv in ctx["scale"]), (tag, ctx_n, ctx["scale"])


def build_hand_grenade_model():
    """hand_grenade.geo.json (pin kupleri + M67 poly_mesh hacmi) -> Horizon 3D item modeli."""
    with open(os.path.join(EXTRACTED_ASSETS, "models", "bedrock", "item", "hand_grenade.geo.json"), encoding="utf-8") as f:
        geo = copy.deepcopy(json.load(f))
    with open(os.path.join(EXTRACTED_ASSETS, "models", "item", "hand_grenade.json"), encoding="utf-8") as f:
        raw_item = json.load(f)
    disp = copy.deepcopy(raw_item.get("display") or {})
    for k in ("firstperson_lefthand", "thirdperson_lefthand"):
        disp.pop(k, None)

    def make_uv(u, v, w, h):
        return {fn: {"uv": [u, v], "uv_size": [w, h]} for fn in g2m.FACES}

    def oct_cubes(cx, cz, y0, y1, r_in, r_out, uv_rect):
        uv = make_uv(*uv_rect)
        return [
            {"origin": [cx - r_in, y0, cz - r_out], "size": [2 * r_in, y1 - y0, 2 * r_out], "uv": uv},
            {"origin": [cx - r_out, y0, cz - r_in], "size": [2 * r_out, y1 - y0, 2 * r_in], "uv": uv},
            {
                "origin": [cx - r_in, y0, cz - r_out],
                "size": [2 * r_in, y1 - y0, 2 * r_out],
                "pivot": [cx, (y0 + y1) / 2, cz],
                "rotation": [0, 45, 0],
                "uv": uv,
            },
            {
                "origin": [cx - r_out, y0, cz - r_in],
                "size": [2 * r_out, y1 - y0, 2 * r_in],
                "pivot": [cx, (y0 + y1) / 2, cz],
                "rotation": [0, 45, 0],
                "uv": uv,
            },
        ]

    # hand_grenade.geo.json icindeki poly_mesh govde/boyun/tapa/kasik hacmini
    # ayni Bedrock kemik koordinatlarinda opak doku yamalarina eslenmis kuplerle kur
    cx, cz = 0.074, 0.0
    extra_cubes = []
    extra_cubes += oct_cubes(cx, cz, -1.25, -0.75, 0.42, 1.00, (15, 0, 2, 2))
    extra_cubes += oct_cubes(cx, cz, -0.75, 0.95, 0.64, 1.54, (18, 0, 2, 2))
    extra_cubes += oct_cubes(cx, cz, 0.95, 1.52, 0.46, 1.10, (3, 0, 2, 2))
    extra_cubes += oct_cubes(cx, cz, 1.52, 2.02, 0.22, 0.52, (15, 0, 2, 2))
    extra_cubes.append({"origin": [-0.55, 2.02, -0.50], "size": [1.45, 1.10, 1.00], "uv": make_uv(6, 0, 2, 2)})
    extra_cubes.append({"origin": [0.75, 2.75, -0.48], "size": [0.65, 0.35, 0.96], "uv": make_uv(3, 0, 2, 2)})
    extra_cubes.append(
        {
            "origin": [1.20, 1.90, -0.48],
            "size": [0.22, 1.05, 0.96],
            "pivot": [1.31, 2.42, 0.0],
            "rotation": [0, 0, -24],
            "uv": make_uv(18, 0, 2, 2),
        }
    )
    extra_cubes.append(
        {
            "origin": [1.65, -0.75, -0.48],
            "size": [0.20, 2.75, 0.96],
            "pivot": [1.75, 0.62, 0.0],
            "rotation": [0, 0, 7],
            "uv": make_uv(18, 0, 2, 2),
        }
    )
    extra_cubes.append({"origin": [0.30, 2.15, -0.95], "size": [0.65, 0.65, 0.14], "uv": make_uv(37, 0, 2, 1)})

    bone = geo["minecraft:geometry"][0]["bones"][1]
    bone["cubes"] = bone.get("cubes", []) + extra_cubes
    model_3d, _, st = g2m.convert_split(geo, "sbw:item/hand_grenade", disp, set(), verify=True)
    if "gui_light" in raw_item:
        model_3d["gui_light"] = raw_item["gui_light"]
    return model_3d, st["out_of_bounds"]


def build_grenades(models_item_dir, copied_tex, en_lang, tr_lang, gun_tab_items):
    """3 el bombasini (GUI + elde 3D model, doku, Horizon item ve Creative sekmesi) uretir."""
    oob_acc = 0
    for gid, en_n, tr_n, rarity, max_stack in GRENADE_ITEMS:
        en_lang[f"item.sbw.{gid}"] = en_n
        tr_lang[f"item.sbw.{gid}"] = tr_n

        if gid == "hand_grenade":
            src_tex = os.path.join(EXTRACTED_ASSETS, "textures", "bedrock", "item", "hand_grenade.png")
            dst_tex = os.path.join(CONTENT, "assets", "sbw", "textures", "item", "hand_grenade.png")
            ensure_dir(os.path.dirname(dst_tex))
            shutil.copy2(src_tex, dst_tex)
            copied_tex.add(dst_tex)
            model_json, oob = build_hand_grenade_model()
            oob_acc += oob
            if oob > 0:
                raise RuntimeError(f"{gid}: out_of_bounds={oob}")
        else:
            with open(os.path.join(EXTRACTED_ASSETS, "models", "item", f"{gid}.json"), encoding="utf-8") as f:
                model_json = json.load(f)
            model_json.pop("groups", None)
            disp = model_json.get("display")
            if isinstance(disp, dict):
                for k in ("firstperson_lefthand", "thirdperson_lefthand"):
                    disp.pop(k, None)
            new_textures = {}
            for slot, val in model_json.get("textures", {}).items():
                if isinstance(val, str) and val.startswith("superbwarfare:"):
                    rel = val.split(":", 1)[1]
                    t_stem = rel.split("/", 1)[-1]
                    src_tex = os.path.join(EXTRACTED_ASSETS, "textures", f"{rel}.png")
                    dst_tex = os.path.join(CONTENT, "assets", "sbw", "textures", "item", f"{t_stem}.png")
                    if dst_tex not in copied_tex:
                        ensure_dir(os.path.dirname(dst_tex))
                        shutil.copy2(src_tex, dst_tex)
                        copied_tex.add(dst_tex)
                    new_textures[slot] = f"sbw:{rel}"
                else:
                    new_textures[slot] = val
            if "particle" not in new_textures and new_textures:
                new_textures["particle"] = next(iter(new_textures.values()))
            model_json["textures"] = new_textures

        verify_model_bounds(model_json, gid)
        write_json(os.path.join(models_item_dir, f"{gid}.json"), model_json, compact=True)
        write_json(
            os.path.join(CONTENT, "assets", "sbw", "items", f"{gid}.json"),
            {"model": {"type": "minecraft:model", "model": f"sbw:item/{gid}"}},
        )
        write_json(
            os.path.join(CONTENT, "data", "sbw", "horizon", "item", f"{gid}.json"),
            {"template": "minecraft:stick", "max_stack_size": max_stack, "rarity": rarity},
        )
        gun_tab_items.append(f"sbw:{gid}")
    return oob_acc


def main():
    with open(os.path.join(EXTRACTED_ASSETS, "sounds.json"), encoding="utf-8-sig") as f:
        orig_sounds = json.load(f)
    with open(os.path.join(EXTRACTED_ASSETS, "lang", "en_us.json"), encoding="utf-8-sig") as f:
        orig_en = json.load(f)

    # Mevcut dil ve ses dosyasindaki hello_gun/ak_47 girdilerini temel al
    en_lang = {"item.sbw.hello_gun": "Hello Gun", "itemGroup.sbw.guns": "Superb Warfare: Guns", "itemGroup.sbw.ammo": "Superb Warfare: Ammo"}
    tr_lang = {"item.sbw.hello_gun": "Merhaba Silah", "itemGroup.sbw.guns": "Superb Warfare: Silahlar", "itemGroup.sbw.ammo": "Superb Warfare: Mühimmat"}

    out_sounds = {}
    copied_oggs = set()
    copied_tex = set()
    guns_by_type = {t: [] for t in SUPPORTED_TYPES}
    manifest = []
    oob_total = 0
    composite_guns = 0
    submodel_count = 0

    for sev in SHARED_SOUND_EVENTS:
        ev = register_sound(f"superbwarfare:{sev}", orig_sounds, out_sounds, copied_oggs)
        assert ev == f"sbw:{sev}", f"Missing shared sound event: {sev}"

    models_item_dir = os.path.join(CONTENT, "assets", "sbw", "models", "item")
    if os.path.isdir(models_item_dir):
        stale_re = re.compile(r"_(?:scope|barrel|mag|stock|grip)_[^/]*\.json$")
        for fname in os.listdir(models_item_dir):
            if stale_re.search(fname):
                os.remove(os.path.join(models_item_dir, fname))

    gun_files = sorted(os.listdir(os.path.join(EXTRACTED_DATA, "sbw", "guns")))
    for fname in gun_files:
        if not fname.endswith(".json"):
            continue
        name = fname[:-5]
        with open(os.path.join(EXTRACTED_DATA, "sbw", "guns", fname), encoding="utf-8") as f:
            data = json.load(f)
        gtype = data.get("GunType")
        if gtype not in SUPPORTED_TYPES or (gtype == "Special" and name not in SPECIAL_GUNS):
            continue

        with open(os.path.join(EXTRACTED_ASSETS, "sbw", "guns", fname), encoding="utf-8") as f:
            asset = json.load(f)

        model_info = asset.get("Model", {})
        geo_rel = model_info.get("Model", f"superbwarfare:geo/{name}.geo.json").split(":", 1)[-1]
        tex_rel = model_info.get("Texture", f"superbwarfare:textures/item/{name}.png").split(":", 1)[-1]
        tex_stem = os.path.splitext(os.path.basename(tex_rel))[0]

        # Model dokusu (paylasimli ise tek kopya)
        src_tex = os.path.join(EXTRACTED_ASSETS, tex_rel)
        tex_name = f"{tex_stem}_model"
        dst_tex = os.path.join(CONTENT, "assets", "sbw", "textures", "item", f"{tex_name}.png")
        if dst_tex not in copied_tex:
            ensure_dir(os.path.dirname(dst_tex))
            shutil.copy2(src_tex, dst_tex)
            copied_tex.add(dst_tex)

        # Envanter ikonu (kare 128x128)
        icon_name = name
        src_icon = os.path.join(EXTRACTED_ASSETS, "textures", "item", f"{name}_icon.png")
        if not os.path.exists(src_icon) and name == "glock_18":
            icon_name = "glock_17"
            src_icon = os.path.join(EXTRACTED_ASSETS, "textures", "item", "glock_17_icon.png")
        dst_icon = os.path.join(CONTENT, "assets", "sbw", "textures", "item", f"{icon_name}.png")
        if dst_icon not in copied_tex:
            ensure_dir(os.path.dirname(dst_icon))
            shutil.copy2(src_icon, dst_icon)
            copied_tex.add(dst_icon)

        # Display ayarlari
        disp_path = os.path.join(EXTRACTED_ASSETS, "models", "displaysettings", f"{name}.item.json")
        if not os.path.exists(disp_path) and name == "glock_18":
            disp_path = os.path.join(EXTRACTED_ASSETS, "models", "displaysettings", "glock_17.item.json")
        with open(disp_path, encoding="utf-8") as f:
            disp_raw = json.load(f).get("display")
        disp_for_model = copy.deepcopy(disp_raw) if disp_raw else None
        if disp_for_model:
            for k in ("firstperson_lefthand", "thirdperson_lefthand"):
                disp_for_model.pop(k, None)
            disp_for_model.setdefault("gui", {"rotation": [0, -90, 0], "translation": [0, 0, 0], "scale": [0.38, 0.38, 0.38]})

        # Geo -> 3D item modeli (ana govde + eklenti alt modelleri)
        with open(os.path.join(EXTRACTED_ASSETS, geo_rel), encoding="utf-8") as f:
            geo_doc = json.load(f)
        model_3d, parts_models, stats = g2m.convert_split(
            geo_doc,
            f"sbw:item/{tex_name}",
            disp_for_model,
            DEFAULT_HIDE,
            verify=True,
        )
        oob_total += stats["out_of_bounds"]
        if stats["out_of_bounds"] > 0:
            raise RuntimeError(f"{name}: out_of_bounds={stats['out_of_bounds']}")

        write_json(os.path.join(models_item_dir, f"{name}_3d.json"), model_3d, compact=True)
        for (sk, idx), part_model in sorted(parts_models.items()):
            write_json(os.path.join(models_item_dir, f"{name}_{sk}_{idx}.json"), part_model, compact=True)
            submodel_count += 1

        supported_att = [
            [0] + sorted(idx for (sk, idx) in parts_models if sk == slot_key and idx > 0)
            for slot_key in ATT_SLOTS
        ]

        if parts_models:
            composite_guns += 1
            composite_list = [{"type": "minecraft:model", "model": f"sbw:item/{name}_3d"}]
            for sk, idx in sorted(parts_models):
                composite_list.append(
                    {
                        "type": "minecraft:condition",
                        "property": f"sbw:{sk}_{idx}",
                        "on_true": {"type": "minecraft:model", "model": f"sbw:item/{name}_{sk}_{idx}"},
                        "on_false": {"type": "minecraft:empty"},
                    }
                )
            fallback = {"type": "minecraft:composite", "models": composite_list}
        else:
            fallback = {"type": "minecraft:model", "model": f"sbw:item/{name}_3d"}

        write_json(
            os.path.join(models_item_dir, f"{name}.json"),
            {"parent": "minecraft:item/handheld", "textures": {"layer0": f"sbw:item/{icon_name}"}},
        )
        write_json(
            os.path.join(CONTENT, "assets", "sbw", "items", f"{name}.json"),
            {
                "model": {
                    "type": "minecraft:select",
                    "property": "minecraft:display_context",
                    "cases": [{"when": "gui", "model": {"type": "minecraft:model", "model": f"sbw:item/{name}"}}],
                    "fallback": fallback,
                },
                "hand_animation_on_swap": False,
                "swap_animation_scale": 0.0,
            },
        )

        # Horizon item JSON (baslangic ammo / mod)
        cap = data.get("Magazine")
        if cap is None:
            cap = data.get("MaxEnergy", 0)
        cap = int(cap) if cap else 0
        def_mode = mode_to_int(data.get("DefaultFireMode") or "Semi")
        write_json(
            os.path.join(CONTENT, "data", "sbw", "horizon", "item", f"{name}.json"),
            {
                "template": "minecraft:stick",
                "max_stack_size": 1,
                "rarity": rarity_for(gtype, name),
                "components": {"sbw:gun_state": {"ammo": cap, "mode": def_mode}},
            },
        )

        # Ses olaylari
        def extract_sound_map(si):
            smap = {}
            if not isinstance(si, dict):
                return smap
            for out_k, in_k in SOUND_FIELDS:
                if in_k in si:
                    ev = register_sound(si[in_k], orig_sounds, out_sounds, copied_oggs)
                    if ev:
                        smap[out_k] = ev
            return smap

        sound_info = data.get("SoundInfo")
        if name == "bocek":
            sound_info = {
                "Fire1P": "superbwarfare:bocek_zoom_fire_1p",
                "Fire3P": "superbwarfare:bocek_zoom_fire_3p",
            }
        sounds_obj = extract_sound_map(sound_info)
        mode_sounds = []
        afm = data.get("AvailableFireModes")
        for fm in (afm if isinstance(afm, list) else []):
            if isinstance(fm, dict) and isinstance(fm.get("Override"), dict) and "SoundInfo" in fm["Override"]:
                ms = extract_sound_map(fm["Override"]["SoundInfo"])
                if ms:
                    mode_sounds.append({"mode": fm.get("Name") or fm.get("Mode", ""), "sounds": ms})

        ads_offsets, ads_rot, muzzle_hip, muzzle_ads, hip_x = compute_ads_and_muzzle(
            name, geo_doc, disp_raw, model_3d, stats
        )

        # Dil
        disp_name = orig_en.get(f"item.superbwarfare.{name}", name.replace("_", " ").title())
        en_lang[f"item.sbw.{name}"] = disp_name
        tr_lang[f"item.sbw.{name}"] = SPECIAL_GUNS.get(name, disp_name)

        hide_crosshair = asset.get("HideCrosshairWhenZoom")
        flare_sz = asset.get("FlareSize")
        guns_by_type[gtype].append(f"sbw:{name}")
        manifest.append(
            {
                "id": name,
                "item": f"sbw:{name}",
                "gun_type": gtype,
                "data": data,
                "ads_offset": ads_offsets[0],
                "ads_offsets": ads_offsets,
                "ads_rot": ads_rot,
                "hip_x": hip_x,
                "muzzle_hip": muzzle_hip,
                "muzzle_ads": muzzle_ads,
                "hide_crosshair_when_zoom": True if hide_crosshair is None else bool(hide_crosshair),
                "flare_size": 0.35 if flare_sz is None else float(flare_sz),
                "supported_att": supported_att,
                "sounds": sounds_obj,
                "mode_sounds": mode_sounds,
            }
        )

    # Creative tab: Silahlar (kategori sirasiyla + 3 el bombasi + hello_gun)
    gun_tab_items = []
    for t in SUPPORTED_TYPES:
        gun_tab_items.extend(guns_by_type[t])
    oob_total += build_grenades(models_item_dir, copied_tex, en_lang, tr_lang, gun_tab_items)
    gun_tab_items.append("sbw:hello_gun")
    write_json(
        os.path.join(CONTENT, "data", "sbw", "horizon", "creative_tab", "guns.json"),
        {"title": "itemGroup.sbw.guns", "icon": "sbw:ak_47", "items": gun_tab_items},
    )

    # Mermi esyalari + mermi kutulari + Creative Ammo sekmesi
    ammo_tab_items = []
    for aid, en_n, tr_n, rarity, max_stack in AMMO_ITEMS:
        en_lang[f"item.sbw.{aid}"] = en_n
        tr_lang[f"item.sbw.{aid}"] = tr_n
        src_tex = os.path.join(EXTRACTED_ASSETS, "textures", "item", f"{aid}.png")
        dst_tex = os.path.join(CONTENT, "assets", "sbw", "textures", "item", f"{aid}.png")
        ensure_dir(os.path.dirname(dst_tex))
        shutil.copy2(src_tex, dst_tex)
        copied_tex.add(dst_tex)
        write_json(
            os.path.join(CONTENT, "assets", "sbw", "models", "item", f"{aid}.json"),
            {"parent": "minecraft:item/generated", "textures": {"layer0": f"sbw:item/{aid}"}},
        )
        write_json(
            os.path.join(CONTENT, "assets", "sbw", "items", f"{aid}.json"),
            {"model": {"type": "minecraft:model", "model": f"sbw:item/{aid}"}},
        )
        h_item = {"template": "minecraft:stick", "max_stack_size": max_stack, "rarity": rarity}
        if aid == "ammo_box":
            h_item["components"] = {
                "sbw:ammo_box": {"handgun": 60, "rifle": 120, "shotgun": 32, "sniper": 20, "heavy": 40}
            }
        write_json(os.path.join(CONTENT, "data", "sbw", "horizon", "item", f"{aid}.json"), h_item)
        ammo_tab_items.append(f"sbw:{aid}")

    write_json(
        os.path.join(CONTENT, "data", "sbw", "horizon", "creative_tab", "ammo.json"),
        {"title": "itemGroup.sbw.ammo", "icon": "sbw:ammo_box", "items": ammo_tab_items},
    )

    write_json(os.path.join(CONTENT, "assets", "sbw", "sounds.json"), out_sounds)
    write_json(os.path.join(CONTENT, "assets", "sbw", "lang", "en_us.json"), en_lang)
    write_json(os.path.join(CONTENT, "assets", "sbw", "lang", "tr_tr.json"), tr_lang)
    write_json(os.path.join(API_DATA, "guns_manifest.json"), manifest, compact=True)

    # Self-verification
    assert len(manifest) == 42, f"Expected 42 guns, got {len(manifest)}"
    assert oob_total == 0, f"Expected OOB=0, got {oob_total}"
    assert len(copied_tex) < 130, f"Expected < 130 textures, got {len(copied_tex)}"
    assert len(gun_tab_items) == 46, f"Expected 46 guns-tab items, got {len(gun_tab_items)}"
    assert len(ammo_tab_items) == 13, f"Expected 13 ammo-tab items, got {len(ammo_tab_items)}"
    for sev in SHARED_SOUND_EVENTS:
        assert sev in out_sounds, f"Missing shared sound {sev} in out_sounds"

    def verify_item_bundle(iid, has_3d_suffix=False):
        ipath = os.path.join(CONTENT, "assets", "sbw", "items", f"{iid}.json")
        mpath = os.path.join(models_item_dir, f"{iid}.json")
        hpath = os.path.join(CONTENT, "data", "sbw", "horizon", "item", f"{iid}.json")
        assert os.path.exists(ipath), f"Missing {ipath}"
        assert os.path.exists(mpath), f"Missing {mpath}"
        assert os.path.exists(hpath), f"Missing {hpath}"
        models_to_check = [mpath]
        if has_3d_suffix:
            m3d_path = os.path.join(models_item_dir, f"{iid}_3d.json")
            assert os.path.exists(m3d_path), f"Missing {m3d_path}"
            models_to_check.append(m3d_path)
        for mp in models_to_check:
            with open(mp, encoding="utf-8") as f:
                mj = json.load(f)
            verify_model_bounds(mj, (iid, mp))
            for tval in mj.get("textures", {}).values():
                if isinstance(tval, str) and tval.startswith("sbw:item/"):
                    tstem = tval.split("/", 1)[1]
                    tpath = os.path.join(CONTENT, "assets", "sbw", "textures", "item", f"{tstem}.png")
                    assert os.path.exists(tpath), f"Missing referenced texture {tpath} for {iid}"

    by_id = {e["id"]: e for e in manifest}
    for e in manifest:
        gid = e["id"]
        assert len(e["ads_offsets"]) == 4 and e["ads_offset"] == e["ads_offsets"][0], gid
        assert len(e["ads_rot"]) == 3 and all(math.isfinite(v) for v in e["ads_rot"]), gid
        assert all(len(off) == 3 and all(math.isfinite(v) for v in off) for off in e["ads_offsets"]), gid
        assert 0.04 <= e["hip_x"] <= 0.55 and math.isfinite(e["hip_x"]), gid
        assert len(e["supported_att"]) == 5 and all(s[0] == 0 for s in e["supported_att"]), gid
        verify_item_bundle(gid, has_3d_suffix=True)
        item_def = json.load(open(os.path.join(CONTENT, "assets", "sbw", "items", f"{gid}.json"), encoding="utf-8"))
        fb = item_def["model"]["fallback"]
        refs = []
        if fb["type"] == "minecraft:composite":
            for node in fb["models"]:
                if node["type"] == "minecraft:model":
                    refs.append(node["model"])
                elif node["type"] == "minecraft:condition":
                    refs.append(node["on_true"]["model"])
        else:
            refs.append(fb["model"])
        for ref in refs:
            rel = ref.split(":", 1)[1].split("/", 1)[1]
            mpath = os.path.join(models_item_dir, f"{rel}.json")
            assert os.path.exists(mpath), f"Missing referenced model {mpath}"
            mjson = json.load(open(mpath, encoding="utf-8"))
            verify_model_bounds(mjson, (gid, ref))

    launchers = ("rpg", "m_79", "secondary_cataclysm", "igla_9k38", "javelin", "super_star_shooter")
    grenades = ("hand_grenade", "rgo_grenade", "m18_smoke_grenade")
    new_ammo = ("rpg_rocket_tbg", "rpg_rocket_standard", "grenade_40mm", "javelin_missile", "medium_anti_air_missile")
    for lid in launchers:
        assert lid in by_id, f"Missing launcher {lid}"
        verify_item_bundle(lid, has_3d_suffix=True)
        assert os.path.exists(os.path.join(CONTENT, "assets", "sbw", "textures", "item", f"{lid}.png")), lid
    for gid in grenades:
        verify_item_bundle(gid, has_3d_suffix=False)
        assert f"sbw:{gid}" in gun_tab_items, gid
    for aid in new_ammo:
        verify_item_bundle(aid, has_3d_suffix=False)
        assert os.path.exists(os.path.join(CONTENT, "assets", "sbw", "textures", "item", f"{aid}.png")), aid
        assert f"sbw:{aid}" in ammo_tab_items, aid

    assert by_id["ak_47"]["ads_offset"] == [-0.1225, 0.0694, 0.10]
    assert by_id["m_60"]["ads_rot"] == [0.0, 0.0, -5.0]
    assert by_id["rpg"]["ads_rot"] == [0.0, 0.0, -3.0]
    assert by_id["igla_9k38"]["ads_rot"] == [0.0, 0.0, -8.0]
    assert by_id["javelin"]["ads_rot"] == [0.0, 0.0, -4.75]
    assert "locking" in by_id["igla_9k38"]["sounds"] and "locked" in by_id["igla_9k38"]["sounds"]
    assert "locking" in by_id["javelin"]["sounds"] and "locked" in by_id["javelin"]["sounds"]
    assert by_id["m_2_hb"]["hide_crosshair_when_zoom"] is False
    assert by_id["minigun"]["hide_crosshair_when_zoom"] is False
    for iron_gun in ("m_4", "qbz_191", "m_98b", "ntw_20", "vector", "rpg"):
        assert os.path.exists(os.path.join(models_item_dir, f"{iron_gun}_scope_0.json")), iron_gun
        item_def = json.load(open(os.path.join(CONTENT, "assets", "sbw", "items", f"{iron_gun}.json"), encoding="utf-8"))
        props = [n.get("property") for n in item_def["model"]["fallback"]["models"] if n.get("type") == "minecraft:condition"]
        assert "sbw:scope_0" in props, iron_gun
    for scope2_gun in ("ak_47", "svd"):
        s2_path = os.path.join(models_item_dir, f"{scope2_gun}_scope_2.json")
        assert os.path.exists(s2_path), f"Missing {s2_path}"
        with open(s2_path, encoding="utf-8") as f:
            mjson = json.load(f)
        els = mjson["elements"]
        assert len(els) >= 150, (scope2_gun, len(els))
        z_span = max(max(el["from"][2], el["to"][2]) for el in els) - min(min(el["from"][2], el["to"][2]) for el in els)
        assert z_span >= 4.0, (scope2_gun, z_span)

    print(
        f"Uretildi: {len(manifest)} silah ({composite_guns} composite, {submodel_count} alt model), "
        f"{len(GRENADE_ITEMS)} el bombasi, {len(AMMO_ITEMS)} muhimmat, "
        f"{len(out_sounds)} ses olayi, {len(copied_oggs)} ogg, {len(copied_tex)} doku, OOB={oob_total}"
    )
    for k in ("m_2_hb", "k_98", "glock_17", "m_4", "hk_416", "ak_47", "ntw_20", *launchers):
        e = by_id[k]
        print(
            f"  {k:20s} ads={e['ads_offset']} rot={e['ads_rot']} hip_x={e['hip_x']} "
            f"hip={e['muzzle_hip']} ads_m={e['muzzle_ads']} "
            f"zoom_hide={e['hide_crosshair_when_zoom']} flare={e['flare_size']} att={e['supported_att']}"
        )


if __name__ == "__main__":
    main()
