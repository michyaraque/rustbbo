use serde_json::Value;

use crate::data::BodyPart;

#[derive(Debug, Clone, PartialEq)]
pub struct Override {
    pub part: BodyPart,
    pub frame: u8,
    pub action: Box<str>,
    pub dx: i32,
    pub dy: i32,
    pub dd: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectAnimation {
    pub frames: Vec<Vec<Override>>,
}

fn part(id: &str) -> Option<BodyPart> {
    Some(match id {
        "top" => BodyPart::Top,
        "bottom" => BodyPart::Bottom,
        "behind" => BodyPart::Behind,
        "torso" => BodyPart::Torso,
        "leftitem" => BodyPart::LeftItem,
        "rightitem" => BodyPart::RightItem,
        "leftarm" => BodyPart::LeftArm,
        "petl" => BodyPart::PetL,
        "rightarm" => BodyPart::RightArm,
        "petr" => BodyPart::PetR,
        "head" => BodyPart::Head,
        _ => return None,
    })
}

impl EffectAnimation {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        let root: Value = serde_json::from_str(json)?;
        let first = root.get("animations").and_then(Value::as_object).and_then(|a| a.values().next());
        let int = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0) as i32;
        let frames = first
            .and_then(|a| a.get("frames"))
            .and_then(Value::as_array)
            .map(|frames| {
                frames
                    .iter()
                    .map(|f| {
                        f.get("bodyparts")
                            .and_then(Value::as_array)
                            .map(|parts| {
                                parts
                                    .iter()
                                    .filter_map(|p| {
                                        Some(Override {
                                            part: part(p.get("id")?.as_str()?)?,
                                            frame: int(p, "frame").max(0) as u8,
                                            action: p.get("action").and_then(Value::as_str).unwrap_or("Default").into(),
                                            dx: int(p, "dx"),
                                            dy: int(p, "dy"),
                                            dd: int(p, "dd"),
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self { frames })
    }

    pub fn frame(&self, counter: u32) -> &[Override] {
        if self.frames.is_empty() {
            return &[];
        }
        &self.frames[counter as usize % self.frames.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dance_frames() {
        let e = EffectAnimation::parse(
            r#"{"animations":{"Dance 1":{"frames":[{"bodyparts":[{"id":"head","frame":0,"action":"Default","dx":0,"dy":-1,"dd":1}]},{"bodyparts":[]}]}}}"#,
        )
        .unwrap();
        assert_eq!(e.frames.len(), 2);
        assert_eq!(e.frame(2)[0], Override { part: BodyPart::Head, frame: 0, action: "Default".into(), dx: 0, dy: -1, dd: 1 });
        assert!(e.frame(1).is_empty());
    }
}
