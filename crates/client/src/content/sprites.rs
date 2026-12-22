use ahash::AHashMap;
use ui::skin::Rect;

const REGION: &str = "region";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub sheet: Box<str>,
    pub area: Rect,
}

impl Sprite {
    pub fn of_alias(target: &str, params: &serde_json::Map<String, serde_json::Value>) -> Option<Self> {
        let mut sides = params.get(REGION)?.as_str()?.split(',').map(|side| side.trim().parse::<i32>().ok());
        let (x, y, w, h) = (sides.next()??, sides.next()??, sides.next()??, sides.next()??);
        Some(Self { sheet: target.into(), area: Rect::new(x, y, w, h) })
    }
}

pub type Sprites = AHashMap<Box<str>, Sprite>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_alias_names_a_piece_of_its_sheet() {
        let params = |json: serde_json::Value| json.as_object().cloned().unwrap_or_default();
        let sprite = Sprite::of_alias("lines_png", &params(serde_json::json!({"region": "3,0,3,2"})));
        assert_eq!(sprite, Some(Sprite { sheet: "lines_png".into(), area: Rect::new(3, 0, 3, 2) }));
        assert_eq!(Sprite::of_alias("lines_png", &params(serde_json::json!({}))), None);
        assert_eq!(Sprite::of_alias("lines_png", &params(serde_json::json!({"region": "3,0"}))), None);
    }
}
