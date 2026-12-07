#!/usr/bin/env python3
"""Patlayici (C4/mayin) 3B modelleri + ozel roket turleri + suru dron modeli.

Uretilenler (mod/content):
  * c4_bomb, claymore_mine, c4_detonator: orijinal Java (Blockbench) item modelleri
    (eski `item/generated` 128px UV atlasini ekstrude ediyordu -> eldeki bozuk goruntu).
  * tm_62, ptkm_1r: bedrock geo -> item modeli (orijinal display ile).
  * c4_placed, claymore_placed, blu_43_placed: yere yerlestirilmis gorunum (geo).
  * small_rocket_model + rocket_incendiary/poison/smoke/flash: small_rocket.geo, renk tonlu dokular.
  * swarm_drone_model: swarm_drone.geo.
Kullanim: python3 tools/build_payload_content.py
"""
import json, os, re, shutil, subprocess, sys
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
EXT = os.path.join(ROOT, "extracted/assets/superbwarfare")
OUT = os.path.join(ROOT, "mod/content")
A = os.path.join(OUT, "assets/sbw")
GEO = os.path.join(EXT, "models/bedrock/projectile")
PTEX = os.path.join(EXT, "textures/bedrock/projectile")

# Roket yukleri: (item, ton RGB, en, tr)
ROCKETS = [
    ("rocket_incendiary", (255, 90, 20), "Incendiary Rocket", "Yakıcı Roket"),
    ("rocket_poison", (70, 200, 40), "Poison Rocket", "Zehirli Roket"),
    ("rocket_smoke", (170, 170, 170), "Smoke Rocket", "Duman Roketi"),
    ("rocket_flash", (255, 255, 210), "Flash Rocket", "Körlük (Parlama) Roketi"),
]
# Yalniz dunyada cizilen gizli modeller: (item, geo, doku)
HIDDEN = [
    ("c4_placed", "c4", "c4"),
    ("claymore_placed", "claymore", "claymore"),
    ("blu_43_placed", "blu_43", "blu_43"),
    ("small_rocket_model", "small_rocket", "small_rocket"),
    ("swarm_drone_model", "swarm_drone", "swarm_drone"),
]
ROCKET_GUI = {
    "gui": {"rotation": [30, 45, 0], "translation": [0, 0, 0], "scale": [0.45, 0.45, 0.45]},
    "ground": {"translation": [0, 2, 0], "scale": [0.4, 0.4, 0.4]},
    "fixed": {"rotation": [0, 90, 0], "scale": [0.6, 0.6, 0.6]},
    "thirdperson_righthand": {"rotation": [80, 0, 0], "translation": [0, 2, 1], "scale": [0.45, 0.45, 0.45]},
    "firstperson_righthand": {"rotation": [0, -20, 0], "translation": [1, 2, 0], "scale": [0.45, 0.45, 0.45]},
}


def wj(path, obj):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(obj, f, ensure_ascii=False, indent=2)
        f.write("\n")


def register(item, stack=1, rarity=None):
    d = {"template": "minecraft:stick", "max_stack_size": stack}
    if rarity:
        d["rarity"] = rarity
    wj(os.path.join(OUT, f"data/sbw/horizon/item/{item}.json"), d)
    wj(os.path.join(A, f"items/{item}.json"), {"model": {"type": "minecraft:model", "model": f"sbw:item/{item}"}})


def geo_model(geo, item, texture, display=None):
    out = os.path.join(A, f"models/item/{item}.json")
    cmd = [sys.executable, os.path.join(HERE, "geo_to_item_model.py"), os.path.join(GEO, f"{geo}.geo.json"), out,
           "--texture", f"sbw:item/{texture}", "--keep-all", "--hide"]
    if display:
        tmp = out + ".display.json"
        wj(tmp, {"display": display})
        cmd += ["--display", tmp]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
    if display:
        os.remove(tmp)
        # geo_to_item_model sol eli gizler; display'i aynen koru.
        m = json.load(open(out, encoding="utf-8"))
        m["display"] = display
        wj(out, m)


def java_model(src, item, remap):
    m = json.load(open(os.path.join(EXT, f"models/item/{src}.json"), encoding="utf-8"))
    m["textures"] = {k: remap for k in m.get("textures", {})}
    m.pop("credit", None)
    wj(os.path.join(A, f"models/item/{item}.json"), m)


def tint(src, dst, rgb):
    im = Image.open(src).convert("RGBA")
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            lum = (r * 0.3 + g * 0.59 + b * 0.11) / 255.0
            k = 0.55
            px[x, y] = tuple(min(255, int(c * (1 - k) + t * lum * k * 1.4)) for c, t in zip((r, g, b), rgb)) + (a,)
    im.save(dst)


def main():
    tex = os.path.join(A, "textures/item")
    # 1) Eldeki/ikon modelleri.
    java_model("c4_bomb", "c4_bomb", "sbw:item/c4_bomb")
    java_model("claymore_mine", "claymore_mine", "sbw:item/claymore_mine")
    java_model("detonator", "c4_detonator", "sbw:item/c4_detonator")
    for item in ("tm_62", "ptkm_1r"):
        disp = json.load(open(os.path.join(EXT, f"models/item/{item}.json"), encoding="utf-8")).get("display")
        shutil.copy(os.path.join(PTEX, f"{item}.png"), os.path.join(tex, f"{item}_model.png"))
        geo_model("ptkm_1r_item" if item == "ptkm_1r" else item, item, f"{item}_model", disp)
    # 2) Gizli dunya modelleri.
    for item, geo, t in HIDDEN:
        shutil.copy(os.path.join(PTEX, f"{t}.png"), os.path.join(tex, f"{item}.png"))
        geo_model(geo, item, item)
        register(item)
    # 3) Ozel roketler (3B ikon + ucus modeli).
    for item, rgb, _, _ in ROCKETS:
        tint(os.path.join(PTEX, "small_rocket.png"), os.path.join(tex, f"{item}.png"), rgb)
        geo_model("small_rocket", item, item, ROCKET_GUI)
        register(item, 16, "uncommon")
    # 4) Dil + yaratici sekme.
    for lang, idx in (("en_us", 2), ("tr_tr", 3)):
        p = os.path.join(A, f"lang/{lang}.json")
        d = json.load(open(p, encoding="utf-8"))
        for r in ROCKETS:
            d[f"item.sbw.{r[0]}"] = r[idx]
        for item, _, _ in HIDDEN:
            d.setdefault(f"item.sbw.{item}", item)
        wj(p, d)
    p = os.path.join(OUT, "data/sbw/horizon/creative_tab/ammo.json")
    tab = json.load(open(p, encoding="utf-8"))
    for r in ROCKETS:
        if f"sbw:{r[0]}" not in tab["items"]:
            tab["items"].append(f"sbw:{r[0]}")
    wj(p, tab)
    print("tamam:", len(ROCKETS), "roket,", len(HIDDEN), "gizli model")


if __name__ == "__main__":
    main()
