use assets::image::decode_png_premultiplied;

use crate::engine::assets::{AssetStore, Decoded};

pub const PLUGINS_ICON: &str = "plugins_icon";
pub const FLOOR_EDITOR_ICON: &str = "floor_editor_icon";
pub const PLUGINS_BUTTON_ICON: &str = "plugins_button_icon";

const PICTURES: [(&str, &[u8]); 3] = [
    (PLUGINS_ICON, include_bytes!("../../branding/plugins.png")),
    (FLOOR_EDITOR_ICON, include_bytes!("../../branding/floor_editor.png")),
    (PLUGINS_BUTTON_ICON, include_bytes!("../../branding/plugins_button.png")),
];

pub fn adopt_pictures(assets: &mut AssetStore) {
    for (name, png) in PICTURES {
        match decode_png_premultiplied(png) {
            Ok(image) => assets.keep(name, Decoded::Image(image)),
            Err(e) => log::warn!("the picture {name} is not valid: {e}"),
        }
    }
}
