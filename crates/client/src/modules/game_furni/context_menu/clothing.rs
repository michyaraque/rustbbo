use avatar::figure::{FigureData, SetGender};
use avatar::kind::PartKind;

use crate::imaging::figure_container::{EditorFigure, Gender};

pub const FIGURE_PURCHASABLE_SET: i32 = 23;
const PENDING_TIMEOUT_MS: f64 = 5000.0;

fn leading_int(text: &str) -> Option<u32> {
    let text = text.trim_start();
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    text[..end].parse().ok()
}

fn fits(set: SetGender, gender: &str) -> bool {
    match set {
        SetGender::Unisex => true,
        SetGender::Male => gender.eq_ignore_ascii_case("M"),
        SetGender::Female => gender.eq_ignore_ascii_case("F"),
    }
}

pub fn wearable_sets(params: &str, figures: &FigureData, gender: &str) -> Vec<(PartKind, u32)> {
    params
        .split(',')
        .filter_map(leading_int)
        .filter_map(|id| figures.find_set(id).filter(|(_, set)| fits(set.gender, gender)).map(|(kind, _)| (kind, id)))
        .collect()
}

pub fn dressed(figure: &str, gender: &str, sets: &[(PartKind, u32)]) -> String {
    let mut container = EditorFigure::new(figure, Gender::or_male(gender));
    for &(kind, id) in sets {
        let colors = container.stored_colors(kind).unwrap_or_default().to_vec();
        container.save_part(kind, id as i32, colors);
    }
    container.figure_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub furni_class: String,
    pub figure: String,
    pub gender: String,
    pub at_ms: f64,
}

impl Pending {
    pub fn fresh(&self, now_ms: f64) -> bool {
        now_ms - self.at_ms <= PENDING_TIMEOUT_MS
    }

    pub fn bound_by(&self, bound: &[String]) -> bool {
        bound.contains(&self.furni_class)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIGURES: &str = r#"{"figuredata":{"colors":{"palette":[]},"sets":{"settype":[
        {"type":"ch","paletteid":3,"set":[{"id":3001,"gender":"F","club":0,"colorable":1,"selectable":1,"part":[]},{"id":3002,"gender":"U","club":0,"colorable":1,"selectable":1,"part":[]}]},
        {"type":"ha","paletteid":3,"set":[{"id":4001,"gender":"M","club":0,"colorable":1,"selectable":1,"part":[]}]}]}}}"#;

    #[test]
    fn keeps_only_the_sets_made_for_the_wearer() {
        let figures = FigureData::parse_json(FIGURES).unwrap();
        let ch = PartKind::new("ch").unwrap();
        let ha = PartKind::new("ha").unwrap();
        assert_eq!(wearable_sets("3001, 3002,4001,999", &figures, "M"), vec![(ch, 3002), (ha, 4001)]);
        assert_eq!(wearable_sets("3001", &figures, "F"), vec![(ch, 3001)]);
        assert!(wearable_sets("", &figures, "F").is_empty());
    }

    #[test]
    fn dressing_replaces_the_part_and_keeps_its_colours() {
        let ch = PartKind::new("ch").unwrap();
        let ha = PartKind::new("ha").unwrap();
        let figure = dressed("hd-180-1.ch-215-66.lg-270-82", "M", &[(ch, 3002), (ha, 4001)]);
        assert_eq!(figure, "hd-180-1.ch-3002-66.lg-270-82.ha-4001");
    }

    #[test]
    fn a_pending_request_waits_five_seconds_for_its_furni() {
        let pending = Pending { furni_class: "clothing_cap".into(), figure: String::new(), gender: "M".into(), at_ms: 1000.0 };
        assert!(pending.fresh(6000.0) && !pending.fresh(6001.0));
        assert!(pending.bound_by(&["other".into(), "clothing_cap".into()]));
        assert!(!pending.bound_by(&[]));
    }
}
