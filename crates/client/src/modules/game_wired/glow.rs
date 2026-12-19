use std::hash::{Hash, Hasher};

use render::{ComposeKind, OuterGlow, Quad};

use super::layout::IconGlow;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::compose::{Compositions, ImageKey};

const PADDING: i32 = 10;
const ALPHA: f64 = 0.7;
const BLUR: f64 = 10.0;
const STRENGTH: f64 = 3.5;

pub fn bitmaps(glows: &[IconGlow], ui: &UiContent, assets: &mut AssetStore, compositions: &mut Compositions) -> Vec<(String, Vec<Quad>)> {
    glows
        .iter()
        .filter_map(|g| {
            let tex = assets.image(&g.asset, || ui.url(&g.asset))?;
            let mut h = ahash::AHasher::default();
            (g.asset.as_str(), g.color).hash(&mut h);
            let size = (u32::from(tex.w) + 2 * PADDING as u32, u32::from(tex.h) + 2 * PADDING as u32);
            let kind = ComposeKind::Glow {
                first: OuterGlow { color: g.color, alpha: ALPHA, blur_x: BLUR, blur_y: BLUR, strength: STRENGTH },
                second: None,
            };
            let source = Quad::sprite(tex, PADDING as f32, PADDING as f32, false);
            let halo = compositions.request_image(ImageKey(h.finish()), size, kind, &[source]);
            let quads = vec![Quad::sprite(halo, -PADDING as f32, -PADDING as f32, false), Quad::sprite(tex, 0.0, 0.0, false)];
            Some((g.name.clone(), quads))
        })
        .collect()
}
