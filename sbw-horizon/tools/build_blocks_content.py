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
EXCLUDED = {"reforging_table", "fumo_25"}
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
        if block == "dragon_teeth":
            # Orijinal dragon_teeth neoforge:obj + neoforge:item/default kullanır; Horizon JSON blok modeli üret.
            seen.add("superbwarfare:block/dragon_teeth")
            copy_texture("superbwarfare:block/dragon_teeth")
            write_json(ASSETS / "models/block/dragon_teeth.json", {
                "parent": "minecraft:block/block",
                "textures": {
                    "all": "sbw:block/dragon_teeth",
                    "particle": "sbw:block/dragon_teeth",
                },
                "elements": [
                    {"from": [1, 0, 1], "to": [15, 5, 15], "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}},
                    {"from": [3, 5, 3], "to": [13, 10, 13], "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up")}},
                    {"from": [5, 10, 5], "to": [11, 14, 11], "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up")}},
                    {"from": [6.5, 14, 6.5], "to": [9.5, 16, 9.5], "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up")}},
                ],
            })
        else:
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
    build_radar_block(en, tr, tab, tab_path)
    print(f"bloklar: {len(BLOCKS) + 1}")


def build_radar_block(en: dict, tr: dict, tab: dict, tab_path: pathlib.Path) -> None:
    """Özel 3 Modlu Radar İstasyonu bloğu (`sbw:radar`) ve ses varlıkları."""
    import shutil
    from PIL import Image, ImageDraw

    # 1) Envanter 2D ikonu (`textures/item/radar.png`) + FuMO25 3D blok dokusu (`textures/bedrock/block/radar.png`).
    icon_dir = ASSETS / "textures/item"
    icon_dir.mkdir(parents=True, exist_ok=True)
    radar_gui = EX_ASSETS / "textures/gui/radar.png"
    icon = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    idraw = ImageDraw.Draw(icon)
    idraw.rounded_rectangle([2, 2, 29, 29], radius=4, fill=(22, 30, 34, 255), outline=(88, 102, 110, 255), width=2)
    if radar_gui.exists():
        src = Image.open(radar_gui).convert("RGBA")
        w, h = src.size
        crop = src.crop((0, 0, min(w, h), min(w, h))).resize((24, 24), Image.Resampling.BILINEAR)
        icon.alpha_composite(crop, (4, 4))
    idraw.ellipse([5, 5, 26, 26], outline=(55, 235, 105, 255), width=2)
    idraw.ellipse([10, 10, 21, 21], outline=(40, 180, 80, 200), width=1)
    idraw.line([(16, 16), (24, 9)], fill=(120, 255, 140, 255), width=2)
    idraw.ellipse([14, 14, 17, 17], fill=(255, 90, 70, 255))
    icon.save(icon_dir / "radar.png")

    # 2) 3D Blok modeli (sabit taban `fixed`) + ayrı dönen kafa (`sbw:radar_head`, `rolling`).
    fumo_geo = load_json(EX_ASSETS / "models/bedrock/block/fumo_25.geo.json")
    fumo_tex = EX_ASSETS / "textures/bedrock/block/fumo_25.png"
    radar_tex_dst = ASSETS / "textures/bedrock/block/radar.png"
    radar_tex_dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(fumo_tex, radar_tex_dst)
    radar_head_tex_dst = ASSETS / "textures/item/radar_head.png"
    radar_head_tex_dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(fumo_tex, radar_head_tex_dst)

    def shift_y(model: dict, dy: float) -> None:
        for el in model.get("elements", []):
            el["from"][1] = round(el["from"][1] + dy, 5)
            el["to"][1] = round(el["to"][1] + dy, 5)
            if "rotation" in el and "origin" in el["rotation"]:
                el["rotation"]["origin"][1] = round(el["rotation"]["origin"][1] + dy, 5)

    base_3d, st_b = convert(fumo_geo, "sbw:bedrock/block/radar", {}, False, {"rolling"})
    head_3d, st_h = convert(fumo_geo, "sbw:item/radar_head", {}, False, {"fixed"})
    if not base_3d["elements"] or not head_3d["elements"] or st_b["out_of_bounds"] or st_h["out_of_bounds"]:
        raise ValueError(f"Geçersiz radar 3D modeli (base={st_b}, head={st_h})")
    min_y = min(min(el["from"][1], el["to"][1]) for el in base_3d["elements"])
    shift_y(base_3d, -min_y)
    shift_y(head_3d, -min_y)
    base_3d["textures"]["particle"] = "sbw:bedrock/block/radar"
    write_json(ASSETS / "models/block/radar.json", base_3d)
    write_json(ASSETS / "models/item/radar_head.json", head_3d)
    write_json(ASSETS / "items/radar_head.json", {"model": {"type": "minecraft:model", "model": "sbw:item/radar_head"}})
    write_json(CONTENT / "data/sbw/horizon/item/radar_head.json", {"template": "minecraft:stick", "max_stack_size": 1})

    write_json(ASSETS / "models/item/radar.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "sbw:item/radar"},
    })
    write_json(ASSETS / "items/radar.json", {"model": {"type": "minecraft:model", "model": "sbw:item/radar"}})
    write_json(ASSETS / "blockstates/radar.json", {
        "variants": {
            "facing=north": {"model": "sbw:block/radar"},
            "facing=east": {"model": "sbw:block/radar", "y": 90},
            "facing=south": {"model": "sbw:block/radar", "y": 180},
            "facing=west": {"model": "sbw:block/radar", "y": 270},
        }
    })
    write_json(BLOCK_DATA / "radar.json", {
        "template": "minecraft:crafting_table",
        "item": True,
        "properties": {"hardness": 4.0, "explosion_resistance": 8.0, "occludes": False},
        "state_properties": {"facing": {"type": "enum", "values": ["east", "north", "south", "west"]}},
        "default_state": {"facing": "north"},
    })
    # Eski fumo_25 girdilerini Creative sekmesinden ve dil dosyalarından temizle.
    if "sbw:fumo_25" in tab["items"]:
        tab["items"].remove("sbw:fumo_25")
    en.pop("block.sbw.fumo_25", None)
    tr.pop("block.sbw.fumo_25", None)
    write_json(LOOT / "radar.json", {
        "type": "minecraft:block",
        "pools": [{"rolls": 1.0, "entries": [{"type": "minecraft:item", "name": "sbw:radar"}]}],
        "random_sequence": "sbw:blocks/radar",
    })
    write_json(CONTENT / "data/sbw/recipe/radar.json", {
        "type": "minecraft:crafting_shaped",
        "pattern": ["IGI", "RCR", "IBI"],
        "key": {
            "I": {"item": "sbw:steel_ingot"},
            "G": {"item": "minecraft:glass_pane"},
            "R": {"item": "minecraft:redstone"},
            "C": {"item": "minecraft:compass"},
            "B": {"item": "sbw:battery"},
        },
        "result": {"id": "sbw:radar", "count": 1},
    })

    # 3) Radar sesleri.
    snd_dst = ASSETS / "sounds/radar"
    snd_dst.mkdir(parents=True, exist_ok=True)
    sounds_path = ASSETS / "sounds.json"
    sounds = load_json(sounds_path) if sounds_path.exists() else {}
    for name in ("radar_search_start", "radar_search_idle", "radar_search_end"):
        src = EX_ASSETS / f"sounds/radar/{name}.ogg"
        if src.exists():
            shutil.copy2(src, snd_dst / f"{name}.ogg")
            sounds[name] = {"sounds": [f"sbw:radar/{name}"]}
    write_json(sounds_path, sounds)

    en["block.sbw.radar"] = "Radar Station"
    tr["block.sbw.radar"] = "Radar İstasyonu"
    if "sbw:radar" not in tab["items"]:
        tab["items"].append("sbw:radar")
    write_json(ASSETS / "lang/en_us.json", en)
    write_json(ASSETS / "lang/tr_tr.json", tr)
    write_json(tab_path, tab)


if __name__ == "__main__":
    main()
