use ahash::AHashMap;
use serde_json::Value;

use crate::data::BodyPart;
use crate::figure::{FigureMap, LibraryId};
use crate::kind::PartKind;
use crate::param::Param;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    BodyPart,
    Fx,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub kind: LayerKind,
    pub id: Box<str>,
    pub frame: i32,
    pub dx: i32,
    pub dy: i32,
    pub dz: i32,
    pub dd: i32,
    pub base: Param,
    pub action: Option<Box<str>>,
    pub items: Vec<(PartKind, Param)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    pub id: Box<str>,
    pub member: Box<str>,
    pub ink: i32,
    pub static_y: bool,
    pub directions: bool,
    offsets: [[i32; 3]; 8],
}

impl Sprite {
    pub fn offset(&self, dir: u8) -> [i32; 3] {
        self.offsets[dir as usize % 8]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvatarTint {
    pub ink: i32,
    pub foreground: u32,
    pub background: u32,
}

impl AvatarTint {
    pub fn alpha_multiplier(&self) -> f32 {
        if self.ink == 37 { 0.5 } else { 1.0 }
    }

    pub fn grayscale(&self) -> bool {
        self.ink != 37
    }

    pub fn tint(&self) -> u32 {
        self.foreground & 0xFF_FFFF
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Add {
    pub id: PartKind,
    pub align: BodyPart,
    pub base: Box<str>,
    pub blend: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Frames {
    frames: Vec<Vec<Layer>>,
}

impl Frames {
    fn get(&self, frame: i64) -> &[Layer] {
        if self.frames.is_empty() {
            return &[];
        }
        &self.frames[frame.rem_euclid(self.frames.len() as i64) as usize]
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Override {
    name: Box<str>,
    overrides: Box<str>,
    frames: Frames,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectAnimation {
    pub name: Box<str>,
    pub sprites: Vec<Sprite>,
    pub avatar: Option<AvatarTint>,
    pub direction: Option<i32>,
    pub removes: Vec<PartKind>,
    pub adds: Vec<Add>,
    pub reset_on_toggle: bool,
    frames: Frames,
    overrides: Vec<Override>,
}

fn int(v: &Value, key: &str) -> i32 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64().map_or(0, |f| f.trunc() as i32),
        Some(Value::String(s)) => s.trim().parse::<f64>().map_or(0, |f| f.trunc() as i32),
        Some(Value::Bool(b)) => *b as i32,
        _ => 0,
    }
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn array<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

fn color(v: &Value, key: &str) -> u32 {
    match v.get(key) {
        Some(Value::String(s)) => u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0),
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as u32,
        _ => 0,
    }
}

fn layer(v: &Value, kind: LayerKind) -> Option<Layer> {
    Some(Layer {
        kind,
        id: text(v, "id")?.into(),
        frame: int(v, "frame"),
        dx: int(v, "dx"),
        dy: int(v, "dy"),
        dz: int(v, "dz"),
        dd: int(v, "dd"),
        base: Param::new(text(v, "base").unwrap_or_default()),
        action: text(v, "action").map(Into::into),
        items: array(v, "items")
            .iter()
            .filter_map(|i| Some((PartKind::new(text(i, "id")?)?, Param::new(text(i, "base").unwrap_or_default()))))
            .collect(),
    })
}

fn frames(list: &[Value]) -> Frames {
    let mut out = Vec::new();
    for f in list {
        let layers: Vec<Layer> = array(f, "bodyparts")
            .iter()
            .filter_map(|b| layer(b, LayerKind::BodyPart))
            .chain(array(f, "fxs").iter().filter_map(|x| layer(x, LayerKind::Fx)))
            .collect();
        let repeats = int(f, "repeats").max(1);
        for _ in 0..repeats {
            out.push(layers.clone());
        }
    }
    Frames { frames: out }
}

impl EffectAnimation {
    pub fn parse(json: &str) -> Result<Option<Self>, serde_json::Error> {
        let root: Value = serde_json::from_str(json)?;
        Ok(Self::from_value(&root))
    }

    pub fn empty(name: &str) -> Self {
        Self { name: name.into(), ..Self::default() }
    }

    pub fn from_value(root: &Value) -> Option<Self> {
        Self::from_animations(root.get("animations")?)
    }

    pub fn from_animations(animations: &Value) -> Option<Self> {
        let (key, a) = animations.as_object()?.iter().next()?;
        let sprites = array(a, "sprites")
            .iter()
            .filter_map(|s| {
                let mut offsets = [[0; 3]; 8];
                for d in array(s, "directionList") {
                    let id = int(d, "id");
                    if (0..8).contains(&id) {
                        offsets[id as usize] = [int(d, "dx"), int(d, "dy"), int(d, "dz")];
                    }
                }
                Some(Sprite {
                    id: text(s, "id")?.into(),
                    member: text(s, "member").unwrap_or_default().into(),
                    ink: int(s, "ink"),
                    static_y: int(s, "staticY") != 0,
                    directions: int(s, "directions") != 0,
                    offsets,
                })
            })
            .collect();
        let avatar = array(a, "avatars").first().map(|v| AvatarTint {
            ink: int(v, "ink"),
            foreground: color(v, "foreground"),
            background: color(v, "background"),
        });
        let direction = array(a, "directions").iter().find(|d| d.get("offset").is_some()).map(|d| int(d, "offset"));
        let adds = array(a, "adds")
            .iter()
            .filter_map(|v| {
                let blend = match v.get("blend") {
                    Some(Value::Number(n)) => n.as_f64().unwrap_or(1.0) as f32,
                    Some(Value::String(s)) if !s.is_empty() => s.trim().parse().unwrap_or(1.0),
                    _ => 1.0,
                };
                Some(Add {
                    id: PartKind::new(text(v, "id")?)?,
                    align: BodyPart::parse(text(v, "align").unwrap_or_default())?,
                    base: text(v, "base").unwrap_or_default().into(),
                    blend: if blend > 1.0 { blend / 100.0 } else { blend },
                })
            })
            .collect();
        let overrides = array(a, "overrides")
            .iter()
            .filter_map(|o| {
                Some(Override {
                    name: text(o, "name")?.into(),
                    overrides: text(o, "override").unwrap_or_default().into(),
                    frames: frames(array(o, "frames")),
                })
            })
            .collect();
        Some(Self {
            name: text(a, "name").unwrap_or(key).into(),
            sprites,
            avatar,
            direction,
            removes: array(a, "removes").iter().filter_map(|r| PartKind::new(text(r, "id")?)).collect(),
            adds,
            reset_on_toggle: a.get("resetOnToggle").and_then(Value::as_bool).unwrap_or(false),
            frames: frames(array(a, "frames")),
            overrides,
        })
    }

    fn frame_set(&self, overriding: &str) -> Option<&Frames> {
        if overriding.is_empty() { Some(&self.frames) } else { self.overrides.iter().find(|o| &*o.name == overriding).map(|o| &o.frames) }
    }

    pub fn frame_count(&self, overriding: &str) -> usize {
        self.frame_set(overriding).map_or(0, |f| f.frames.len())
    }

    pub fn frame(&self, frame: i64, overriding: &str) -> &[Layer] {
        self.frame_set(overriding).map_or(&[], |f| f.get(frame))
    }

    pub fn overriding_action(&self, action: &str) -> Option<&str> {
        self.overrides.iter().find(|o| &*o.overrides == action).map(|o| &*o.name)
    }

    pub fn has_overrides(&self) -> bool {
        !self.overrides.is_empty()
    }

    pub fn animated_body_parts(&self, overriding: &str, mut out: impl FnMut(BodyPart)) {
        for layer in self.frame(0, overriding) {
            match layer.kind {
                LayerKind::BodyPart => {
                    if let Some(p) = BodyPart::parse(&layer.id) {
                        out(p);
                    }
                }
                LayerKind::Fx => {
                    for add in self.adds.iter().filter(|a| a.id.as_str() == &*layer.id) {
                        out(add.align);
                    }
                }
            }
        }
    }

    pub fn layer(&self, frame: i64, part: BodyPart, overriding: &str) -> Option<&Layer> {
        self.frame(frame, overriding).iter().find(|l| {
            BodyPart::parse(&l.id) == Some(part)
                || (l.kind == LayerKind::Fx && self.adds.iter().any(|a| a.align == part && a.id.as_str() == &*l.id))
        })
    }

    pub fn sprite_layer(&self, frame: i64, sprite: &str, overriding: &str) -> Option<&Layer> {
        self.frame(frame, overriding).iter().find(|l| &*l.id == sprite)
    }

    pub fn add(&self, id: PartKind) -> Option<&Add> {
        self.adds.iter().find(|a| a.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectRef(u32);

#[derive(Debug, Clone, Default)]
pub struct Effects {
    list: Vec<EffectAnimation>,
    by_name: AHashMap<Box<str>, u32>,
}

impl Effects {
    pub fn register(&mut self, animation: EffectAnimation) {
        match self.by_name.get(&animation.name) {
            Some(&i) => self.list[i as usize] = animation,
            None => {
                self.by_name.insert(animation.name.clone(), self.list.len() as u32);
                self.list.push(animation);
            }
        }
    }

    pub fn find(&self, name: &str) -> Option<EffectRef> {
        self.by_name.get(name).map(|&i| EffectRef(i))
    }

    pub fn at(&self, r: EffectRef) -> &EffectAnimation {
        &self.list[r.0 as usize]
    }

    pub fn get(&self, name: &str) -> Option<&EffectAnimation> {
        self.find(name).map(|r| self.at(r))
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct EffectMap {
    libraries: AHashMap<Box<str>, Vec<LibraryId>>,
}

impl EffectMap {
    pub fn parse(xml: &str, map: &mut FigureMap) -> Result<Self, quick_xml::Error> {
        use quick_xml::events::Event;
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut out = Self::default();
        loop {
            match reader.read_event()? {
                Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "effect" => {
                    let attr = |name: &str| {
                        e.try_get_attribute(name)
                            .ok()
                            .flatten()
                            .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
                            .map(|v| v.into_owned())
                    };
                    if let (Some(id), Some(lib)) = (attr("id"), attr("lib")) {
                        let library = map.add_library(&lib, "0");
                        out.libraries.entry(id.into()).or_default().push(library);
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(out)
    }

    pub fn libraries(&self, id: &str) -> &[LibraryId] {
        self.libraries.get(id).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.libraries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.libraries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind;

    const TORCH: &str = r#"{"animations":{"Torch":{"name":"fx.5","desc":"Torch","adds":[{"id":"ri","align":"rightitem","base":"fx5_1"}],
        "sprites":[{"id":"fx5_2","member":"std_fx5_2_1","ink":33,"directionList":[{"id":2,"dx":-18,"dy":11,"dz":1}]}],
        "frames":[{"fxs":[{"id":"fx5_2","frame":0,"action":"Default"}],"bodyparts":[{"id":"rightarm","frame":0,"action":"CarryItem"},{"id":"rightitem","frame":0,"base":"fx5_1","action":"CarryItem"}]},
                  {"repeats":2,"fxs":[{"id":"fx5_2","frame":1,"action":"Default","dd":6}]}]}}}"#;

    #[test]
    fn parses_effect_animations() {
        let a = EffectAnimation::parse(TORCH).unwrap().unwrap();
        assert_eq!(&*a.name, "fx.5");
        assert_eq!(a.frame_count(""), 3);
        assert_eq!(a.sprites[0].offset(2), [-18, 11, 1]);
        assert_eq!(a.sprites[0].ink, 33);
        assert_eq!(a.add(kind!("ri")).unwrap().align, BodyPart::RightItem);
        let layer = a.layer(0, BodyPart::RightItem, "").unwrap();
        assert_eq!((layer.base.as_str(), layer.action.as_deref()), ("fx5_1", Some("CarryItem")));
        assert_eq!(a.sprite_layer(2, "fx5_2", "").unwrap().dd, 6);
        let mut parts = Vec::new();
        a.animated_body_parts("", |p| parts.push(p));
        assert_eq!(parts, vec![BodyPart::RightArm, BodyPart::RightItem]);
    }

    #[test]
    fn parses_avatar_tints_and_effect_maps() {
        let ghost = EffectAnimation::parse(
            r#"{"animations":{"Ghost":{"name":"fx.13","avatars":[{"background":"66000000","foreground":"FFFFFFFF","ink":37}]}}}"#,
        )
        .unwrap()
        .unwrap();
        let tint = ghost.avatar.unwrap();
        assert_eq!((tint.ink, tint.tint(), tint.alpha_multiplier()), (37, 0xFFFFFF, 0.5));
        let mut figures = FigureMap::default();
        let map = EffectMap::parse(
            r#"<map><effect id="dance.1" lib="Dance1" type="dance"/><effect id="2" lib="Hoverboard" type="fx"/></map>"#,
            &mut figures,
        )
        .unwrap();
        assert_eq!(map.libraries("2").iter().map(|l| figures.name(*l)).collect::<Vec<_>>(), vec!["Hoverboard"]);
        assert!(map.libraries("9").is_empty());
    }
}
