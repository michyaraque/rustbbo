use render::{DrawList, Quad, TexRect};
use ui::html::Image;
use ui::rich::{Picture, RichLayout};

use crate::engine::assets::AssetStore;

const ALLOWED_HOSTS: [&str; 15] = [
    "images.habbo.com",
    "www.habbo.com",
    "www.habbo.com.br",
    "www.habbo.fi",
    "www.habbo.fr",
    "www.habbo.de",
    "www.habbo.nl",
    "www.habbo.es",
    "www.habbo.it",
    "www.habbo.com.tr",
    "sandbox.habbo.com",
    "duke.varoke.net",
    "s1.varoke.net",
    "d63.varoke.net",
    "dev.varoke.net",
];

fn is_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { return false };
    let host = rest.split(['/', '?', '#', ':']).next().unwrap_or_default();
    ALLOWED_HOSTS.contains(&host)
}

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    image: Image,
    size: Option<(f64, f64)>,
}

impl Entry {
    fn picture(&self) -> Option<Picture> {
        let (width, height) = self.size?;
        let Image { start, align_right, hspace, vspace, .. } = self.image;
        Some(Picture {
            start,
            width: self.image.width.unwrap_or(width),
            height: self.image.height.unwrap_or(height),
            align_right,
            hspace,
            vspace,
        })
    }
}

#[derive(Debug, Default)]
pub struct Pictures {
    entries: Vec<Entry>,
}

impl Pictures {
    pub fn new(images: &[Image]) -> Self {
        Self {
            entries: images.iter().filter(|image| is_allowed(&image.src)).map(|image| Entry { image: image.clone(), size: None }).collect(),
        }
    }

    pub fn load(&mut self, assets: &mut AssetStore) -> bool {
        let mut arrived = false;
        for entry in &mut self.entries {
            let url = &entry.image.src;
            let texture = assets.image(url, || Some(url.clone()));
            if let Some(texture) = texture.filter(|_| entry.size.is_none()) {
                entry.size = Some((texture.w.into(), texture.h.into()));
                arrived = true;
            }
        }
        arrived
    }

    pub fn placeable(&self) -> Vec<Picture> {
        self.entries.iter().filter_map(Entry::picture).collect()
    }

    pub fn draw(&self, assets: &AssetStore, out: &mut DrawList, layout: &RichLayout, at: (f64, f64)) {
        let loaded = self.entries.iter().filter(|entry| entry.size.is_some());
        for (entry, placed) in loaded.zip(&layout.pictures) {
            let Some(texture) = assets.peek_image(&entry.image.src) else { continue };
            out.push(quad(texture, &placed.picture, (at.0 + placed.x, at.1 + placed.y)));
        }
    }
}

fn quad(texture: TexRect, picture: &Picture, (x, y): (f64, f64)) -> Quad {
    Quad::sprite(texture, x.round() as f32, y.round() as f32, false).scaled(picture.width.round() as f32, picture.height.round() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(src: &str, width: Option<f64>) -> Image {
        Image { start: 3, src: src.into(), width, height: None, align_right: false, hspace: 8.0, vspace: 8.0 }
    }

    #[test]
    fn only_pictures_of_the_allowed_hosts_are_loaded() {
        let images = ["https://images.habbo.com/a.png", "http://www.habbo.es/b.png", "https://elsewhere.test/c.png", "d.png"]
            .map(|src| image(src, None));
        assert_eq!(Pictures::new(&images).entries.len(), 2);
        assert!(!is_allowed("https://images.habbo.com.elsewhere.test/a.png"));
    }

    #[test]
    fn pictures_take_part_in_the_layout_once_their_size_is_known() {
        let mut pictures = Pictures::new(&[image("https://images.habbo.com/a.png", Some(20.0))]);
        assert!(pictures.placeable().is_empty());
        pictures.entries[0].size = Some((40.0, 30.0));
        let placed = pictures.placeable()[0];
        assert_eq!((placed.start, placed.width, placed.height), (3, 20.0, 30.0));
    }
}
