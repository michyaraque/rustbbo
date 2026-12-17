use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FurniJson {
    #[serde(default)]
    pub logic_type: Option<String>,
    #[serde(default)]
    pub visualization_type: Option<String>,
    #[serde(default)]
    pub logic: Option<Value>,
    #[serde(default)]
    pub visualizations: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ink {
    #[default]
    Normal,
    Add,
    Subtract,
    Darken,
    Difference,
    Multiply,
    Invert,
    Screen,
}

impl Ink {
    fn parse(v: Option<&Value>) -> Self {
        match v.and_then(Value::as_str).map(str::to_ascii_uppercase).as_deref() {
            Some("ADD") => Self::Add,
            Some("SUBTRACT") => Self::Subtract,
            Some("DARKEN") => Self::Darken,
            Some("DIFFERENCE") => Self::Difference,
            Some("MULTIPLY") => Self::Multiply,
            Some("INVERT") => Self::Invert,
            Some("SCREEN") => Self::Screen,
            _ => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub depth: f32,
    pub x: i16,
    pub y: i16,
    pub alpha: u8,
    pub ink: Ink,
    pub ignore_mouse: bool,
    pub tag: Option<Box<str>>,
}

impl Default for Layer {
    fn default() -> Self {
        Self { depth: 0.0, x: 0, y: 0, alpha: 255, ink: Ink::Normal, ignore_mouse: false, tag: None }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Frame {
    pub id: i32,
    pub x: i16,
    pub y: i16,
}

#[derive(Debug, Clone, Default)]
pub struct Sequence {
    pub loop_count: u32,
    pub frames: Vec<Frame>,
}

#[derive(Debug, Clone)]
pub struct AnimationLayer {
    pub layer: u8,
    pub loop_count: i32,
    pub frame_repeat: u32,
    pub sequences: Vec<Sequence>,
}

#[derive(Debug, Clone)]
pub struct Animation {
    pub id: u32,
    pub layers: Vec<AnimationLayer>,
}

#[derive(Debug, Clone, Default)]
pub struct SizeData {
    pub size: u16,
    pub angle: u16,
    pub layers: Vec<Layer>,
    pub directions: Vec<(u16, Vec<Layer>)>,
    pub colors: Vec<(u16, Vec<(u8, u32)>)>,
    pub animations: Vec<Animation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualizationKind {
    Static,
    Animated,
    Pet,
    Room,
    Other,
}

#[derive(Debug, Clone)]
pub struct FurniModel {
    pub logic_type: Box<str>,
    pub kind: VisualizationKind,
    pub dimensions: [f32; 3],
    pub directions: Vec<u16>,
    pub sizes: Vec<SizeData>,
    pub sound_sample: Option<SoundSample>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundSample {
    pub id: i32,
    pub no_pitch: bool,
}

fn sound_sample(logic: Option<&Value>) -> Option<SoundSample> {
    let sample = logic?.get("soundSample")?;
    let id = sample.get("id")?.as_f64().filter(|v| v.is_finite())?.trunc() as i32;
    Some(SoundSample { id, no_pitch: sample.get("noPitch").and_then(Value::as_bool) == Some(true) })
}

pub const TRANSITION_TO: u32 = 1_000_000;
pub const TRANSITION_FROM: u32 = 2_000_000;

fn num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(*b as u8 as f64),
        _ => None,
    }
}

fn flag(v: Option<&Value>) -> bool {
    num(v).is_some_and(|n| n != 0.0) || v.and_then(Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case("true"))
}

fn sorted(v: Option<&Value>) -> Vec<(u32, &Value)> {
    let mut out: Vec<(u32, &Value)> = match v {
        Some(Value::Object(m)) => m.iter().filter_map(|(k, v)| Some((k.trim().parse().ok()?, v))).collect(),
        Some(Value::Array(a)) => a.iter().enumerate().map(|(i, v)| (i as u32, v)).collect(),
        _ => Vec::new(),
    };
    out.sort_by_key(|(k, _)| *k);
    out
}

fn apply_layer(base: &Layer, v: &Value) -> Layer {
    let mut l = base.clone();
    if let Some(z) = num(v.get("z")) {
        l.depth = (z / -1000.0) as f32;
    }
    if let Some(x) = num(v.get("x")) {
        l.x = x as i16;
    }
    if let Some(y) = num(v.get("y")) {
        l.y = y as i16;
    }
    if let Some(a) = num(v.get("alpha")) {
        l.alpha = a.clamp(0.0, 255.0) as u8;
    }
    if v.get("ink").is_some() {
        l.ink = Ink::parse(v.get("ink"));
    }
    if v.get("ignoreMouse").is_some() {
        l.ignore_mouse = flag(v.get("ignoreMouse"));
    }
    if let Some(t) = v.get("tag").and_then(Value::as_str).filter(|t| !t.is_empty()) {
        l.tag = Some(t.into());
    }
    l
}

fn parse_animation(id: u32, v: &Value) -> Animation {
    let layers = sorted(v.get("layers"))
        .into_iter()
        .map(|(layer, lv)| AnimationLayer {
            layer: layer as u8,
            loop_count: num(lv.get("loopCount")).unwrap_or(1.0) as i32,
            frame_repeat: num(lv.get("frameRepeat")).unwrap_or(1.0).max(1.0) as u32,
            sequences: sorted(lv.get("frameSequences"))
                .into_iter()
                .map(|(_, sv)| Sequence {
                    loop_count: num(sv.get("loopCount")).unwrap_or(1.0).max(1.0) as u32,
                    frames: sorted(sv.get("frames"))
                        .into_iter()
                        .map(|(_, fv)| Frame {
                            id: num(fv.get("id")).unwrap_or(0.0) as i32,
                            x: num(fv.get("x")).unwrap_or(0.0) as i16,
                            y: num(fv.get("y")).unwrap_or(0.0) as i16,
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    Animation { id, layers }
}

fn parse_size(v: &Value) -> Option<SizeData> {
    let size = num(v.get("size"))? as u16;
    let count = num(v.get("layerCount")).unwrap_or(0.0).clamp(0.0, 26.0) as usize;
    let mut layers = vec![Layer::default(); count];
    for (id, lv) in sorted(v.get("layers")) {
        if let Some(l) = layers.get_mut(id as usize) {
            *l = apply_layer(l, lv);
        }
    }
    let directions = sorted(v.get("directions"))
        .into_iter()
        .map(|(id, dv)| {
            let mut own = layers.clone();
            for (lid, lv) in sorted(dv.get("layers")) {
                if let Some(l) = own.get_mut(lid as usize) {
                    *l = apply_layer(l, lv);
                }
            }
            (id as u16, own)
        })
        .collect();
    let colors = sorted(v.get("colors"))
        .into_iter()
        .map(|(id, cv)| {
            let entries =
                sorted(cv.get("layers")).into_iter().filter_map(|(lid, lv)| Some((lid as u8, num(lv.get("color"))? as u32))).collect();
            (id as u16, entries)
        })
        .collect();
    let mut animations = Vec::new();
    for (id, av) in sorted(v.get("animations")) {
        if let Some(to) = num(av.get("transitionTo")) {
            animations.push(parse_animation(TRANSITION_TO + to as u32, av));
        } else if let Some(from) = num(av.get("transitionFrom")) {
            animations.push(parse_animation(TRANSITION_FROM + from as u32, av));
        } else {
            animations.push(parse_animation(id, av));
        }
    }
    Some(SizeData { size, angle: num(v.get("angle")).unwrap_or(45.0).max(1.0) as u16, layers, directions, colors, animations })
}

impl FurniModel {
    pub fn from_json(json: FurniJson) -> Option<Self> {
        let vis = json.visualization_type?;
        let kind = match vis.as_str() {
            "furniture_static"
            | "furniture_label"
            | "furniture_region"
            | "furniture_gift_wrapped"
            | "furniture_billboard"
            | "furniture_background"
            | "furniture_stickie" => VisualizationKind::Static,
            "pet_animated" => VisualizationKind::Pet,
            "room" => VisualizationKind::Room,
            v if v.starts_with("furniture_") || v == "tile_cursor" => VisualizationKind::Animated,
            _ => VisualizationKind::Other,
        };
        let sound_sample = sound_sample(json.logic.as_ref());
        let model = json.logic.as_ref().and_then(|l| l.get("model"));
        let dims = model.and_then(|m| m.get("dimensions"));
        let dim = |k| dims.and_then(|d| num(d.get(k))).unwrap_or(1.0) as f32;
        let directions = model
            .and_then(|m| m.get("directions"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|d| num(Some(d)).map(|d| d as u16)).collect())
            .unwrap_or_default();
        let mut sizes: Vec<SizeData> = json.visualizations.unwrap_or_default().iter().filter_map(parse_size).collect();
        sizes.sort_by_key(|s| s.size);
        Some(Self {
            logic_type: json.logic_type.unwrap_or_default().into(),
            kind,
            dimensions: [dim("x"), dim("y"), dim("z")],
            directions,
            sizes,
            sound_sample,
        })
    }

    pub fn icon(&self) -> Option<&SizeData> {
        self.sizes.iter().find(|s| s.size == 1)
    }

    pub fn size(&self, scale: u16) -> Option<&SizeData> {
        let mut best: Option<&SizeData> = None;
        for s in self.sizes.iter().filter(|s| s.size > 1) {
            best = match best {
                None => Some(s),
                Some(b) => {
                    let ratio = |a: u16| {
                        if a > scale { a as f32 / scale as f32 } else { scale as f32 / a as f32 }
                    };
                    if ratio(s.size) < ratio(b.size) { Some(s) } else { Some(b) }
                }
            };
        }
        best
    }

    pub fn heap_bytes(&self) -> usize {
        self.sizes
            .iter()
            .map(|s| {
                (s.layers.len() + s.directions.iter().map(|d| d.1.len()).sum::<usize>()) * std::mem::size_of::<Layer>()
                    + s.animations.iter().flat_map(|a| &a.layers).flat_map(|l| &l.sequences).map(|q| q.frames.len() * 8).sum::<usize>()
            })
            .sum()
    }
}

pub fn rotate_direction(allowed: &[i32], current: i32, forward: bool) -> i32 {
    if allowed.is_empty() {
        return current;
    }
    let n = allowed.len();
    let index = allowed.iter().position(|&d| d == current).unwrap_or_else(|| allowed.iter().take_while(|&&d| current > d).count() % n);
    allowed[if forward { (index + 1) % n } else { (index + n - 1) % n }]
}

impl SizeData {
    pub fn allowed_degrees(&self) -> Vec<i32> {
        let mut degrees: Vec<i32> = self.directions.iter().map(|(d, _)| *d as i32 * self.angle as i32).collect();
        degrees.sort_unstable();
        degrees.dedup();
        degrees
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn direction(&self, degrees: i32) -> u16 {
        let angle = self.angle as i32;
        let wanted = ((degrees % 360 + 360 + angle / 2) % 360 / angle) as u16;
        if self.directions.iter().any(|(d, _)| *d == wanted) {
            return wanted;
        }
        let t = degrees.rem_euclid(360);
        let mut best: Option<(i32, u16)> = None;
        for &(d, _) in &self.directions {
            let mut delta = (d as i32 * angle - t + 360).rem_euclid(360);
            if delta > 180 {
                delta = 360 - delta;
            }
            if best.is_none_or(|(b, _)| delta < b) {
                best = Some((delta, d));
            }
        }
        best.map_or(0, |(_, d)| d)
    }

    pub fn layer(&self, direction: u16, index: usize) -> Option<&Layer> {
        self.directions.iter().find(|(d, _)| *d == direction).map(|(_, l)| l).unwrap_or(&self.layers).get(index)
    }

    pub fn color(&self, color_id: u16, layer: usize) -> u32 {
        self.colors
            .iter()
            .find(|(id, _)| *id == color_id)
            .and_then(|(_, c)| c.iter().find(|(l, _)| *l as usize == layer))
            .map_or(0xFFFFFF, |(_, c)| *c)
    }

    pub fn animation(&self, id: u32) -> Option<&Animation> {
        self.animations.iter().find(|a| a.id == id)
    }
}

impl AnimationLayer {
    pub fn total_frames(&self) -> u32 {
        self.sequences.iter().map(|s| s.frames.len() as u32 * s.loop_count).sum()
    }

    pub fn frame(&self, counter: u32) -> Option<(Frame, bool)> {
        let total = self.total_frames();
        if total == 0 {
            return None;
        }
        let t = counter / self.frame_repeat;
        let finished = (self.loop_count > 0 && t / total >= self.loop_count as u32) || (self.loop_count <= 0 && total == 1);
        let mut index = if finished { total - 1 } else { t % total };
        for s in &self.sequences {
            let span = s.frames.len() as u32 * s.loop_count;
            if index < span {
                return Some((s.frames[(index % s.frames.len() as u32) as usize], finished));
            }
            index -= span;
        }
        None
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn rotation_cycles_through_allowed_directions() {
        let allowed = [90, 180, 270, 360];
        assert_eq!(rotate_direction(&allowed, 90, true), 180);
        assert_eq!(rotate_direction(&allowed, 90, false), 360);
        assert_eq!(rotate_direction(&allowed, 135, true), 270);
        assert_eq!(rotate_direction(&[], 45, true), 45);
    }

    use super::*;

    fn model(json: &str) -> FurniModel {
        FurniModel::from_json(serde_json::from_str(json).unwrap()).unwrap()
    }

    #[test]
    fn sound_sample_from_logic() {
        let m = model(
            r#"{"logicType":"furniture_soundblock","visualizationType":"furniture_animated",
                "logic":{"model":{"dimensions":{"x":1,"y":1,"z":1}},"soundSample":{"id":12,"noPitch":true}}}"#,
        );
        assert_eq!(m.sound_sample, Some(SoundSample { id: 12, no_pitch: true }));
        let plain = model(r#"{"logicType":"furniture_soundblock","visualizationType":"furniture_animated","logic":{"soundSample":{}}}"#);
        assert_eq!(plain.sound_sample, None);
    }

    #[test]
    fn layers_directions_and_colors() {
        let m = model(
            r#"{"logicType":"furniture_basic","visualizationType":"furniture_static",
                "logic":{"model":{"dimensions":{"x":1,"y":2,"z":1.5},"directions":[0,90,180,270]}},
                "visualizations":[{"size":32,"layerCount":1,"angle":45,"directions":{"0":{}}},
                  {"angle":45,"layerCount":4,"size":64,"layers":{"1":{"z":-30,"ink":"ADD","ignoreMouse":true}},
                   "directions":{"0":{"layers":{"0":{"z":30}}},"2":{},"4":{},"6":{}},
                   "colors":{"2":{"layers":{"2":{"color":5395026}}}}},
                  {"size":1,"layerCount":1,"angle":360}]}"#,
        );
        assert_eq!(m.dimensions, [1.0, 2.0, 1.5]);
        assert_eq!(m.directions, vec![0, 90, 180, 270]);
        let s = m.size(64).unwrap();
        assert_eq!(m.size(32).unwrap().size, 32);
        assert_eq!(m.size(48).unwrap().size, 64);
        assert_eq!(s.layer_count(), 4);
        assert_eq!(s.direction(90), 2);
        assert_eq!(s.direction(45), 0, "1 is not defined; ties keep the first");
        assert_eq!(s.direction(80), 2);
        assert_eq!(s.layer(0, 0).unwrap().depth, -0.03);
        assert_eq!(s.layer(2, 0).unwrap().depth, 0.0);
        let l1 = s.layer(2, 1).unwrap();
        assert_eq!((l1.depth, l1.ink, l1.ignore_mouse), (0.03, Ink::Add, true));
        assert_eq!(s.color(2, 2), 5395026);
        assert_eq!(s.color(2, 1), 0xFFFFFF);
        assert_eq!(m.kind, VisualizationKind::Static);
    }

    #[test]
    fn animation_frames_loop_and_finish() {
        let m = model(
            r#"{"visualizationType":"furniture_animated","visualizations":[{"size":64,"layerCount":1,
                "animations":{"1":{"layers":{"0":{"loopCount":0,"frameRepeat":2,"frameSequences":{"0":{"frames":{"0":{"id":0},"1":{"id":1},"2":{"id":2}}}}}}},
                              "2":{"transitionTo":1,"layers":{"0":{"frameSequences":{"0":{"frames":{"0":{"id":5},"1":{"id":6}}}}}}}}}]}"#,
        );
        let s = m.size(64).unwrap();
        let looped = &s.animation(1).unwrap().layers[0];
        let ids: Vec<i32> = (0..8).map(|c| looped.frame(c).unwrap().0.id).collect();
        assert_eq!(ids, vec![0, 0, 1, 1, 2, 2, 0, 0]);
        let once = &s.animation(TRANSITION_TO + 1).unwrap().layers[0];
        assert_eq!(once.frame(1).unwrap().0.id, 6);
        assert_eq!(once.frame(9), Some((Frame { id: 6, x: 0, y: 0 }, true)));
        assert_eq!(m.kind, VisualizationKind::Animated);
    }
}
