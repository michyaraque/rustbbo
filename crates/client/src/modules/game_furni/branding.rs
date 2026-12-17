use render::TexRect;
use room::furni::FurniVisualization;

use crate::engine::assets::AssetStore;

pub fn branded_image(assets: &mut AssetStore, visual: &mut FurniVisualization) -> Option<TexRect> {
    let (full, image) = {
        let branding = visual.branding()?;
        let url = branding.url()?;
        assets.request_image(url, || Some(url.to_string()));
        let full = assets.peek_image(url);
        let image = if visual.branding_half() {
            let key = branding.half_key();
            assets.request_half_image(key, || Some(url.to_string()));
            assets.peek_image(key)
        } else {
            full
        };
        (full, image)
    };
    visual.set_branding_image(full.map(|t| (t.w as u32, t.h as u32)));
    image
}
