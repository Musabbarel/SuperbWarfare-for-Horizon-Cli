#!/usr/bin/env python3
"""Yerel SBW arşivinden Horizon için silahsız Sodayo pikap içeriğini üretir."""

import json
from pathlib import Path
import shutil

from geo_to_item_model import convert_parts

ROOT = Path(__file__).resolve().parents[1]
EXTRACTED = ROOT / "extracted/assets/superbwarfare"
CONTENT = ROOT / "mod/content"
ASSETS = CONTENT / "assets/sbw"
DATA = CONTENT / "data/sbw/horizon"
VEHICLES = {
    "sodayo_pick_up": ("Sodayo TenEven9 Pickup", "Sodayo TenEven9 Pikap"),
    "sodayo_pick_up_hmg": ("Sodayo Pickup (Heavy MG)", "Sodayo Pikap (Ağır Makineli)"),
    "sodayo_pick_up_rocket": ("Sodayo Pickup (Rocket Launcher)", "Sodayo Pikap (Roketatar)"),
    "sodayo_pick_up_tow": ("Sodayo Pickup (TOW)", "Sodayo Pikap (TOW)"),
}
# Silahlı alt modeller aynı motor sesini paylaşır. Taret ateş sesleri: TOW (bmp_2 füze) ve roket (type63).
ENGINE_SOUND = "sodayo_pick_up_engine"
SOUND_EVENTS = [ENGINE_SOUND, "bmp_2_missile_fire_3p", "medium_rocket_fire"]
# Hareketli parçalar: kemik -> parça. Pikapların hepsinde aynı kemikler var.
PARTS = {
    "wheelL0Turn": "wheel_fl", "wheelR0Turn": "wheel_fr",
    "wheelL1": "wheel_rl", "wheelR1": "wheel_rr",
    "move_control": "steer",
    # Taret ve namlu (yalniz silahli pikaplarda var; yoksa pivot basilmaz). Namlu taretin cocugu.
    "turret": "turret", "barrel": "barrel",
}
# Araç sekmesinde araçlardan sonra gelen diğer eşyalar (görev B).
EXTRA_TAB_ITEMS = ["sbw:jerry_can", "sbw:jerry_can_empty"]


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


def build(VEHICLE):
    ITEM = f"sbw:{VEHICLE}"
    geometry = read_json(EXTRACTED / f"models/bedrock/vehicle/{VEHICLE}.geo.json")
    # Modeldeki örnek yolcu iskeleti gerçek oyuncuyla çakışmasın.
    model, parts, pivots, stats = convert_parts(geometry, f"sbw:item/{VEHICLE}_model", {"senpai"}, PARTS)
    if not stats["elements"] or stats["out_of_bounds"]:
        raise ValueError(f"{VEHICLE}: geçersiz Horizon model geometrisi")
    write_json(ASSETS / f"models/item/{VEHICLE}_3d.json", model, compact=True)
    for part, part_model in parts.items():
        name = f"{VEHICLE}_{part}"
        write_json(ASSETS / f"models/item/{name}.json", part_model, compact=True)
        write_json(ASSETS / f"items/{name}.json", {"model": item_model(name)})
        write_json(DATA / f"item/{name}.json", {"template": "minecraft:stick", "max_stack_size": 1})
    print(f"{VEHICLE} pivotlar (model px): {pivots}")
    copy_asset(f"textures/bedrock/vehicle/{VEHICLE}.png", ASSETS / f"textures/item/{VEHICLE}_model.png")

    write_json(ASSETS / f"models/item/{VEHICLE}.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": f"sbw:item/{VEHICLE}"},
    })
    copy_asset(f"textures/vehicle_icon/container/{VEHICLE}.png", ASSETS / f"textures/item/{VEHICLE}.png")
    write_json(ASSETS / f"items/{VEHICLE}.json", {
        "model": {
            "type": "minecraft:select",
            "property": "minecraft:display_context",
            "cases": [{"when": "none", "model": item_model(f"{VEHICLE}_3d")}],
            "fallback": item_model(VEHICLE),
        },
    })
    write_json(DATA / f"item/{VEHICLE}.json", {"template": "minecraft:stick", "max_stack_size": 1})
    write_json(DATA / f"entity_type/{VEHICLE}.json", {
        "template": "minecraft:wandering_trader",
        "attributes": {"minecraft:max_health": 175.0},
    })

    for locale, name in zip(("en_us", "tr_tr"), VEHICLES[VEHICLE]):
        add_entries(ASSETS / f"lang/{locale}.json", {
            f"item.sbw.{VEHICLE}": name,
            f"entity.sbw.{VEHICLE}": name,
        })
    print(f"{ITEM} · {stats['elements']} parça · dünya ölçeği: {1 / stats['auto_scale']:.5f}")


def main():
    for vehicle in VEHICLES:
        build(vehicle)
    write_json(DATA / "creative_tab/vehicles.json", {
        "title": "itemGroup.sbw.vehicles",
        "icon": "sbw:sodayo_pick_up",
        "items": [f"sbw:{vehicle}" for vehicle in VEHICLES] + EXTRA_TAB_ITEMS,
    })
    sounds = read_json(EXTRACTED / "sounds.json")
    for event in SOUND_EVENTS:
        sound = sounds[event]
        for clip in sound["sounds"]:
            relative = clip["name"].split(":", 1)[1]
            clip["name"] = f"sbw:{relative}"
            copy_asset(f"sounds/{relative}.ogg", ASSETS / f"sounds/{relative}.ogg")
        add_entries(ASSETS / "sounds.json", {event: sound})
    for locale, tab in (("en_us", "Superb Warfare: Vehicles"), ("tr_tr", "Superb Warfare: Araçlar")):
        add_entries(ASSETS / f"lang/{locale}.json", {"itemGroup.sbw.vehicles": tab})


if __name__ == "__main__":
    main()
