use assets::image::{Rgba, decode_png_premultiplied};
use plugin_host::picture_size;

use crate::additions::PLUGINS_ICON;
use crate::engine::assets::{AssetStore, Decoded};

const SIDE: u32 = 40;

/// The pictures of the plugins that are loaded, by the name of their plugin.
#[derive(Debug, Default)]
pub struct Icons {
    kept: Vec<Icon>,
}

#[derive(Debug)]
struct Icon {
    id: String,
    asset: Option<String>,
}

/// Makes a small picture as large as fits, with whole pixels.
fn enlarged(image: &Rgba) -> Option<Rgba> {
    let times = (SIDE / image.width.max(image.height).max(1)) as usize;
    if times == 0 || image.width == 0 || image.height == 0 {
        return None;
    }
    let mut pixels = Vec::with_capacity(image.pixels.len() * times * times);
    for line in image.pixels.chunks_exact(image.width as usize * 4) {
        let wide: Vec<u8> = line.as_chunks::<4>().0.iter().flat_map(|pixel| pixel.repeat(times)).collect();
        for _ in 0..times {
            pixels.extend_from_slice(&wide);
        }
    }
    Some(Rgba { width: image.width * times as u32, height: image.height * times as u32, pixels })
}

impl Icons {
    /// The name of the picture of a plugin for the views.
    pub fn of(&self, id: &str) -> &str {
        self.kept.iter().find(|icon| icon.id == id).and_then(|icon| icon.asset.as_deref()).unwrap_or(PLUGINS_ICON)
    }

    pub fn show(&mut self, assets: &mut AssetStore, id: &str, png: Option<&[u8]>) {
        self.forget(assets, id);
        let image = png
            .filter(|png| picture_size(png).is_ok())
            .and_then(|png| decode_png_premultiplied(png).ok())
            .and_then(|image| enlarged(&image));
        let asset = image.map(|image| {
            let asset = format!("plugin_icon/{id}");
            assets.adopt(&asset, Decoded::Image(image));
            asset
        });
        self.kept.push(Icon { id: id.into(), asset });
    }

    pub fn forget(&mut self, assets: &mut AssetStore, id: &str) {
        for icon in self.kept.extract_if(.., |icon| icon.id == id) {
            if let Some(asset) = icon.asset {
                assets.release(&asset);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32) -> Rgba {
        Rgba { width, height, pixels: (0..width * height).flat_map(|n| [n as u8, 0, 0, 255]).collect() }
    }

    #[test]
    fn small_pictures_grow_by_whole_times_and_large_ones_are_left_out() {
        let grown = enlarged(&image(16, 2)).expect("a picture");
        assert_eq!((grown.width, grown.height, grown.pixels.len()), (32, 4, 32 * 4 * 4));
        assert_eq!((&grown.pixels[..12], grown.pixels[33 * 4]), (&[0, 0, 0, 255, 0, 0, 0, 255, 1, 0, 0, 255][..], 0));
        assert!(enlarged(&image(41, 1)).is_none() && enlarged(&image(0, 0)).is_none());
    }
}
