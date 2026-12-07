#!/usr/bin/env python3
"""Kayıt 36 T1: orijinal tariflerin istediği eksik eşyalar (malzeme, parça, plan, araç mühimmatı, alet, zırh).

Orijinal jar çıktısından (`extracted/`) model, doku ve İngilizce adı alır; `mod/content/` altına yazar:
  assets/sbw/items/<id>.json, assets/sbw/models/item/<id>.json (+ ebeveyn modeller), assets/sbw/textures/...,
  data/sbw/horizon/item/<id>.json, dil dosyaları, Creative "Malzemeler" sekmesi.
Hariç (kullanıcı kararı): perkler ve araç silahlanma modülleri. Bloklar T2'de (build_blocks_content.py).
Yeniden çalıştırılabilir: var olan eşyaların dosyalarını ezer, başka eşyalara dokunmaz.
"""

import json
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
EX = ROOT / "extracted"
EX_ASSETS = EX / "assets/superbwarfare"
EX_RECIPES = EX / "data/superbwarfare/recipe"
CONTENT = ROOT / "mod/content"
ASSETS = CONTENT / "assets/sbw"
ITEM_DATA = CONTENT / "data/sbw/horizon/item"

# Kullanıcı kararıyla hariç (kayıt 36).
EXCLUDED = {
    "ammo_perk_data_chip", "damage_perk_data_chip", "functional_perk_data_chip", "empty_perk", "reforging_table",
    "light_armament_module", "medium_armament_module", "heavy_armament_module",
}
# Tarif türü adları (eşya değil).
NOT_ITEMS = {"researching", "vehicle_assembling", "vehicle_reset", "smoke_dye"}

# Özel şablonlar: (template, max_stack_size).
TOOLS = {
    "cemented_carbide_sword": "minecraft:diamond_sword",
    "cemented_carbide_pickaxe": "minecraft:diamond_pickaxe",
    "cemented_carbide_axe": "minecraft:diamond_axe",
    "cemented_carbide_shovel": "minecraft:diamond_shovel",
    "cemented_carbide_hoe": "minecraft:diamond_hoe",
    "knife": "minecraft:iron_sword",
    "electric_baton": "minecraft:iron_sword",
    "t_baton": "minecraft:iron_sword",
    "military_shovel": "minecraft:iron_shovel",
}
ARMOR = {
    "ru_helmet_6b47": "minecraft:iron_helmet",
    "us_helmet_pasgt": "minecraft:iron_helmet",
    "ge_helmet_m_35": "minecraft:iron_helmet",
    "ru_chest_6b43": "minecraft:iron_chestplate",
    "us_chest_iotv": "minecraft:iron_chestplate",
    "handsome_goggles": "minecraft:leather_helmet",
    "thermal_imaging_goggles": "minecraft:leather_helmet",
}
HAMMERS = {"hammer", "steel_hammer", "golden_hammer", "diamond_hammer", "netherite_hammer", "cemented_carbide_hammer"}

TR_WORDS = [
    ("Blueprint Data Chip", "Plan Veri Çipi"), ("Material Pack", "Malzeme Paketi"), ("Blueprint", "Planı"),
    ("Ingot", "Külçesi"), ("Powder", "Tozu"), ("Ore", "Cevheri"), ("Block of", "Blok:"), ("Block", "Bloğu"),
    ("Raw", "Ham"), ("Steel", "Çelik"), ("Lead", "Kurşun"), ("Silver", "Gümüş"), ("Tungsten", "Tungsten"),
    ("Cemented Carbide", "Sinterlenmiş Karbür"), ("Netherite", "Netherit"), ("Iron", "Demir"), ("Copper", "Bakır"),
    ("Golden", "Altın"), ("Diamond", "Elmas"), ("Crystal", "Kristal"), ("Barrel", "Namlusu"), ("Trigger", "Tetiği"),
    ("Spring", "Yayı"), ("Action", "Mekanizması"), ("Hammer", "Çekici"), ("Plate", "Plaka"), ("Pipe", "Boru"),
    ("Battery Pack", "Batarya Paketi"), ("Battery", "Pil"), ("Motor", "Motor"), ("Propeller", "Pervane"),
    ("Wheel", "Tekerlek"), ("Track", "Palet"), ("Shell", "Mermisi"), ("Rocket", "Roketi"), ("Missile", "Füzesi"),
    ("Aerial Bomb", "Hava Bombası"), ("Helmet", "Kask"), ("Goggles", "Gözlük"), ("Small", "Küçük"),
    ("Medium", "Orta"), ("Large", "Büyük"), ("Extra", "Ekstra"), ("Head", "Başlığı"), ("Mortar", "Havan"),
    ("Research Module", "Araştırma Modülü"), ("Sword", "Kılıç"), ("Pickaxe", "Kazma"), ("Axe", "Balta"),
    ("Shovel", "Kürek"), ("Hoe", "Çapa"), ("Knife", "Bıçak"),
]


def write_json(path: pathlib.Path, obj) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def load_json(path: pathlib.Path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def referenced_items() -> set[str]:
    out: set[str] = set()

    def walk(x):
        if isinstance(x, dict):
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
        elif isinstance(x, str):
            m = re.fullmatch(r"superbwarfare:([a-z0-9_]+)", x)
            if m:
                out.add(m.group(1))

    for f in EX_RECIPES.glob("*.json"):
        try:
            walk(load_json(f))
        except json.JSONDecodeError:
            pass
    return out


def renamespace(obj):
    """`superbwarfare:` -> `sbw:` (iç içe)."""
    if isinstance(obj, dict):
        return {k: renamespace(v) for k, v in obj.items()}
    if isinstance(obj, list):
        return [renamespace(v) for v in obj]
    if isinstance(obj, str):
        return obj.replace("superbwarfare:", "sbw:")
    return obj


def copy_texture(ref: str) -> bool:
    """`superbwarfare:item/x` dokusunu (ve .mcmeta) kopyalar."""
    ns, _, path = ref.partition(":")
    if ns != "superbwarfare":
        return True
    src = EX_ASSETS / "textures" / f"{path}.png"
    if not src.exists():
        return False
    dst = ASSETS / "textures" / f"{path}.png"
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dst)
    meta = src.with_suffix(".png.mcmeta")
    if meta.exists():
        shutil.copyfile(meta, dst.with_suffix(".png.mcmeta"))
    return True


def copy_model(ref: str, seen: set[str]) -> bool:
    """`superbwarfare:item/x` modelini, ebeveynlerini ve dokularını kopyalar."""
    ns, _, path = ref.partition(":")
    if ns != "superbwarfare" or ref in seen:
        return True
    seen.add(ref)
    src = EX_ASSETS / "models" / f"{path}.json"
    if not src.exists():
        return False
    model = load_json(src)
    for tex in (model.get("textures") or {}).values():
        if isinstance(tex, str) and not tex.startswith("#") and not copy_texture(tex):
            print(f"  ! doku yok: {tex}")
    parent = model.get("parent", "")
    if parent.startswith("superbwarfare:") and not copy_model(parent, seen):
        print(f"  ! ebeveyn yok: {parent}")
    write_json(ASSETS / "models" / f"{path}.json", renamespace(model))
    return True


def item_model(item: str, seen: set[str]) -> bool:
    src = EX_ASSETS / "models/item" / f"{item}.json"
    if src.exists():
        parent = load_json(src).get("parent", "")
        if parent != "builtin/entity":
            return copy_model(f"superbwarfare:item/{item}", seen)
    # GeckoLib eşyası: bedrock geo -> 3B eşya modeli (tools/geo_to_item_model.py).
    geo = EX_ASSETS / "models/bedrock/item" / f"{item}.geo.json"
    tex = EX_ASSETS / "textures/bedrock/item" / f"{item}.png"
    if geo.exists() and tex.exists():
        dst = ASSETS / "textures/item" / f"{item}_model.png"
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(tex, dst)
        cmd = [sys.executable, str(ROOT / "tools/geo_to_item_model.py"), str(geo), str(ASSETS / "models/item" / f"{item}.json"),
               "--texture", f"sbw:item/{item}_model"]
        disp = EX_ASSETS / "models/displaysettings" / f"{item}.item.json"
        if disp.exists():
            cmd += ["--display", str(disp)]
        if subprocess.run(cmd, capture_output=True).returncode == 0:
            return True
    # builtin/entity (geckolib) ya da modelsiz: düz doku ikonu.
    for cand in (f"item/{item}", f"item/{item}_icon", f"item/armor/{item}"):
        if copy_texture(f"superbwarfare:{cand}"):
            write_json(ASSETS / "models/item" / f"{item}.json",
                       {"parent": "minecraft:item/generated", "textures": {"layer0": f"sbw:{cand}"}})
            return True
    return False


def rarity(item: str) -> str | None:
    for tier, r in (("legendary", "epic"), ("superb", "epic"), ("epic", "epic"), ("rare", "rare")):
        if item.startswith(tier):
            return r
    return "uncommon" if item.endswith("_blueprint") else None


def tr_name(en: str) -> str:
    out = en
    for a, b in TR_WORDS:
        out = re.sub(rf"\b{re.escape(a)}\b", b, out)
    return out


def main() -> None:
    have = {p.stem for p in (ASSETS / "items").glob("*.json")}
    blocks = {p.stem for p in (EX_ASSETS / "blockstates").glob("*.json")}
    wanted = sorted(referenced_items() - have - EXCLUDED - NOT_ITEMS - blocks)
    en_src = load_json(EX_ASSETS / "lang/en_us.json")
    en = load_json(ASSETS / "lang/en_us.json")
    tr = load_json(ASSETS / "lang/tr_tr.json")
    seen: set[str] = set()
    added, failed = [], []
    for item in wanted:
        if not item_model(item, seen):
            failed.append(item)
            continue
        write_json(ASSETS / "items" / f"{item}.json", {"model": {"type": "minecraft:model", "model": f"sbw:item/{item}"}})
        data: dict = {"template": "minecraft:stick"}
        if item in TOOLS:
            data = {"template": TOOLS[item]}
        elif item in ARMOR:
            data = {"template": ARMOR[item]}
        elif item in HAMMERS:
            # Orijinalde tarifte aşınan alet; Horizon kalanı sabit eşya: tarifte geri döner.
            data = {"template": "minecraft:stick", "max_stack_size": 1, "crafting_remainder": f"sbw:{item}"}
        elif item.endswith("_blueprint"):
            data["max_stack_size"] = 16
        if (r := rarity(item)) is not None:
            data["rarity"] = r
        write_json(ITEM_DATA / f"{item}.json", data)
        name = en_src.get(f"item.superbwarfare.{item}") or item.replace("_", " ").title()
        en[f"item.sbw.{item}"] = name
        tr.setdefault(f"item.sbw.{item}", tr_name(name))
        added.append(item)
    en["itemGroup.sbw.materials"] = "Superb Warfare: Materials"
    tr["itemGroup.sbw.materials"] = "Superb Warfare: Malzemeler"
    write_json(ASSETS / "lang/en_us.json", en)
    write_json(ASSETS / "lang/tr_tr.json", tr)
    tab_path = CONTENT / "data/sbw/horizon/creative_tab/materials.json"
    tab = load_json(tab_path) if tab_path.exists() else {"title": "itemGroup.sbw.materials", "icon": "sbw:steel_ingot", "items": []}
    for item in added:
        if f"sbw:{item}" not in tab["items"]:
            tab["items"].append(f"sbw:{item}")
    write_json(tab_path, tab)
    print(f"eklendi {len(added)}, modelsiz {len(failed)}: {' '.join(failed)}")


if __name__ == "__main__":
    main()
