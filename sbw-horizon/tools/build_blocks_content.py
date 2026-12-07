#!/usr/bin/env python3
"""Kayıt 36 T2: orijinal modun blokları (cevherler, metal/ham bloklar, engeller, istasyonlar).

Orijinalden blockstate, blok/eşya modeli, doku, loot tablosu ve İngilizce adı alır; `mod/content/` altına yazar:
  data/sbw/horizon/block/<id>.json (vanilla şablon + farklar + durum özellikleri), assets/sbw/blockstates/<id>.json,
  assets/sbw/models/..., assets/sbw/items/<id>.json, data/sbw/loot_table/blocks/<id>.json, dil, Creative sekmesi.
İşlevler (şarj, konteyner, mancınık...) mod kodunda (T5/T6). Hariç: reforging_table (perk, kayıt 36).
"""

import json
import pathlib

from build_materials_content import (ASSETS, CONTENT, EX_ASSETS, copy_model, copy_texture, load_json, renamespace, tr_name,
                                     write_json)

from geo_to_item_model import convert

EX_LOOT = pathlib.Path(EX_ASSETS).parents[1] / "data/superbwarfare/loot_table/blocks"
BLOCK_DATA = CONTENT / "data/sbw/horizon/block"
LOOT = CONTENT / "data/sbw/loot_table/blocks"
EXCLUDED = {"reforging_table"}
# Şablonun kendi durum özellikleri: yeniden tanımlanmaz (Horizon şablon x bildirilen durumları kurar).
TEMPLATE_PROPS = {"minecraft:furnace": {"facing", "lit"}, "minecraft:dispenser": {"facing", "triggered"}, "minecraft:hopper": {"facing", "enabled"}}

FULL = [[0, 0, 0, 16, 16, 16]]
# id -> (şablon, özellikler, şekil kutuları (piksel) ya da None = şablonunki).
BLOCKS = {
    "galena_ore": ("minecraft:iron_ore", {}, None),
    "scheelite_ore": ("minecraft:iron_ore", {}, None),
    "silver_ore": ("minecraft:iron_ore", {}, None),
    "deepslate_galena_ore": ("minecraft:deepslate_iron_ore", {}, None),
    "deepslate_scheelite_ore": ("minecraft:deepslate_iron_ore", {}, None),
    "deepslate_silver_ore": ("minecraft:deepslate_iron_ore", {}, None),
    "raw_galena_block": ("minecraft:raw_iron_block", {}, None),
    "raw_scheelite_block": ("minecraft:raw_iron_block", {}, None),
    "raw_silver_block": ("minecraft:raw_iron_block", {}, None),
    "lead_block": ("minecraft:iron_block", {}, None),
    "silver_block": ("minecraft:iron_block", {}, None),
    "steel_block": ("minecraft:iron_block", {"hardness": 6.0, "explosion_resistance": 8.0}, None),
    "tungsten_block": ("minecraft:iron_block", {"hardness": 7.0, "explosion_resistance": 10.0}, None),
    "cemented_carbide_block": ("minecraft:iron_block", {"hardness": 8.0, "explosion_resistance": 12.0}, None),
    "sandbag": ("minecraft:white_wool", {"hardness": 1.5, "explosion_resistance": 12.0, "sounds": "minecraft:sand"}, None),
    "dragon_teeth": ("minecraft:stone", {"hardness": 10.0, "explosion_resistance": 20.0, "occludes": False}, None),
    "barbed_wire": ("minecraft:cobweb", {"hardness": 3.0, "sounds": "minecraft:iron_bars"}, None),
    "jump_pad": ("minecraft:stone", {"hardness": 2.0, "occludes": False}, [[0, 0, 0, 16, 3, 16]]),
    "fumo_25": ("minecraft:white_wool", {"hardness": 0.5, "occludes": False}, [[4, 0, 4, 12, 12, 12]]),
    "charging_station": ("minecraft:furnace", {"hardness": 3.0, "occludes": False}, None),
    "creative_charging_station": ("minecraft:furnace", {"hardness": -1.0, "explosion_resistance": 3600000.0}, None),
    "container": ("minecraft:iron_block", {"hardness": 3.0, "occludes": False}, None),
    "small_container": ("minecraft:iron_block", {"hardness": 3.0, "occludes": False}, None),
    "lucky_container": ("minecraft:iron_block", {"hardness": 3.0, "occludes": False}, None),
    "vehicle_deployer": ("minecraft:dispenser", {"hardness": 3.5}, None),
    "aircraft_catapult": ("minecraft:iron_block", {"hardness": 5.0, "occludes": False}, [[0, 0, 0, 16, 4, 16]]),
    "catapult_controller": ("minecraft:iron_block", {"hardness": 3.0}, None),
    "superb_item_interface": ("minecraft:hopper", {"hardness": 3.0}, None),
    "creative_superb_item_interface": ("minecraft:hopper", {"hardness": -1.0, "explosion_resistance": 3600000.0}, None),
    "biogas_generator": ("minecraft:iron_block", {"hardness": 3.5, "occludes": False}, None),
    "blueprint_research_table": ("minecraft:crafting_table", {"hardness": 2.5, "occludes": False}, None),
    "vehicle_assembling_table": ("minecraft:crafting_table", {"hardness": 3.0, "occludes": False}, None),
}


def state_space(blockstate: dict) -> tuple[dict, dict]:
    """Blockstate anahtarlarından durum özellikleri ve varsayılan durum."""
    values: dict[str, list[str]] = {}
    keys = list(blockstate.get("variants", {}).keys())
    for key in keys:
        for part in filter(None, key.split(",")):
            k, _, v = part.partition("=")
            values.setdefault(k, [])
            if v not in values[k]:
                values[k].append(v)
    props, default = {}, {}
    for k, vs in values.items():
        if set(vs) == {"false", "true"}:
            props[k] = {"type": "boolean"}
            default[k] = "false"
        else:
            vs = sorted(vs, key=lambda v: (not v.isdigit(), int(v) if v.isdigit() else 0, v))
            props[k] = {"type": "enum", "values": vs}
            default[k] = "north" if k == "facing" and "north" in vs else vs[0]
    return props, default


def models_in(blockstate: dict) -> set[str]:
    out: set[str] = set()

    def walk(x):
        if isinstance(x, dict):
            if isinstance(x.get("model"), str):
                out.add(x["model"])
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)

    walk(blockstate)
    return out


def main() -> None:
    en_src = load_json(EX_ASSETS / "lang/en_us.json")
    en = load_json(ASSETS / "lang/en_us.json")
    tr = load_json(ASSETS / "lang/tr_tr.json")
    seen: set[str] = set()
    tab_path = CONTENT / "data/sbw/horizon/creative_tab/materials.json"
    tab = load_json(tab_path)
    for block, (template, properties, shape) in BLOCKS.items():
        bs = load_json(EX_ASSETS / "blockstates" / f"{block}.json")
        for model in models_in(bs):
            if not copy_model(model, seen):
                print(f"  ! model yok: {model}")
        write_json(ASSETS / "blockstates" / f"{block}.json", renamespace(bs))
        item_ref = f"superbwarfare:item/{block}"
        if not copy_model(item_ref, seen):
            item_ref = f"superbwarfare:block/{block}"
        write_json(ASSETS / "items" / f"{block}.json",
                   {"model": {"type": "minecraft:model", "model": item_ref.replace("superbwarfare:", "sbw:")}})
        geo = EX_ASSETS / f"models/bedrock/block/{block}.geo.json"
        if geo.exists():
            tex = f"bedrock/block/{block}"
            if not copy_texture(f"superbwarfare:{tex}"):
                raise FileNotFoundError(tex)
            item_path = ASSETS / f"models/item/{block}.json"
            display = load_json(item_path).get("display", {})
            model, stats = convert(load_json(geo), f"sbw:{tex}", display, False, set())
            if not model["elements"] or stats["out_of_bounds"]:
                raise ValueError(f"Geçersiz blok modeli: {block}")
            write_json(item_path, model)
        props, default = state_space(bs)
        own = TEMPLATE_PROPS.get(template, set())
        props = {k: v for k, v in props.items() if k not in own}
        default = {k: v for k, v in default.items() if k not in own}
        data: dict = {"template": template, "item": True}
        if properties:
            data["properties"] = properties
        if props:
            data["state_properties"] = props
            data["default_state"] = default
        if shape is not None:
            boxes = [[v / 16.0 for v in box] for box in shape]
            data["shapes"] = {"default": boxes}
            data["collision_shapes"] = {"default": boxes}
        write_json(BLOCK_DATA / f"{block}.json", data)
        loot = EX_LOOT / f"{block}.json"
        if loot.exists():
            write_json(LOOT / f"{block}.json", renamespace(load_json(loot)))
        name = en_src.get(f"block.superbwarfare.{block}") or block.replace("_", " ").title()
        en[f"block.sbw.{block}"] = name
        tr.setdefault(f"block.sbw.{block}", tr_name(name))
        if f"sbw:{block}" not in tab["items"]:
            tab["items"].append(f"sbw:{block}")
    source = EX_LOOT.parents[1]
    for ore in sorted(source.glob("worldgen/configured_feature/*_ore.json")):
        for directory in ("worldgen/configured_feature", "worldgen/placed_feature", "neoforge/biome_modifier"):
            name = ore.stem + ("_biome_modifier" if directory.startswith("neoforge") else "") + ".json"
            data = renamespace(load_json(source / directory / name))
            if data.get("biomes") == "#c:is_overworld":
                data["biomes"] = "#minecraft:is_overworld"
            write_json(CONTENT / "data/sbw" / directory / name, data)
    write_json(ASSETS / "lang/en_us.json", en)
    write_json(ASSETS / "lang/tr_tr.json", tr)
    write_json(tab_path, tab)
    print(f"bloklar: {len(BLOCKS)}")


if __name__ == "__main__":
    main()
