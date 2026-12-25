use std::hash::{Hash, Hasher};

use ahash::AHasher;
use render::{Blend, ComposeKind, Quad, TexRect};

use crate::engine::compose::{Compositions, ImageKey};

fn key(base: TexRect, mask: TexRect, color: u32) -> ImageKey {
    let mut hasher = AHasher::default();
    ("bubble", base, mask, color).hash(&mut hasher);
    ImageKey(hasher.finish())
}

pub fn tinted(compositions: &mut Compositions, base: TexRect, mask: TexRect, color: u32) -> Option<TexRect> {
    let key = key(base, mask, color);
    let quads = [Quad::sprite(base, 0.0, 0.0, false), Quad::sprite(mask, 0.0, 0.0, false).tint(color, 255).blend(Blend::Darken)];
    compositions.request_image(key, (base.w.into(), base.h.into()), ComposeKind::Image, &quads);
    compositions.drawn_image(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: u16 = 3;

    #[test]
    fn the_colour_darkens_the_background_only_where_its_mask_is() {
        let Some(mut renderer) = render::headless() else { return };
        let base =
            renderer.upload(WIDTH.into(), 1, &[255, 255, 255, 255, 200, 200, 200, 255, 0, 0, 0, 0]).expect("room for the background");
        let mask = renderer.upload(1, 1, &[255; 4]).expect("room for the mask");
        let mut compositions = Compositions::default();
        assert_eq!(tinted(&mut compositions, base.rect, mask.rect, 0x40_80_C0), None, "nothing is painted in the first frame");
        compositions.bake(&mut renderer, &mut render::DrawList::default());
        let image = tinted(&mut compositions, base.rect, mask.rect, 0x40_80_C0).expect("the image was painted");
        let mut list = render::DrawList::default();
        list.push(Quad::sprite(image, 0.0, 0.0, false));
        let shown = renderer.render_to_rgba((WIDTH.into(), 1), 1, &list);
        let rgb: Vec<&[u8]> = shown.chunks(4).map(|pixel| &pixel[..3]).collect();
        assert_eq!(rgb, [&[0x40, 0x80, 0xC0][..], &[200; 3], &[0; 3]]);
    }
}
