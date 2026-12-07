#!/usr/bin/env python3
"""Orijinal modun vanilla istasyon tariflerini Horizon eşya biçimine çevirir."""
import json
import zipfile

from build_materials_content import CONTENT, EX, EXCLUDED, EX_RECIPES, ROOT, load_json, renamespace, write_json

OUT = CONTENT / "data/sbw/recipe"
COLORS = "white orange magenta light_blue yellow lime pink gray light_gray cyan purple blue brown green red black".split()
COMMON = {
    "dusts/redstone": "redstone", "gems/amethyst": "amethyst_shard", "gems/lapis": "lapis_lazuli",
    "ores/netherite_scrap": "ancient_debris", "sands": ["sand", "red_sand"],
    "glass_blocks": ["glass", "tinted_glass", *(c + "_stained_glass" for c in COLORS)],
    "glass_panes": ["glass_pane", *(c + "_stained_glass_pane" for c in COLORS)],
    "dyes": [c + "_dye" for c in COLORS],
}


def vanilla_members(tag):
    if tag in COMMON:
        names = COMMON[tag]
    else:
        group, name = tag.split("/")
        suffix = {"gems": "", "ingots": "_ingot", "nuggets": "_nugget",
                  "storage_blocks": "_block", "dyes": "_dye"}[group]
        names = name + suffix
    return ["minecraft:" + n for n in ([names] if isinstance(names, str) else names)]


def main():
    recipes = {}
    stations = []
    with zipfile.ZipFile(next(ROOT.parent.glob("superbwarfare-*.jar"))) as jar:
        def copy_tag(tag):
            ns, name = tag.split(":")
            if ns == "minecraft":
                return
            path = f"data/{ns}/tags/item/{name}.json"
            if ns == "superbwarfare":
                data = load_json(EX / path)
            elif path in jar.namelist():
                data = json.loads(jar.read(path))
            else:
                data = {"values": vanilla_members(name)}
            for value in data["values"]:
                if isinstance(value, str) and value.startswith("#"):
                    copy_tag(value[1:])
            out = (f"data/sbw/tags/item/common/{name}.json" if ns == "c"
                   else path.replace("superbwarfare/", "sbw/"))
            write_json(CONTENT / out, renamespace(data))

        def ingredient(value):
            if isinstance(value, list):
                return [ingredient(v) for v in value]
            if "item" in value:
                return renamespace(value["item"])
            copy_tag(value["tag"])
            return "#" + renamespace(value["tag"]).replace("c:", "sbw:common/", 1) if value["tag"].startswith("c:") else "#" + renamespace(value["tag"])

        for file in sorted(EX_RECIPES.glob("*.json")):
            data = load_json(file)
            raw = json.dumps(data)
            if any(f'superbwarfare:{name}"' in raw for name in EXCLUDED) or "superbwarfare:perk/" in raw:
                continue
            if data["type"] in ("superbwarfare:researching", "superbwarfare:vehicle_assembling"):
                research = data["type"].endswith("researching")
                inputs = []
                if research:
                    inputs = [(ingredient(data[k]), 1) for k in ("input", "base", "addition", "special") if k in data]
                else:
                    for spec in data["inputs"]:
                        parts = spec.split()
                        token = parts[-1]
                        if token.startswith("#"):
                            copy_tag(token[1:])
                        inputs.append((renamespace(token).replace("#c:", "#sbw:common/"), int(parts[0]) if len(parts) == 2 else 1))
                result = data["result"]
                def outputs(result):
                    if "tag" not in result:
                        return [renamespace(result.get("item") or result["entity"])]
                    tag = result["tag"].split(":")[1]
                    values = load_json(EX / f"data/superbwarfare/tags/item/{tag}.json")["values"]
                    return [item for v in values for item in outputs({"tag": v[1:]} if v.startswith("#") else {"item": v})]
                choices = list(dict.fromkeys(outputs(result)))
                for group in ([[item] for item in choices] if data.get("selectable") else [choices]):
                    stations.append({"research": research, "inputs": inputs, "outputs": group,
                                     "count": result.get("count", 1), "ticks": data.get("time", 200 if research else 0)})
                continue
            if data["type"] == "superbwarfare:potion_mortar_shell":
                recipes[file.name] = {"type": "minecraft:crafting_shaped", "pattern": [" M ", "MPM", " M "],
                                      "key": {"M": "sbw:mortar_shell", "P": "minecraft:lingering_potion"},
                                      "result": {"id": "sbw:potion_mortar_shell", "count": 4}}
                continue
            if data["type"] == "superbwarfare:smoke_dye":
                for target in ("m18_smoke_grenade", "mortar_shell_smoke"):
                    recipes[f"smoke_dye_{target}.json"] = {"type": "minecraft:crafting_dye",
                        "target": "sbw:" + target, "dye": "#sbw:common/dyes", "result": {"id": "sbw:" + target}}
                copy_tag("c:dyes")
                continue
            if data["type"] == "superbwarfare:vehicle_reset":
                # Portta paketlenmiş araç zaten araç türüne özgü eşya kimliğini taşır.
                from build_vehicle_content import VEHICLES
                for vehicle in VEHICLES.keys() - {"vehicle_assembling_table"}:
                    recipes[f"vehicle_reset_{vehicle}.json"] = {"type": "minecraft:crafting_shapeless",
                        "ingredients": ["sbw:vehicle_reset_kit", "sbw:" + vehicle], "result": {"id": "sbw:" + vehicle}}
                continue
            if not data["type"].startswith("minecraft:"):
                continue
            if "key" in data:
                data["key"] = {k: ingredient(v) for k, v in data["key"].items()}
            for key in ("ingredients", "ingredient", "base", "template", "addition"):
                if key in data:
                    data[key] = ingredient(data[key])
            recipes[file.name] = renamespace(data)
    write_json(ROOT / "mod/api/data/station_recipes.json", stations)
    for name, data in recipes.items():
        write_json(OUT / name, data)
    print(f"{len(recipes)} vanilla istasyon tarifi")


if __name__ == "__main__":
    main()
