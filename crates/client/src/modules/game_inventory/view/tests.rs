use super::*;

fn path(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

#[test]
fn clicks_resolve_per_tab() {
    assert_eq!(classify(&path(&["inventoryBase", "tabs", "pets"])), Some(Click::Tab(Category::Pets)));
    let menu = path(&["inventoryBase", CONTENT, "pets", "options_container", "filter.options", "_DROPLIST_REGION"]);
    assert_eq!(classify(&menu), Some(Click::Menu(Menu::PetType)));
    let menu = path(&["inventoryBase", CONTENT, "furni", "options_container", "filter.options", "_DROPLIST_REGION"]);
    assert_eq!(classify(&menu), Some(Click::Menu(Menu::FurniMain)));
    assert_eq!(classify(&path(&[CONTENT, "bots", "grid", "bot_12"])), Some(Click::Bot(12)));
    assert_eq!(classify(&path(&[CONTENT, "pets", "preview_container", "place_button"])), Some(Click::PetPlace));
    assert_eq!(
        classify(&path(&[CONTENT, "furni", "options_container", "b", "clear_filter_button"])),
        Some(Click::ClearFilter(Category::Furni))
    );
}
