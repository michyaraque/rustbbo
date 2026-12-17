use std::fmt::Write;

use ahash::AHashMap;
use assets::gamedata::{Gamedata, Variables};
use assets::image::{Rgba, premultiply};
use render::TexRect;
use serde_json::Value;

use super::bitmap::{self, Frame};
use crate::engine::assets::{AssetStore, Decoded};

const ASSET_ROOT: &str = "habbicons.asset.root";
const ASSET_HASH: &str = "habbicons.asset.hash";
const URL: &str = "habbicons.url";
const EXTERNAL_HASH: &str = "habbicons.hash";
const RESOURCE: &str = "habbicons";
const DEFAULT_ROOT: &str = "https://images.habbo.com/habbicons";
pub const METADATA_FILE: &str = "habbicons.json";
pub const SPRITESHEET_FILE: &str = "habbicons_spritesheet.png";
pub const COLLECTION_SHEET_FILE: &str = "collection_icons_spritesheet.png";
pub const ANIMATION_PATH: &str = "animation/";
const DEFAULT_FRAME_SIZE: i32 = 40;
const DEFAULT_COLLECTION_ICON_SIZE: i32 = 18;

fn number(value: &Value) -> f64 {
    match value {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => {
            let s = s.trim();
            if s.is_empty() { 0.0 } else { s.parse().unwrap_or(f64::NAN) }
        }
        Value::Bool(b) => *b as i32 as f64,
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}

fn int(value: &Value) -> i32 {
    let n = number(value);
    if !n.is_finite() { 0 } else { (n.trunc() as i64) as i32 }
}

fn dimension(value: &Value, default: i32) -> i32 {
    let n = int(value);
    if n > 0 { n } else { default }
}

fn direction(value: &Value) -> i8 {
    int(value).signum() as i8
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn frame_of(entry: &Value, default: i32) -> Frame {
    Frame { x: int(&entry["x"]), y: int(&entry["y"]), w: dimension(&entry["width"], default), h: dimension(&entry["height"], default) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub source_frame: usize,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub preview: (i32, i32),
    pub direction: i8,
    pub animated: bool,
    pub looping: bool,
    pub frames: Vec<Frame>,
    pub steps: Vec<Step>,
}

impl Definition {
    fn parse(entry: &Value, preview: (i32, i32)) -> Self {
        let frame_data = entry["frameData"].as_array();
        let animation = &entry["animation"];
        let steps = animation["steps"].as_array();
        let mut speed = if animation.is_object() && !animation["playbackSpeed"].is_null() { number(&animation["playbackSpeed"]) } else { 1.0 };
        if speed.is_nan() || speed <= 0.0 {
            speed = 1.0;
        }
        let animated = int(&entry["frameCount"]) > 1
            && frame_data.is_some_and(|f| !f.is_empty())
            && steps.is_some_and(|s| !s.is_empty());
        let mut frames: Vec<(i32, Frame)> = frame_data
            .into_iter()
            .flatten()
            .filter(|f| !f.is_null())
            .map(|f| {
                let frame = Frame { x: int(&f["x"]), y: int(&f["y"]), w: dimension(&f["width"], preview.0), h: dimension(&f["height"], preview.1) };
                (int(&f["id"]), frame)
            })
            .collect();
        frames.sort_by_key(|(id, _)| *id);
        let steps = steps
            .into_iter()
            .flatten()
            .filter(|s| !s.is_null() && s["enabled"] != Value::Bool(false))
            .map(|s| {
                let duration = int(&s["durationMs"]).max(1);
                let duration = ((duration as f64 / speed).max(1.0) as i64) as u32;
                Step { source_frame: int(&s["sourceFrame"]).max(0) as usize, duration_ms: duration }
            })
            .collect();
        Self {
            preview,
            direction: direction(&entry["dir"]),
            animated,
            looping: truthy(&entry["loop"]),
            frames: frames.into_iter().map(|(_, f)| f).collect(),
            steps,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    previews: AHashMap<i32, Frame>,
    names: AHashMap<i32, String>,
    definitions: AHashMap<i32, Definition>,
    collection_icons: AHashMap<i32, Frame>,
}

impl Metadata {
    pub fn parse(json: &[u8]) -> Result<Self, String> {
        let root: Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        let mut meta = Self::default();
        for entry in root["habbicons"].as_array().into_iter().flatten() {
            if entry.is_null() || entry["id"].is_null() {
                continue;
            }
            let id = int(&entry["id"]);
            let frame = frame_of(entry, DEFAULT_FRAME_SIZE);
            meta.previews.insert(id, frame);
            if !entry["name"].is_null() {
                let name = match &entry["name"] {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                meta.names.insert(id, name);
            }
            meta.definitions.insert(id, Definition::parse(entry, (frame.w, frame.h)));
        }
        for entry in root["collectionIcons"].as_array().into_iter().flatten() {
            if entry.is_null() || entry["id"].is_null() {
                continue;
            }
            meta.collection_icons.insert(int(&entry["id"]), frame_of(entry, DEFAULT_COLLECTION_ICON_SIZE));
        }
        Ok(meta)
    }
}

pub fn configured_root(gamedata: &Gamedata) -> Option<String> {
    asset_root(&gamedata.variables, gamedata.resources.get(RESOURCE).map(String::as_str))
}

fn asset_root(vars: &Variables, resource: Option<&str>) -> Option<String> {
    let present = |key: &str| vars.raw(key).is_some();
    let value = |key: &str| vars.get(key).filter(|v| !v.is_empty());
    let (root, hash) = if let Some(hash) = present(EXTERNAL_HASH).then(|| value(EXTERNAL_HASH)).flatten() {
        (value(URL).or_else(|| present(URL).then(String::new)).unwrap_or_else(|| DEFAULT_ROOT.into()), Some(hash))
    } else if let Some(resource) = resource.filter(|r| !r.is_empty()) {
        (resource.to_string(), None)
    } else if present(ASSET_HASH) {
        (DEFAULT_ROOT.into(), value(ASSET_HASH))
    } else {
        (value(ASSET_ROOT)?, value(ASSET_HASH))
    };
    resolve_root(&root, hash.as_deref())
}

fn resolve_root(root: &str, hash: Option<&str>) -> Option<String> {
    let mut root = root.trim_end_matches('/').to_string();
    if root.is_empty() {
        return None;
    }
    if let Some(hash) = hash.filter(|h| !h.is_empty()) {
        if root.contains("{hash}") || root.contains("%hash%") {
            root = root.replace("{hash}", hash).replace("%hash%", hash);
        } else if !(root == hash || root.ends_with(&format!("/{hash}"))) {
            root.push('/');
            root.push_str(hash);
        }
    }
    root.push('/');
    Some(root)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Load {
    #[default]
    Idle,
    Requested,
    Loading,
    Loaded,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Preview,
    Animation(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variant {
    Full,
    Small,
    Dimmed,
    Outline { small: bool, mirrored: bool },
    Shadow { small: bool, mirrored: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageKey {
    Habbicon { id: i32, source: Source, variant: Variant },
    Collection { id: i32, outlined: bool },
}

impl ImageKey {
    pub fn preview(id: i32) -> Self {
        Self::Habbicon { id, source: Source::Preview, variant: Variant::Full }
    }

    pub fn write_into(self, out: &mut String) {
        out.clear();
        let _ = match self {
            Self::Habbicon { id, source, variant } => {
                let source = match source {
                    Source::Preview => usize::MAX,
                    Source::Animation(i) => i,
                };
                let variant = match variant {
                    Variant::Full => 0,
                    Variant::Small => 1,
                    Variant::Dimmed => 2,
                    Variant::Outline { small, mirrored } => 3 + small as u8 * 2 + mirrored as u8,
                    Variant::Shadow { small, mirrored } => 7 + small as u8 * 2 + mirrored as u8,
                };
                write!(out, "habbicon:{id}:{source}:{variant}")
            }
            Self::Collection { id, outlined } => write!(out, "habbicon.collection:{id}:{}", outlined as u8),
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Runtime {
    pub animated: bool,
    pub looping: bool,
    pub direction: i8,
    pub base: (i32, i32),
    pub frames: usize,
    pub playback_ms: u32,
}

pub enum AnimationSheet {
    Loading,
    Ready(Rgba),
    Failed,
}

#[derive(Default)]
pub struct Library {
    pub root: Option<String>,
    pub metadata: Load,
    pub sheet_state: Load,
    pub collection_state: Load,
    meta: Metadata,
    sheet: Option<Rgba>,
    collection_sheet: Option<Rgba>,
    animations: AHashMap<i32, AnimationSheet>,
    pub wanted_animations: Vec<i32>,
    revision: u32,
    key: String,
}

impl Library {
    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn configure(&mut self, root: Option<String>) {
        if root.is_some() && root != self.root {
            *self = Self { root, ..Self::default() };
        } else if self.root.is_none() && root.is_none() && self.metadata == Load::Idle {
            self.metadata = Load::Failed;
        }
    }

    pub fn ensure_loaded(&mut self) {
        if self.metadata == Load::Idle && self.root.is_some() {
            self.metadata = Load::Requested;
        }
    }

    pub fn loaded(&self) -> bool {
        self.metadata == Load::Loaded && self.sheet_state == Load::Loaded && self.collection_state == Load::Loaded
    }

    pub fn failed(&self) -> bool {
        self.metadata == Load::Failed
    }

    pub fn metadata_arrived(&mut self, result: Result<Metadata, String>) {
        match result {
            Ok(meta) => {
                self.meta = meta;
                self.metadata = Load::Loaded;
                self.check_completion();
            }
            Err(e) => {
                log::warn!("habbicons metadata: {e}");
                self.fail();
            }
        }
    }

    pub fn sheet_arrived(&mut self, result: Result<Rgba, String>) {
        match result {
            Ok(sheet) => {
                self.sheet = Some(sheet);
                self.sheet_state = Load::Loaded;
                self.check_completion();
            }
            Err(e) => {
                log::warn!("habbicons spritesheet: {e}");
                self.fail();
            }
        }
    }

    pub fn collection_sheet_arrived(&mut self, result: Result<Rgba, String>) {
        self.collection_sheet = result.ok();
        self.collection_state = Load::Loaded;
        self.check_completion();
    }

    pub fn animation_arrived(&mut self, id: i32, result: Result<Rgba, String>) {
        let sheet = match result {
            Ok(sheet) => AnimationSheet::Ready(sheet),
            Err(_) => AnimationSheet::Failed,
        };
        self.animations.insert(id, sheet);
    }

    pub fn animation_loading(&mut self, id: i32) {
        self.animations.insert(id, AnimationSheet::Loading);
    }

    fn fail(&mut self) {
        self.metadata = Load::Failed;
    }

    fn check_completion(&mut self) {
        if self.loaded() {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn name_key(&self, id: i32) -> Option<&str> {
        self.meta.names.get(&id).map(String::as_str)
    }

    pub fn direction(&self, id: i32) -> i8 {
        self.meta.definitions.get(&id).map_or(0, |d| d.direction)
    }

    pub fn definition(&self, id: i32) -> Option<&Definition> {
        self.meta.definitions.get(&id)
    }

    pub fn has_collection_icon(&self, id: i32) -> bool {
        self.collection_sheet.is_some() && self.meta.collection_icons.contains_key(&id)
    }

    pub fn runtime(&mut self, id: i32) -> Option<Runtime> {
        let definition = self.meta.definitions.get(&id)?;
        if let Some(AnimationSheet::Ready(_)) = self.animations.get(&id)
            && !definition.frames.is_empty()
        {
            let playback_ms = definition.steps.iter().map(|s| s.duration_ms.max(1)).sum();
            return Some(Runtime {
                animated: true,
                looping: definition.looping,
                direction: definition.direction,
                base: definition.preview,
                frames: definition.frames.len(),
                playback_ms,
            });
        }
        if definition.animated && !self.animations.contains_key(&id) && !self.wanted_animations.contains(&id) {
            self.wanted_animations.push(id);
        }
        let frame = self.preview_frame(id)?;
        Some(Runtime { animated: false, looping: false, direction: definition.direction, base: (frame.w, frame.h), frames: 1, playback_ms: 0 })
    }

    pub fn steps(&self, id: i32, animated: bool) -> &[Step] {
        const SINGLE: &[Step] = &[Step { source_frame: 0, duration_ms: 0 }];
        match self.meta.definitions.get(&id) {
            Some(d) if animated && !d.steps.is_empty() => &d.steps,
            _ => SINGLE,
        }
    }

    fn preview_frame(&self, id: i32) -> Option<Frame> {
        let sheet = self.sheet.as_ref()?;
        let frame = *self.meta.previews.get(&id)?;
        bitmap::extract(sheet, frame).map(|_| frame)
    }

    fn source(&self, key: ImageKey) -> Option<Rgba> {
        match key {
            ImageKey::Habbicon { id, source: Source::Preview, .. } => {
                if self.metadata != Load::Loaded {
                    return None;
                }
                bitmap::extract(self.sheet.as_ref()?, *self.meta.previews.get(&id)?)
            }
            ImageKey::Habbicon { id, source: Source::Animation(index), .. } => {
                let Some(AnimationSheet::Ready(sheet)) = self.animations.get(&id) else { return None };
                bitmap::extract(sheet, *self.meta.definitions.get(&id)?.frames.get(index)?)
            }
            ImageKey::Collection { id, .. } => {
                if self.metadata != Load::Loaded {
                    return None;
                }
                bitmap::extract(self.collection_sheet.as_ref()?, *self.meta.collection_icons.get(&id)?)
            }
        }
    }

    fn derive(&self, key: ImageKey) -> Option<Rgba> {
        let source = self.source(key)?;
        Some(match key {
            ImageKey::Habbicon { variant, .. } => {
                let sized = |small: bool, img: Rgba| if small { bitmap::half(&img) } else { img };
                let flipped = |mirrored: bool, img: Rgba| if mirrored { bitmap::mirrored(&img) } else { img };
                match variant {
                    Variant::Full => source,
                    Variant::Small => bitmap::half(&source),
                    Variant::Dimmed => bitmap::dimmed(&source),
                    Variant::Outline { small, mirrored } => bitmap::outline(&flipped(mirrored, sized(small, source))),
                    Variant::Shadow { small, mirrored } => bitmap::shadow(&bitmap::outline(&flipped(mirrored, sized(small, source)))),
                }
            }
            ImageKey::Collection { outlined: true, .. } => bitmap::outlined(&source),
            ImageKey::Collection { .. } => source,
        })
    }

    pub fn image(&mut self, assets: &mut AssetStore, key: ImageKey) -> Option<TexRect> {
        key.write_into(&mut self.key);
        if let Some(tex) = assets.peek_image(&self.key) {
            return Some(tex);
        }
        if assets.contains(&self.key) {
            return None;
        }
        if self.metadata == Load::Idle {
            self.ensure_loaded();
            return None;
        }
        let mut image = self.derive(key)?;
        premultiply(&mut image.pixels);
        assets.adopt(&self.key, Decoded::Image(image));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const META: &str = r#"{
        "habbicons": [
            {"id": 3, "name": "demo_wave", "x": 0, "y": "40", "width": 40, "height": 40, "dir": -2},
            {"id": "4", "x": 40, "y": 0, "frameCount": 2, "loop": 1,
             "frameData": [{"id": 1, "x": 0, "y": 0}, {"id": 0, "x": 26, "y": 0, "width": 26, "height": 25}],
             "animation": {"playbackSpeed": 2, "steps": [{"sourceFrame": 1, "durationMs": 300}, {"sourceFrame": 0, "durationMs": 1, "enabled": false}]}},
            null
        ],
        "collectionIcons": [{"id": 9, "x": 1, "y": 2}]
    }"#;

    #[test]
    fn metadata_follows_the_loose_reference_parsing() {
        let meta = Metadata::parse(META.as_bytes()).unwrap();
        assert_eq!(meta.previews[&3], Frame { x: 0, y: 40, w: 40, h: 40 });
        assert_eq!(meta.names.get(&3).map(String::as_str), Some("demo_wave"));
        assert_eq!(meta.definitions[&3].direction, -1);
        assert!(!meta.definitions[&3].animated);
        let animated = &meta.definitions[&4];
        assert!(animated.animated && animated.looping);
        assert_eq!(animated.frames[0], Frame { x: 26, y: 0, w: 26, h: 25 });
        assert_eq!(animated.frames[1], Frame { x: 0, y: 0, w: 40, h: 40 });
        assert_eq!(animated.steps, vec![Step { source_frame: 1, duration_ms: 150 }]);
        assert_eq!(meta.collection_icons[&9], Frame { x: 1, y: 2, w: 18, h: 18 });
    }

    #[test]
    fn asset_root_appends_the_hash_once() {
        assert_eq!(resolve_root("http://host/icons//", Some("abc")).as_deref(), Some("http://host/icons/abc/"));
        assert_eq!(resolve_root("http://host/icons/abc", Some("abc")).as_deref(), Some("http://host/icons/abc/"));
        assert_eq!(resolve_root("http://host/{hash}/icons", Some("h1")).as_deref(), Some("http://host/h1/icons/"));
        assert_eq!(resolve_root("http://host/icons", None).as_deref(), Some("http://host/icons/"));
        assert_eq!(resolve_root("", Some("x")), None);
    }

    #[test]
    fn configured_roots_prefer_the_external_hash() {
        let mut vars = Variables::parse("habbicons.asset.root=http://local.test/icons");
        assert_eq!(asset_root(&vars, None).as_deref(), Some("http://local.test/icons/"));
        assert_eq!(asset_root(&vars, Some("http://copy.test/icons/r1")).as_deref(), Some("http://copy.test/icons/r1/"));
        vars.extend("habbicons.hash=h7\nhabbicons.url=http://local.test/other");
        assert_eq!(asset_root(&vars, Some("http://copy.test/icons/r1")).as_deref(), Some("http://local.test/other/h7/"));
    }
}
