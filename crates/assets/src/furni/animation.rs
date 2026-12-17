use serde_json::Value;

use super::{num, sorted};

pub const TRANSITION_TO: u32 = 1_000_000;
pub const TRANSITION_FROM: u32 = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectionalOffset {
    pub direction: i32,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frame {
    pub id: i32,
    pub x: i16,
    pub y: i16,
    pub random_x: i32,
    pub random_y: i32,
    pub offsets: Option<Box<[DirectionalOffset]>>,
}

impl Frame {
    pub fn offset_x(&self, direction: i32) -> i32 {
        self.offsets.as_deref().and_then(|o| o.iter().rev().find(|d| d.direction == direction)).map_or(self.x as i32, |d| d.x)
    }

    pub fn offset_y(&self, direction: i32) -> i32 {
        self.offsets.as_deref().and_then(|o| o.iter().rev().find(|d| d.direction == direction)).map_or(self.y as i32, |d| d.y)
    }

    fn merges_into(&self, next: &Frame) -> bool {
        self.id == next.id
            && self.offsets.is_none()
            && self.x == next.x
            && self.y == next.y
            && self.random_x == 0
            && next.random_x == 0
            && self.random_y == 0
            && next.random_y == 0
    }
}

#[derive(Debug, Clone, Default)]
pub struct Sequence {
    pub loop_count: u32,
    pub random: bool,
    pub frames: Vec<Frame>,
}

impl Sequence {
    pub fn frame_count(&self) -> u32 {
        self.frames.len() as u32 * self.loop_count
    }

    pub fn group_frame(&self, index: usize) -> &Frame {
        let mut end = index;
        while end + 1 < self.frames.len() && self.frames[end].merges_into(&self.frames[end + 1]) {
            end += 1;
        }
        &self.frames[end]
    }

    pub fn remaining_repeats(&self, index: usize) -> u32 {
        let mut end = index;
        while end + 1 < self.frames.len() && self.frames[end].merges_into(&self.frames[end + 1]) {
            end += 1;
        }
        (end - index + 1) as u32
    }
}

#[derive(Debug, Clone)]
pub struct AnimationLayer {
    pub layer: u8,
    pub loop_count: i32,
    pub frame_repeat: u32,
    pub random: bool,
    pub sequences: Vec<Sequence>,
}

#[derive(Debug, Clone)]
pub struct Animation {
    pub id: u32,
    pub random_start: bool,
    pub immediate_changes: Vec<i32>,
    pub layers: Vec<AnimationLayer>,
}

impl Animation {
    pub fn frame_count(&self) -> u32 {
        self.layers.iter().map(AnimationLayer::total_frames).max().unwrap_or(0)
    }

    pub fn layer(&self, id: usize) -> Option<&AnimationLayer> {
        self.layers.iter().find(|l| l.layer as usize == id)
    }
}

impl AnimationLayer {
    pub fn total_frames(&self) -> u32 {
        self.sequences.iter().map(Sequence::frame_count).sum()
    }

    pub fn frame(&self, counter: u32) -> Option<(&Frame, bool)> {
        let total = self.total_frames();
        if total == 0 {
            return None;
        }
        let t = counter / self.frame_repeat;
        let finished = (self.loop_count > 0 && t / total >= self.loop_count as u32) || (self.loop_count <= 0 && total == 1);
        let mut index = if finished { total - 1 } else { t % total };
        for s in &self.sequences {
            let span = s.frame_count();
            if index < span {
                return Some((&s.frames[(index % s.frames.len() as u32) as usize], finished));
            }
            index -= span;
        }
        None
    }
}

fn js_int(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()).map(|f| f.trunc() as i64),
        Value::String(s) if s.is_empty() => None,
        Value::String(s) => {
            let t = s.trim_start();
            let (sign, digits) = match t.as_bytes().first() {
                Some(b'-') => (-1, &t[1..]),
                Some(b'+') => (1, &t[1..]),
                _ => (1, t),
            };
            let end = digits.bytes().take_while(u8::is_ascii_digit).count();
            digits[..end].parse::<i64>().ok().map(|n| n * sign)
        }
        _ => None,
    }
}

fn nonzero_attribute(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) if s.is_empty() => false,
        other => js_int(other).is_none_or(|n| n != 0),
    }
}

fn int_attribute(v: Option<&Value>, default: i64) -> i64 {
    match v {
        None | Some(Value::Null) => default,
        Some(Value::String(s)) if s.is_empty() => default,
        other => js_int(other).unwrap_or(0),
    }
}

fn offsets(v: Option<&Value>) -> Option<Box<[DirectionalOffset]>> {
    let list: Vec<DirectionalOffset> = sorted(v)
        .into_iter()
        .filter(|(_, o)| o.get("direction").is_some())
        .map(|(_, o)| DirectionalOffset {
            direction: int_attribute(o.get("direction"), 0) as i32,
            x: int_attribute(o.get("x"), 0) as i32,
            y: int_attribute(o.get("y"), 0) as i32,
        })
        .collect();
    (!list.is_empty()).then(|| list.into_boxed_slice())
}

fn parse_frame(fv: &Value) -> Frame {
    Frame {
        id: num(fv.get("id")).unwrap_or(0.0) as i32,
        x: num(fv.get("x")).unwrap_or(0.0) as i16,
        y: num(fv.get("y")).unwrap_or(0.0) as i16,
        random_x: int_attribute(fv.get("randomX"), 0) as i32,
        random_y: int_attribute(fv.get("randomY"), 0) as i32,
        offsets: offsets(fv.get("offsets")),
    }
}

fn immediate_changes(v: Option<&Value>) -> Vec<i32> {
    let text = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    for part in text.split(',') {
        if let Some(n) = js_int(Some(&Value::String(part.to_string())))
            && !out.contains(&(n as i32))
        {
            out.push(n as i32);
        }
    }
    out
}

fn parse_animation(id: u32, v: &Value) -> Animation {
    let layers = sorted(v.get("layers"))
        .into_iter()
        .map(|(layer, lv)| AnimationLayer {
            layer: layer as u8,
            loop_count: num(lv.get("loopCount")).unwrap_or(1.0) as i32,
            frame_repeat: num(lv.get("frameRepeat")).unwrap_or(1.0).max(1.0) as u32,
            random: nonzero_attribute(lv.get("random")),
            sequences: sorted(lv.get("frameSequences"))
                .into_iter()
                .map(|(_, sv)| Sequence {
                    loop_count: num(sv.get("loopCount")).unwrap_or(1.0).max(1.0) as u32,
                    random: nonzero_attribute(sv.get("random")),
                    frames: sorted(sv.get("frames")).into_iter().map(|(_, fv)| parse_frame(fv)).collect(),
                })
                .collect(),
        })
        .collect();
    Animation {
        id,
        random_start: v.get("randomStart") == Some(&Value::Bool(true)),
        immediate_changes: immediate_changes(v.get("immediateChangeFrom")),
        layers,
    }
}

pub(super) fn parse_animations(v: Option<&Value>) -> Vec<Animation> {
    let mut animations: Vec<Animation> = Vec::new();
    let mut entries: Vec<(i32, &Value)> = match v {
        Some(Value::Object(m)) => m.iter().filter_map(|(k, v)| Some((k.trim().parse().ok()?, v))).collect(),
        _ => sorted(v).into_iter().map(|(k, v)| (k as i32, v)).collect(),
    };
    entries.sort_by_key(|(k, _)| *k);
    for (id, av) in entries {
        let id = id as u32;
        let id = if let Some(from) = num(av.get("transitionFrom")) {
            TRANSITION_FROM.wrapping_add(from as u32)
        } else if let Some(to) = num(av.get("transitionTo")) {
            TRANSITION_TO.wrapping_add(to as u32)
        } else {
            id
        };
        if !animations.iter().any(|a| a.id == id) {
            animations.push(parse_animation(id, av));
        }
    }
    animations
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sequence(json: &str) -> Sequence {
        let v: Value = serde_json::from_str(json).unwrap();
        Sequence { loop_count: 1, random: false, frames: sorted(Some(&v)).into_iter().map(|(_, f)| parse_frame(f)).collect() }
    }

    #[test]
    fn identical_frames_merge_like_the_reference() {
        let s = sequence(r#"{"0":{"id":1},"1":{"id":1},"2":{"id":1},"3":{"id":2},"4":{"id":2,"randomX":3}}"#);
        assert_eq!(s.remaining_repeats(0), 3);
        assert_eq!(s.remaining_repeats(1), 2);
        assert_eq!(s.remaining_repeats(3), 1);
        assert_eq!(s.group_frame(4).random_x, 3);
    }

    #[test]
    fn directional_offsets_fall_back_to_the_frame_offset() {
        let s = sequence(r#"{"0":{"id":0,"x":4,"y":5,"offsets":{"0":{"direction":2,"x":-1},"1":{"direction":4,"x":7,"y":8}}}}"#);
        let f = &s.frames[0];
        assert_eq!((f.offset_x(2), f.offset_y(2)), (-1, 0));
        assert_eq!((f.offset_x(4), f.offset_y(4)), (7, 8));
        assert_eq!((f.offset_x(0), f.offset_y(0)), (4, 5));
    }

    #[test]
    fn attribute_flags_follow_parse_int() {
        for (v, want) in [("1", true), ("0", false), ("\"true\"", true), ("true", true), ("\"\"", false), ("\"2x\"", true)] {
            let value: Value = serde_json::from_str(v).unwrap();
            assert_eq!(nonzero_attribute(Some(&value)), want, "{v}");
        }
        let a = parse_animations(Some(&serde_json::json!({"3":{"transitionTo":1,"transitionFrom":2,"immediateChangeFrom":"4,5,4"}})));
        assert_eq!((a[0].id, a[0].immediate_changes.clone()), (TRANSITION_FROM + 2, vec![4, 5]));
    }
}
