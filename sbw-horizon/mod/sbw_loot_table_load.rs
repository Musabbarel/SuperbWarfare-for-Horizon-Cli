// sbw: horizon_world::loot::native_loot_table_load HEAD (hook = "loot_table_load", version 1).
// Vanilla zindan, maden, kale, tapınak, karakol ve köy demirci sandıklarına SBW ganimet havuzu ekler.
fn sbw_loot_table_load(id: &str, table: &mut serde_json::Value) {
    let tier = match id {
        "minecraft:chests/simple_dungeon"
        | "minecraft:chests/abandoned_mineshaft"
        | "minecraft:chests/village/village_weaponsmith" => 1,
        "minecraft:chests/desert_pyramid"
        | "minecraft:chests/jungle_temple"
        | "minecraft:chests/pillager_outpost"
        | "minecraft:chests/stronghold_corridor"
        | "minecraft:chests/stronghold_crossing" => 2,
        "minecraft:chests/bastion_treasure"
        | "minecraft:chests/ancient_city"
        | "minecraft:chests/end_city_treasure" => 3,
        _ => return,
    };
    let Some(pools) = table.get_mut("pools").and_then(|v| v.as_array_mut()) else {
        return;
    };
    let pool = match tier {
        1 => serde_json::json!({
            "rolls": 1,
            "entries": [
                { "type": "minecraft:empty", "weight": 45 },
                { "type": "minecraft:item", "name": "sbw:common_material_pack", "weight": 18 },
                { "type": "minecraft:item", "name": "sbw:handgun_ammo", "weight": 12, "functions": [{ "function": "minecraft:set_count", "count": { "min": 8, "max": 24 } }] },
                { "type": "minecraft:item", "name": "sbw:rifle_ammo", "weight": 10, "functions": [{ "function": "minecraft:set_count", "count": { "min": 8, "max": 20 } }] },
                { "type": "minecraft:item", "name": "sbw:glock_17_blueprint", "weight": 6 },
                { "type": "minecraft:item", "name": "sbw:ak_47_blueprint", "weight": 5 },
                { "type": "minecraft:item", "name": "sbw:small_container", "weight": 4 }
            ]
        }),
        2 => serde_json::json!({
            "rolls": 1,
            "entries": [
                { "type": "minecraft:empty", "weight": 35 },
                { "type": "minecraft:item", "name": "sbw:rare_material_pack", "weight": 16 },
                { "type": "minecraft:item", "name": "sbw:sniper_ammo", "weight": 12, "functions": [{ "function": "minecraft:set_count", "count": { "min": 6, "max": 16 } }] },
                { "type": "minecraft:item", "name": "sbw:m_4_blueprint", "weight": 8 },
                { "type": "minecraft:item", "name": "sbw:rpg_blueprint", "weight": 6 },
                { "type": "minecraft:item", "name": "sbw:svd_blueprint", "weight": 5 },
                { "type": "minecraft:item", "name": "sbw:small_container", "weight": 10 },
                { "type": "minecraft:item", "name": "sbw:lucky_container", "weight": 8 }
            ]
        }),
        _ => serde_json::json!({
            "rolls": 1,
            "entries": [
                { "type": "minecraft:empty", "weight": 25 },
                { "type": "minecraft:item", "name": "sbw:epic_material_pack", "weight": 18 },
                { "type": "minecraft:item", "name": "sbw:heavy_ammo", "weight": 12, "functions": [{ "function": "minecraft:set_count", "count": { "min": 4, "max": 12 } }] },
                { "type": "minecraft:item", "name": "sbw:javelin_blueprint", "weight": 8 },
                { "type": "minecraft:item", "name": "sbw:minigun_blueprint", "weight": 8 },
                { "type": "minecraft:item", "name": "sbw:lucky_container", "weight": 15 },
                { "type": "minecraft:item", "name": "sbw:container", "weight": 14 }
            ]
        }),
    };
    pools.push(pool);
}
