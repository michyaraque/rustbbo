use avatar::figure::{FigureData, SetGender};
use avatar::kind::PartKind;

pub const FIGURE_PURCHASABLE_SET: i32 = 23;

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

#[cfg(test)]
mod tests {
    use super::*;

    const FIGURES: &str = r#"<figuredata><colors></colors><sets>
        <settype type="ch" paletteid="3">
            <set id="3001" gender="F" club="0" colorable="1" selectable="1"/>
            <set id="3002" gender="U" club="0" colorable="1" selectable="1"/></settype>
        <settype type="ha" paletteid="3">
            <set id="4001" gender="M" club="0" colorable="1" selectable="1"/></settype></sets></figuredata>"#;

    #[test]
    fn keeps_only_the_sets_made_for_the_wearer() {
        let figures = FigureData::parse(FIGURES).unwrap();
        let ch = PartKind::new("ch").unwrap();
        let ha = PartKind::new("ha").unwrap();
        assert_eq!(wearable_sets("3001, 3002,4001,999", &figures, "M"), vec![(ch, 3002), (ha, 4001)]);
        assert_eq!(wearable_sets("3001", &figures, "F"), vec![(ch, 3001)]);
        assert!(wearable_sets("", &figures, "F").is_empty());
    }
}
