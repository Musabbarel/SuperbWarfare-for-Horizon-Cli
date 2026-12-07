fn sbw_potion_shell_recipe(
    input: &crate::crafting::Input<'_>,
    recipe: &crate::crafting::Recipe,
) -> std::ops::ControlFlow<Option<Option<ItemStack>>> {
    use std::ops::ControlFlow::{Break, Continue};
    let crate::crafting::Recipe::Shaped { result, .. } = recipe else { return Continue(()) };
    if result.item.as_deref() != Some("sbw:potion_mortar_shell") { return Continue(()); }
    if input.width != 3 || input.height != 3 || input.count() != 5 { return Break(None); }
    for (x, y) in [(0, 1), (1, 0), (2, 1), (1, 2)] {
        if input.get(x, y).is_none_or(|s| &*s.item != "sbw:mortar_shell") { return Break(None); }
    }
    let Some(potion) = input.get(1, 1).filter(|s| &*s.item == "minecraft:lingering_potion") else {
        return Break(None);
    };
    let mut output = result.create();
    if let Some(data) = potion.data() {
        output.data_mut().potion.clone_from(&data.potion);
        output.data_mut().potion_extra.clone_from(&data.potion_extra);
    }
    Break(Some(Some(output)))
}
