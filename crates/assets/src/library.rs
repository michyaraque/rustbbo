use std::collections::HashMap;

use ahash::{AHashMap, AHashSet};
use bytes::Bytes;
use serde::Deserialize;

use crate::emission::{Emission, Emissions};
use crate::furni::{FurniJson, FurniModel};
use crate::hab::{HabArchive, HabError};
use crate::palette::{Palette, parse_palettes};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AssetFrame {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub reg_x: i16,
    pub reg_y: i16,
    pub flip_h: bool,
    pub flip_v: bool,
    pub uses_palette: bool,
}

impl AssetFrame {
    pub fn draw_offset(&self) -> (i32, i32) {
        let x = if self.flip_h { self.reg_x as i32 - self.w as i32 } else { -(self.reg_x as i32) };
        let y = if self.flip_v { self.reg_y as i32 - self.h as i32 } else { -(self.reg_y as i32) };
        (x, y)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Margin {
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

impl Margin {
    pub fn mirrored(self) -> Self {
        Self { left: self.right, right: self.left, ..self }
    }

    pub fn around(self, (x, y): (i32, i32), (w, h): (i32, i32)) -> ((i32, i32), (i32, i32)) {
        let [left, top, right, bottom] = [self.left, self.top, self.right, self.bottom].map(i32::from);
        ((x - left, y - top), (w + left + right, h + top + bottom))
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetJson {
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub flip_v: bool,
    #[serde(default)]
    pub uses_palette: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AliasJson {
    link: String,
    #[serde(default)]
    flip_h: bool,
    #[serde(default)]
    flip_v: bool,
}

#[derive(Debug, Deserialize)]
struct Rect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

#[derive(Debug, Default, Deserialize)]
struct Offset {
    x: i32,
    y: i32,
}

#[derive(Debug, Default, Deserialize)]
struct Size {
    w: u32,
    h: u32,
}

#[derive(Debug, Deserialize)]
struct FrameJson {
    frame: Rect,
    #[serde(default)]
    trimmed: bool,
    #[serde(default, rename = "spriteSourceSize")]
    kept: Offset,
    #[serde(default, rename = "sourceSize")]
    whole: Size,
}

impl FrameJson {
    fn margin(&self) -> Option<Margin> {
        let far = |whole: u32, start: i32, kept: u32| (i64::from(whole) - i64::from(start) - i64::from(kept)).clamp(0, u16::MAX.into()) as u16;
        let near = |start: i32| start.clamp(0, u16::MAX.into()) as u16;
        let margin = Margin {
            left: near(self.kept.x),
            top: near(self.kept.y),
            right: far(self.whole.w, self.kept.x, self.frame.w),
            bottom: far(self.whole.h, self.kept.y, self.frame.h),
        };
        Some(margin).filter(|&margin| self.trimmed && margin != Margin::default())
    }
}

#[derive(Debug, Default, Deserialize)]
struct SheetMeta {
    #[serde(default)]
    image: String,
}

#[derive(Debug, Default, Deserialize)]
struct SheetJson {
    #[serde(default)]
    frames: HashMap<String, FrameJson>,
    #[serde(default)]
    meta: SheetMeta,
}

#[derive(Debug, Deserialize)]
pub(crate) struct DocJson {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub assets: HashMap<String, AssetJson>,
    #[serde(default)]
    aliases: HashMap<String, AliasJson>,
    #[serde(default)]
    spritesheet: SheetJson,
    #[serde(default)]
    palettes: Option<serde_json::Value>,
    #[serde(default)]
    animations: Option<serde_json::Value>,
    #[serde(flatten)]
    pub furni: FurniJson,
}

pub struct Library {
    pub name: Box<str>,
    pub assets: AHashMap<Box<str>, AssetFrame>,
    pub borrowed: AHashSet<Box<str>>,
    pub margins: AHashMap<Box<str>, Margin>,
    pub sheet: Option<Bytes>,
    pub furni: Option<FurniModel>,
    pub palettes: Vec<Palette>,
    pub animations: Option<serde_json::Value>,
    pub emissions: AHashMap<(u16, u16), Emissions>,
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error(transparent)]
    Hab(#[from] HabError),
    #[error("library json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("library has no json document")]
    NoDocument,
}

const MAX_LINKS: usize = 5;

fn resolve_source<'a>(assets: &'a HashMap<String, AssetJson>, name: &'a str) -> &'a str {
    let mut current = name;
    for _ in 0..8 {
        match assets.get(current).and_then(|a| a.source.as_deref()) {
            Some(next) if !next.is_empty() && next != current => current = next,
            _ => break,
        }
    }
    current
}

fn resolve_link<'a>(aliases: &'a HashMap<String, AliasJson>, link: &'a str) -> &'a str {
    let mut current = link;
    for _ in 0..MAX_LINKS {
        match aliases.get(current) {
            Some(alias) => current = &alias.link,
            None => break,
        }
    }
    current
}

impl Library {
    pub fn from_hab(bytes: Bytes) -> Result<Self, LibraryError> {
        let hab = HabArchive::parse(bytes)?;
        let doc_entry = hab.first_of("application/json").ok_or(LibraryError::NoDocument)?;
        let doc: DocJson = serde_json::from_slice(&hab.read(doc_entry)?)?;
        let sheet_name = if doc.spritesheet.meta.image.is_empty() {
            hab.first_of("image/png").map(|e| e.name.clone())
        } else {
            Some(doc.spritesheet.meta.image.clone())
        };
        let sheet = match sheet_name.as_deref().and_then(|n| hab.entry(n)) {
            Some(e) => Some(hab.read(e)?),
            None => None,
        };
        let name = if doc.name.is_empty() { hab.name.clone() } else { doc.name.clone() };
        let image_base = sheet_name.as_deref().unwrap_or_default().trim_end_matches(".png").to_string();
        let palettes = parse_palettes(doc.palettes.as_ref(), |source| hab.entry(source).and_then(|e| hab.read(e).ok()).map(|b| b.to_vec()));
        let mut library = Self::from_doc(name, &image_base, doc, sheet);
        library.palettes = palettes;
        Ok(library)
    }

    pub fn from_parts(fallback_name: &str, json: &[u8], sheet: Option<Bytes>) -> Result<Self, LibraryError> {
        let doc: DocJson = serde_json::from_slice(json)?;
        let image_base = doc.spritesheet.meta.image.trim_end_matches(".png").to_string();
        let name = if doc.name.is_empty() { fallback_name.to_string() } else { doc.name.clone() };
        Ok(Self::from_doc(name, &image_base, doc, sheet))
    }

    fn from_doc(name: String, image_base: &str, doc: DocJson, sheet: Option<Bytes>) -> Self {
        let frames = &doc.spritesheet.frames;
        let find = |src: &str| {
            frames.get(&format!("{}_{src}", doc.name)).or_else(|| frames.get(&format!("{image_base}_{src}"))).or_else(|| frames.get(src))
        };
        let mut assets = AHashMap::with_capacity(doc.assets.len() + doc.aliases.len());
        let mut borrowed = AHashSet::new();
        let mut margins = AHashMap::new();
        for (key, def) in &doc.assets {
            let src = resolve_source(&doc.assets, key);
            let Some(f) = find(src) else { continue };
            if src != key {
                borrowed.insert(key.as_str().into());
            }
            if let Some(margin) = f.margin() {
                margins.insert(key.as_str().into(), margin);
            }
            let trim = if f.trimmed { Offset { x: f.kept.x, y: f.kept.y } } else { Offset::default() };
            let sourced = def.source.as_deref().is_some_and(|s| !s.is_empty());
            assets.insert(
                key.as_str().into(),
                AssetFrame {
                    x: f.frame.x as u16,
                    y: f.frame.y as u16,
                    w: f.frame.w as u16,
                    h: f.frame.h as u16,
                    reg_x: (def.x as i32 - trim.x) as i16,
                    reg_y: (def.y as i32 - trim.y) as i16,
                    flip_h: sourced && def.flip_h,
                    flip_v: sourced && def.flip_v,
                    uses_palette: def.uses_palette,
                },
            );
        }
        for (alias, def) in &doc.aliases {
            if let Some(&target) = assets.get(resolve_link(&doc.aliases, &def.link)) {
                if !assets.contains_key(alias.as_str()) {
                    borrowed.insert(alias.as_str().into());
                }
                assets.entry(alias.as_str().into()).or_insert(AssetFrame { flip_h: def.flip_h, flip_v: def.flip_v, ..target });
            }
        }
        assets.shrink_to_fit();
        let animations = doc.animations.filter(|_| doc.furni.visualizations.is_none());
        let furni = FurniModel::from_json(doc.furni);
        Self { name: name.into(), assets, borrowed, margins, sheet, furni, palettes: Vec::new(), animations, emissions: AHashMap::new() }
    }

    pub fn asset(&self, name: &str) -> Option<&AssetFrame> {
        self.assets.get(name)
    }

    pub fn image_name(&self, at: (u16, u16), size: (u16, u16)) -> Option<&str> {
        let own = |name: &str| !self.borrowed.contains(name);
        let framed = self.assets.iter().filter(|(_, f)| (f.x, f.y) == at && (f.w, f.h) == size);
        framed.map(|(name, _)| &**name).filter(|name| own(name)).min()
    }

    pub fn margin(&self, name: &str) -> Margin {
        self.margins.get(name).copied().unwrap_or_default()
    }

    pub fn heap_bytes(&self) -> usize {
        self.assets.capacity() * (std::mem::size_of::<AssetFrame>() + 24)
            + self.assets.keys().chain(&self.borrowed).chain(self.margins.keys()).map(|k| k.len()).sum::<usize>()
            + self.sheet.as_ref().map_or(0, |s| s.len())
            + self.furni.as_ref().map_or(0, FurniModel::heap_bytes)
            + self.emissions.capacity() * std::mem::size_of::<((u16, u16), Emissions)>()
            + self.emissions.values().map(|e| (e.whole.len() + e.vivid.len()) * std::mem::size_of::<Emission>()).sum::<usize>()
            + self.palettes.iter().map(|p| p.colors.len() * 4).sum::<usize>()
    }

    pub fn palette(&self, id: &str) -> Option<&Palette> {
        self.palettes.iter().find(|p| *p.id == *id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hab::build;

    #[test]
    fn resolves_sources_flips_and_sheet_frames() {
        let json = br#"{"name":"chair","logicType":"furniture_basic","visualizationType":"furniture_static",
          "assets":{"chair_64_a_0_0":{"x":25,"y":40},"chair_64_a_6_0":{"source":"chair_64_a_0_0","x":25,"y":40,"flipH":true},
                    "chair_64_a_2_0":{"x":1,"y":2,"flipH":true}},
          "visualizations":[{"size":64,"layerCount":1,"angle":45,"directions":{"0":{},"6":{}}}],
          "spritesheet":{"frames":{"chair_chair_64_a_0_0":{"frame":{"x":3,"y":4,"w":30,"h":50}},
                                   "chair_64_a_2_0":{"frame":{"x":0,"y":0,"w":10,"h":10}}},"meta":{"image":"chair.png"}}}"#;
        let bytes = build("chair", &[("chair.json", "application/json", json), ("chair.png", "image/png", b"png")]);
        let lib = Library::from_hab(Bytes::from(bytes)).unwrap();
        assert_eq!(&*lib.name, "chair");
        let a = lib.asset("chair_64_a_0_0").unwrap();
        assert_eq!((a.x, a.y, a.w, a.h, a.flip_h), (3, 4, 30, 50, false));
        assert_eq!(a.draw_offset(), (-25, -40));
        let m = lib.asset("chair_64_a_6_0").unwrap();
        assert!(m.flip_h);
        assert_eq!(m.draw_offset(), (25 - 30, -40));
        assert!(!lib.asset("chair_64_a_2_0").unwrap().flip_h, "flipH only applies with a source");
        assert_eq!(lib.image_name((3, 4), (30, 50)), Some("chair_64_a_0_0"));
        assert_eq!(lib.image_name((3, 5), (30, 50)), None);
        assert_eq!(lib.sheet.as_deref(), Some(&b"png"[..]));
        assert!(lib.furni.is_some());
    }

    #[test]
    fn palettes_come_from_archive_entries() {
        let json = br#"{"name":"cat","assets":{"cat_64_a_0_0":{"x":1,"y":2,"usesPalette":true},"cat_64_sd_0_0":{"x":0,"y":0}},
          "palettes":{"0":{"id":0,"source":"palette_0","color1":"ff0000"}},
          "spritesheet":{"frames":{"cat_cat_64_a_0_0":{"frame":{"x":0,"y":0,"w":2,"h":2}},"cat_cat_64_sd_0_0":{"frame":{"x":2,"y":0,"w":2,"h":2}}},
            "meta":{"image":"cat.png"}}}"#;
        let files = [
            ("palette_0", "application/octet-stream", &[1u8, 2, 3][..]),
            ("cat.json", "application/json", json),
            ("cat.png", "image/png", b"png"),
        ];
        let lib = Library::from_hab(Bytes::from(build("cat", &files))).unwrap();
        assert!(lib.asset("cat_64_a_0_0").unwrap().uses_palette);
        assert!(!lib.asset("cat_64_sd_0_0").unwrap().uses_palette);
        let palette = lib.palette("0").unwrap();
        assert_eq!((palette.colors[0], palette.colors[1], palette.primary), (0x010203, 0, 0xFF0000));
    }

    #[test]
    fn aliases_follow_their_links() {
        let json = br#"{"name":"glow","assets":{"h_a_0_0":{"x":1,"y":2}},
            "aliases":{"h_a_5_0":{"link":"h_a_1_0"},"h_a_1_0":{"link":"h_a_0_0"},"h_a_9_0":{"link":"h_a_9_0"}},
            "spritesheet":{"frames":{"glow_h_a_0_0":{"frame":{"x":0,"y":0,"w":3,"h":4}}},"meta":{"image":"glow.png"}}}"#;
        let library = Library::from_parts("glow", json, None).unwrap();
        for name in ["h_a_1_0", "h_a_5_0"] {
            assert_eq!(library.asset(name).map(|frame| (frame.w, frame.reg_x)), Some((3, 1)), "{name}");
        }
        assert!(library.asset("h_a_9_0").is_none());
    }

    #[test]
    fn trimmed_frames_shift_the_registration_point() {
        let json = br#"{"name":"hair","assets":{"h_std_hr_6_2_0":{"x":-7,"y":78}},
          "spritesheet":{"frames":{"hair_h_std_hr_6_2_0":{"frame":{"x":161,"y":778,"w":28,"h":24},"trimmed":true,
            "spriteSourceSize":{"x":12,"y":5,"w":28,"h":24},"sourceSize":{"w":49,"h":38}}},"meta":{"image":"hair.png"}}}"#;
        let bytes = build("hair", &[("hair.json", "application/json", json), ("hair.png", "image/png", b"png")]);
        let library = Library::from_hab(Bytes::from(bytes)).unwrap();
        let a = *library.asset("h_std_hr_6_2_0").unwrap();
        assert_eq!((a.reg_x, a.reg_y, a.w, a.h), (-19, 73, 28, 24));
        let margin = library.margin("h_std_hr_6_2_0");
        assert_eq!(margin, Margin { left: 12, top: 5, right: 9, bottom: 9 });
        assert_eq!(margin.around((100, 200), (28, 24)), ((88, 195), (49, 38)), "the whole picture, with what was cut from it");
        assert_eq!(margin.mirrored().around((100, 200), (28, 24)), ((91, 195), (49, 38)));
        assert_eq!(library.margin("another").around((1, 2), (3, 4)), ((1, 2), (3, 4)));
    }
}
