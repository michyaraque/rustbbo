use assets::gamedata::Furnidata;
use proto::messages::{GotMysteryBoxPrize, ProductKind};
use ui::layout::Node;
use ui::window::Window;

use crate::modules::game_furni::picture::Picture;
use crate::windows::modal;

pub const IMAGE: &str = "reward_image";
const CONTAINER: &str = "bitmap_container";

pub fn picture(prize: &GotMysteryBoxPrize, furnidata: &Furnidata) -> Picture {
    let furni = match prize.kind {
        ProductKind::Floor => furnidata.floor(prize.class_id),
        ProductKind::Wall => furnidata.wall(prize.class_id),
        ProductKind::Effect => return Picture::Asset(format!("fx_icon_{}_png", prize.class_id).into()),
        ProductKind::Club => return Picture::Asset("icon_hc".into()),
        _ => None,
    };
    furni.map_or(Picture::Nothing, |furni| Picture::Furni(furni.classname.to_string()))
}

pub fn build(layout: &Node) -> Window {
    modal::window(layout.clone())
}

pub fn fit_image(window: &mut Window, (width, height): (i32, i32)) {
    let Some(container) = window.node_mut(CONTAINER) else { return };
    let (min_width, min_height) = (container.width_limits.0, container.height_limits.0);
    container.resize(width.max(min_width) + 1, height.max(min_height));
    container.resize_child(IMAGE, width, height);
    window.arrange();
}

pub fn closes(path: &[String]) -> bool {
    path.iter().any(|name| name == "header_button_close" || name == "close_button")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prizes_show_the_furni_or_their_icon() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":5,"classname":"lamp*2"}]},"wallitemtypes":{"furnitype":[{"id":6,"classname":"mirror"}]}}"#,
        )
        .unwrap();
        let shown = |kind, class_id| picture(&GotMysteryBoxPrize { kind, class_id }, &furnidata);
        assert_eq!(shown(ProductKind::Floor, 5), Picture::Furni("lamp*2".into()));
        assert_eq!(shown(ProductKind::Wall, 6), Picture::Furni("mirror".into()));
        assert_eq!(shown(ProductKind::Effect, 9), Picture::Asset("fx_icon_9_png".into()));
        assert_eq!(shown(ProductKind::Club, 0), Picture::Asset("icon_hc".into()));
        assert_eq!(shown(ProductKind::Pet, 5), Picture::Nothing);
    }
}
