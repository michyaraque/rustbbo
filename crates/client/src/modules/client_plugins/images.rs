use std::collections::BTreeMap;

use assets::image::{Rgba, averaged, decode_png_premultiplied};
use plugin_host::{Package, png_size};
use render::TexRect;

use crate::engine::assets::{AssetStore, Decoded};

const MOST_PIXELS: i64 = 32 << 20;
const LARGEST: u32 = 2048;
const LONGEST_BADGE: usize = 100;
/// The side of the icon in the title of a window.
pub const OWNER_SIDE: u32 = 20;
/// How opaque a point of an icon is to count as seen, and one of how many has to be.
const SEEN: u8 = 100;
const LEAST_SEEN: usize = 8;

/// An image as it is known before it is opened.
#[derive(Debug)]
struct Known {
    size: (i32, i32),
    /// Its name among the images of the client.
    key: String,
}

/// The images of a plugin: their size is known at once and they only take memory of the card while they are shown.
#[derive(Debug, Default)]
pub struct Images {
    known: BTreeMap<String, Known>,
    /// The name of its small icon among the images of the client, when it can be seen.
    owner: Option<String>,
}

fn size_of(png: &[u8]) -> Option<(i32, i32)> {
    let (width, height) = png_size(png)?;
    let is_sane = (1..=LARGEST).contains(&width) && (1..=LARGEST).contains(&height);
    is_sane.then_some((width as i32, height as i32))
}

/// Whether it can be the code of a badge, which becomes part of an address of the hotel.
pub fn is_badge(code: &str) -> bool {
    !code.is_empty() && code.len() <= LONGEST_BADGE && code.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn key(plugin: &str, file: &str) -> String {
    format!("plugin/{plugin}/{file}")
}

/// Puts an image of a plugin among those of the client, when it is not there yet, and gives its key.
pub fn load(assets: &mut AssetStore, package: &Package, file: &str) -> Option<String> {
    let key = key(&package.about.id, file);
    if !assets.contains(&key) {
        let png = package.image(file).filter(|png| size_of(png).is_some())?;
        let image = decode_png_premultiplied(png);
        let image = image.inspect_err(|e| log::warn!("the image {file} of plugin {} is not valid: {e}", package.about.id)).ok()?;
        assets.adopt(&key, Decoded::Image(image));
    }
    Some(key)
}

/// The icon of a plugin as it goes in the title of its windows. Nothing when there is hardly anything to see in it.
fn small_icon(package: &Package) -> Option<Rgba> {
    let png = package.image(package.about.icon.as_deref()?)?;
    size_of(png)?;
    let image = decode_png_premultiplied(png).ok()?;
    let image = averaged(&image, image.width.max(image.height).div_ceil(OWNER_SIDE));
    let seen = image.pixels.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > SEEN).count();
    (seen * LEAST_SEEN >= image.pixels.len() / 4).then_some(image).filter(|image| image.width > 0 && image.height > 0)
}

fn owner_key(plugin: &str) -> String {
    format!("plugin_owner/{plugin}")
}

impl Images {
    pub fn of(package: &Package) -> Self {
        let mut left = MOST_PIXELS;
        let known = package.images().filter_map(|(file, png)| {
            let size = size_of(png)?;
            let pixels = i64::from(size.0) * i64::from(size.1);
            if pixels > left {
                log::warn!("the images of plugin {} are too many: {file} is not shown", package.about.id);
                return None;
            }
            left -= pixels;
            Some((file.to_owned(), Known { size, key: key(&package.about.id, file) }))
        });
        let owner = small_icon(package).map(|_| owner_key(&package.about.id));
        Self { known: known.collect(), owner }
    }

    pub fn size(&self, file: &str) -> Option<(i32, i32)> {
        self.known.get(file).map(|image| image.size)
    }

    pub fn key(&self, file: &str) -> Option<&str> {
        self.known.get(file).map(|image| image.key.as_str())
    }

    /// The image on the card, where it stays while it is asked for in every frame. Nothing until it is there.
    pub fn texture(&self, assets: &mut AssetStore, package: &Package, file: &str) -> Option<TexRect> {
        let key = self.key(file)?;
        if let Some(image) = assets.peek_image(key) {
            return Some(image);
        }
        load(assets, package, file)?;
        assets.peek_image(key)
    }

    /// The small icon of the plugin, or nothing when it has none that can be seen.
    pub fn owner(&self, assets: &mut AssetStore, package: &Package) -> Option<TexRect> {
        let key = self.owner.as_deref()?;
        if !assets.contains(key) {
            assets.adopt(key, Decoded::Image(small_icon(package)?));
        }
        assets.peek_image(key)
    }

    pub fn release(&self, assets: &mut AssetStore) {
        for key in self.known.values().map(|image| &image.key).chain(&self.owner) {
            assets.release(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(images: &[(&str, Vec<u8>)]) -> Package {
        let folder = std::env::temp_dir().join(format!("plugin-images-{}-{}", std::process::id(), images.len()));
        std::fs::create_dir_all(folder.join("images")).expect("a folder");
        std::fs::write(folder.join("plugin.json"), r#"{"id":"night-light","version":"1.0.0","name":{"en":"Night light"}}"#)
            .expect("a file");
        std::fs::write(folder.join("plugin.wasm"), "x").expect("a file");
        for (file, bytes) in images {
            std::fs::write(folder.join("images").join(file), bytes).expect("an image");
        }
        let package = Package::from_folder(&folder).expect("a package");
        std::fs::remove_dir_all(folder).expect("the folder of the test");
        package
    }

    fn header(width: u32, height: u32) -> Vec<u8> {
        [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), &width.to_be_bytes(), &height.to_be_bytes(), &[1, 0, 0, 0, 0]].concat()
    }

    #[test]
    fn an_image_that_grows_when_it_is_opened_is_never_opened() {
        let mut gif = b"GIF89a\xff\xff\xff\xff\0\0\0\0\0\0".to_vec();
        gif.extend([0, 0, 0, 1, 0, 0, 0, 1]);
        assert_eq!(size_of(&gif), None, "what is not a PNG does not have its size there");
        let package = package(&[("huge.png", header(60_000, 60_000)), ("other.png", gif)]);
        let mut engine = crate::engine::Engine::new(Default::default(), |_| {});
        for file in ["huge.png", "other.png", "none.png"] {
            assert_eq!(load(&mut engine.state.assets, &package, file), None, "{file}");
        }
    }

    #[test]
    fn all_the_images_together_have_a_limit() {
        let images: Vec<(String, Vec<u8>)> = (0..40).map(|n| (format!("{n:02}.png"), header(2048, 2048))).collect();
        let images: Vec<(&str, Vec<u8>)> = images.iter().map(|(name, bytes)| (name.as_str(), bytes.clone())).collect();
        let images = Images::of(&package(&images));
        let pixels: i64 = images.known.values().map(|image| i64::from(image.size.0) * i64::from(image.size.1)).sum();
        assert!(!images.known.is_empty() && pixels <= MOST_PIXELS, "{pixels}");
    }

    #[test]
    fn the_size_is_read_from_the_header() {
        let mut png = header(1, 1);
        png[16..24].copy_from_slice(&[0, 0, 1, 2, 0, 0, 0, 9]);
        assert_eq!(size_of(&png), Some((258, 9)));
        assert_eq!((size_of(&png[..20]), size_of(&header(0, 0))), (None, None));
    }

    #[test]
    fn an_icon_that_cannot_be_seen_does_not_say_whose_a_window_is() {
        let icon = |side: u32, alpha: u8| {
            let mut png = Vec::new();
            let mut encoder = png::Encoder::new(&mut png, side, side);
            encoder.set_color(png::ColorType::Rgba);
            let pixels = [90, 90, 90, alpha].repeat((side * side) as usize);
            encoder.write_header().and_then(|mut writer| writer.write_image_data(&pixels)).expect("a picture");
            let mut package = package(&[("icon.png", png)]);
            package.about.icon = Some("icon.png".into());
            small_icon(&package).map(|image| (image.width, image.height))
        };
        assert_eq!((icon(16, 255), icon(32, 255), icon(40, 255)), (Some((16, 16)), Some((16, 16)), Some((20, 20))));
        assert_eq!(icon(32, 20), None);
    }
}
