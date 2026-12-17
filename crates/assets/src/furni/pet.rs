use serde_json::Value;

use super::SizeData;

pub const ANIMATION_NOT_DEFINED: i32 = -1;
const GESTURE_DISABLED_POSTURE: &str = "ded";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PetPostures {
    postures: Vec<(Box<str>, i32)>,
    gestures: Vec<(Box<str>, i32)>,
    default_posture: Option<Box<str>>,
}

fn text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn animation_id(v: Option<&Value>) -> i32 {
    match v {
        Some(Value::Number(n)) => n.as_f64().map_or(0, |f| f.trunc() as i32),
        Some(Value::String(s)) => s.trim().parse::<f64>().map_or(0, |f| f.trunc() as i32),
        _ => 0,
    }
}

fn entries(list: Option<&Value>) -> Option<Vec<(Box<str>, i32)>> {
    let mut out: Vec<(Box<str>, i32)> = Vec::new();
    for item in list.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
        let id = text(item.get("id"))?;
        item.get("animationId")?;
        if !out.iter().any(|(k, _)| **k == *id) {
            out.push((id.into(), animation_id(item.get("animationId"))));
        }
    }
    Some(out)
}

impl PetPostures {
    pub fn parse(size: &Value) -> Option<Self> {
        let mut data = Self::default();
        let postures = size.get("postures");
        let default = postures.and_then(|p| p.get("defaultPosture")).or_else(|| size.get("defaultPosture"));
        if postures.is_some() || default.is_some() {
            data.default_posture = text(default).map(Into::into);
            data.postures = entries(postures.and_then(|p| p.get("postures")))?;
            if data.default_posture.is_none() {
                data.default_posture = data.postures.first().map(|(k, _)| k.clone());
            }
            let default = data.default_posture.as_deref()?;
            data.postures.iter().find(|(k, _)| **k == *default)?;
        }
        if size.get("gestures").is_some() {
            data.gestures = entries(size.get("gestures"))?;
        }
        Some(data)
    }

    fn posture(&self, id: &str) -> Option<i32> {
        self.postures.iter().find(|(k, _)| **k == *id).map(|(_, a)| *a)
    }

    pub fn animation_for_posture(&self, posture: &str) -> i32 {
        let id = if self.posture(posture).is_none() { self.default_posture.as_deref().unwrap_or(posture) } else { posture };
        self.posture(id).unwrap_or(0)
    }

    pub fn gesture_disabled(&self, posture: &str) -> bool {
        posture == GESTURE_DISABLED_POSTURE
    }

    pub fn animation_for_gesture(&self, gesture: &str) -> i32 {
        self.gestures.iter().find(|(k, _)| **k == *gesture).map_or(ANIMATION_NOT_DEFINED, |(_, a)| *a)
    }

    pub fn posture_for_animation(&self, index: i32, use_default: bool) -> Option<&str> {
        match usize::try_from(index).ok().and_then(|i| self.postures.get(i)) {
            Some((k, _)) => Some(k),
            None if use_default => self.default_posture.as_deref(),
            None => None,
        }
    }

    pub fn gesture_for_animation(&self, index: i32) -> Option<&str> {
        usize::try_from(index).ok().and_then(|i| self.gestures.get(i)).map(|(k, _)| &**k)
    }

    pub fn gesture_for_animation_id(&self, id: i32) -> Option<&str> {
        self.gestures.iter().find(|(_, a)| *a == id).map(|(k, _)| &**k)
    }

    pub fn posture_count(&self) -> usize {
        self.postures.len()
    }

    pub fn gesture_count(&self) -> usize {
        self.gestures.len()
    }
}

pub fn layer_id_for_tag(size: &SizeData, tag: &str) -> i32 {
    size.layers.iter().rposition(|l| l.tag.as_deref() == Some(tag)).map_or(-1, |i| i as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_tags_map_to_layer_ids() {
        let json = r#"{"visualizationType":"pet_animated","visualizations":[{"size":64,"layerCount":3,"angle":45,
            "layers":{"0":{"tag":"body"},"1":{"tag":"head"},"2":{"tag":"head"}}}]}"#;
        let model = super::super::FurniModel::from_json(serde_json::from_str(json).unwrap()).unwrap();
        let size = model.size(64).unwrap();
        assert_eq!((layer_id_for_tag(size, "body"), layer_id_for_tag(size, "head"), layer_id_for_tag(size, "tail")), (0, 2, -1));
    }

    fn postures(json: &str) -> Option<PetPostures> {
        PetPostures::parse(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn posture_and_gesture_selection() {
        let p = postures(
            r#"{"postures":{"postures":[{"id":"std","animationId":0},{"id":"sit","animationId":10},{"id":"std","animationId":9}]},
                "gestures":[{"id":"sml","animationId":27},{"id":"sad","animationId":26}]}"#,
        )
        .unwrap();
        assert_eq!(p.animation_for_posture("sit"), 10);
        assert_eq!(p.animation_for_posture("std"), 0);
        assert_eq!(p.animation_for_posture("swim"), 0, "unknown postures fall back to the default posture");
        assert_eq!(p.animation_for_gesture("sad"), 26);
        assert_eq!(p.animation_for_gesture("wav"), ANIMATION_NOT_DEFINED);
        assert_eq!(p.posture_for_animation(1, false), Some("sit"));
        assert_eq!(p.posture_for_animation(7, true), Some("std"));
        assert_eq!(p.posture_for_animation(7, false), None);
        assert_eq!(p.gesture_for_animation_id(27), Some("sml"));
        assert!(p.gesture_disabled("ded"));
        assert_eq!((p.posture_count(), p.gesture_count()), (2, 2));
    }

    #[test]
    fn explicit_default_posture_must_exist() {
        let p = postures(r#"{"postures":{"defaultPosture":"sit","postures":[{"id":"std","animationId":0},{"id":"sit","animationId":4}]}}"#);
        assert_eq!(p.unwrap().animation_for_posture("jmp"), 4);
        assert_eq!(postures(r#"{"postures":{"defaultPosture":"lay","postures":[{"id":"std","animationId":0}]}}"#), None);
        assert_eq!(postures(r#"{"postures":{}}"#), None);
        assert_eq!(postures(r#"{}"#), Some(PetPostures::default()));
        assert_eq!(PetPostures::default().animation_for_posture("std"), 0);
    }
}
