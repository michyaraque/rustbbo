use render::Quad;
use ui::layout::Node;

use crate::content::UiContent;
use crate::engine::assets::AssetStore;

const GLYPHS: &str = "unique_item_label_number_glyphs";
const GLYPH_HEIGHT: u16 = 5;
const REGIONS: [(u16, u16); 10] = [(1, 5), (6, 3), (9, 5), (14, 5), (19, 5), (24, 5), (29, 5), (34, 5), (39, 5), (44, 5)];
pub const GRID_NUMBER_WIDTH: i32 = 24;
const MAX_NUMBER: i32 = 999_999;
const CHEST_NUMBER: &str = "chest_plaque_number_bitmap";
const CHEST_PLAQUE: &str = "chest_plaque_bitmap";
const LIMITED_NUMBER: &str = "unique_item_overlay_plaque_number_bitmap";
const LIMITED_BACKGROUND: &str = "unique_item_overlay_plaque_background_bitmap";
const LIMITED_PLAQUE: &str = "unique_item_label_plaque_metal";

fn digits(number: i32) -> impl Iterator<Item = usize> {
    let shown = if (0..=MAX_NUMBER).contains(&number) { number.to_string() } else { String::new() };
    shown.into_bytes().into_iter().map(|b| usize::from(b - b'0'))
}

fn start(number: i32, width: i32) -> i32 {
    let total: i32 = digits(number).map(|d| i32::from(REGIONS[d].1)).sum();
    (width - (total - 1)) / 2
}

pub fn number_quads(ui: &UiContent, assets: &mut AssetStore, number: i32, width: i32, out: &mut Vec<Quad>) {
    let Some(sheet) = assets.image(GLYPHS, || ui.url(GLYPHS)) else { return };
    let mut x = start(number, width);
    for (at, w) in digits(number).map(|d| REGIONS[d]) {
        if let Some(tex) = sheet.sub(at, 0, w, GLYPH_HEIGHT) {
            out.push(Quad::sprite(tex, x as f32, 0.0, false));
        }
        x += i32::from(w);
    }
}

fn overlay(slot: &mut Node, layout: &Node, number_node: &str, number_slot: &str) {
    let mut root = layout.clone();
    if let Some(number) = root.find_mut(number_node) {
        number.kind = "bitmap".into();
        number.name = number_slot.into();
    }
    slot.children = vec![root];
    slot.visible = true;
}

pub fn chest(slot: &mut Node, layout: &Node, color: &str, number_slot: &str) {
    overlay(slot, layout, CHEST_NUMBER, number_slot);
    if let Some(plaque) = slot.find_mut(CHEST_PLAQUE) {
        plaque.vars.insert("asset_uri".into(), format!("chest_overlay_{color}_plaque").into());
    }
}

pub fn limited(slot: &mut Node, layout: &Node, number_slot: &str) {
    overlay(slot, layout, LIMITED_NUMBER, number_slot);
    if let Some(background) = slot.find_mut(LIMITED_BACKGROUND) {
        background.kind = "static_bitmap".into();
        background.vars.insert("asset_uri".into(), LIMITED_PLAQUE.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_centred_without_leading_zeros() {
        assert_eq!(digits(105).collect::<Vec<_>>(), [1, 0, 5]);
        assert_eq!(digits(0).collect::<Vec<_>>(), [0]);
        assert_eq!(digits(1_000_000).count(), 0);
        assert_eq!(start(105, 24), 6);
    }
}
