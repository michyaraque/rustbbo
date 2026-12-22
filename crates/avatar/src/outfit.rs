use crate::figure::{FigureData, FigureEntry, SetGender};
use crate::kind::PartKind;

const VALIDATED_CLUB_LEVEL: i32 = 2;

impl FigureData {
    pub fn complete(&self, figure: &mut Vec<FigureEntry>, gender: SetGender) {
        for (kind, set_type) in self.mandatory_types(gender, VALIDATED_CLUB_LEVEL) {
            let worn = figure.iter().position(|entry| entry.kind == kind);
            if worn.is_some_and(|at| set_type.sets.contains_key(&figure[at].set)) {
                continue;
            }
            let Some(set) = set_type.default_set(gender) else { continue };
            if let Some(at) = worn {
                figure.remove(at);
            }
            figure.push(FigureEntry { kind, set, colors: vec![0] });
        }
    }

    pub fn club_level(&self, figure: &[FigureEntry], gender: SetGender, required: &[PartKind]) -> i32 {
        let mut level = 0;
        for entry in figure {
            let Some((set_type, set)) = self.set(entry.kind, entry.set) else { continue };
            level = level.max(set.club);
            let palette = self.palette_colors(set_type.palette);
            let colors = entry.colors.iter().filter_map(|id| palette.iter().find(|color| color.id == *id));
            level = colors.map(|color| color.club).fold(level, i32::max);
        }
        let missing = required.iter().filter(|kind| !figure.iter().any(|entry| entry.kind == **kind));
        missing.filter_map(|kind| self.set_type(*kind)?.optional_from(gender)).fold(level, i32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::parse_figure;
    use crate::kind;

    const DATA: &str = r#"{"figuredata":{"colors":{"palette":[{"id":3,"color":[{"id":61,"club":0,"content":"119911"},{"id":62,"club":2,"content":"222222"}]}]},
        "sets":{"settype":[
            {"type":"lg","paletteid":3,"mand_m_0":1,"mand_m_1":1,"mand_f_0":1,"mand_f_1":1,"set":[
                {"id":270,"gender":"M","club":0,"part":[]},{"id":275,"gender":"M","club":0,"part":[]},
                {"id":280,"gender":"M","club":1,"part":[]},{"id":700,"gender":"F","club":0,"part":[]}]},
            {"type":"ch","paletteid":3,"mand_m_0":1,"mand_m_1":0,"mand_f_0":1,"mand_f_1":1,"set":[{"id":215,"gender":"U","club":1,"part":[]}]}]}}}"#;

    #[test]
    fn missing_and_unknown_mandatory_parts_take_the_last_free_set() {
        let data = FigureData::parse_json(DATA).unwrap();
        let completed = |figure: &str, gender| {
            let mut figure = parse_figure(figure);
            data.complete(&mut figure, gender);
            figure.iter().map(|entry| (entry.kind, entry.set)).collect::<Vec<_>>()
        };
        assert_eq!(completed("ch-215-61", SetGender::Male), [(kind!("ch"), 215), (kind!("lg"), 275)]);
        assert_eq!(completed("lg-9999-61", SetGender::Male), [(kind!("lg"), 275)]);
        assert_eq!(completed("lg-270-61", SetGender::Male), [(kind!("lg"), 270)]);
        assert_eq!(completed("", SetGender::Female), [(kind!("lg"), 700)]);
    }

    #[test]
    fn the_club_level_counts_sets_colours_and_parts_only_members_may_leave_out() {
        let data = FigureData::parse_json(DATA).unwrap();
        let level = |figure: &str| data.club_level(&parse_figure(figure), SetGender::Male, &[kind!("ch"), kind!("lg")]);
        assert_eq!(level("lg-270-61.ch-215-61"), 1);
        assert_eq!(level("lg-270-62.ch-215-61"), 2);
        assert_eq!(level("lg-270-61"), 1);
        assert_eq!(data.club_level(&parse_figure("lg-270-61"), SetGender::Male, &[kind!("lg")]), 0);
    }

    #[test]
    fn the_built_in_figure_data_sits_beneath_the_downloaded_one() {
        let mut data = FigureData::parse_json(DATA).unwrap();
        data.add_built_in(
            r#"<figuredata><colors><palette id="3"><color id="61" index="1" club="0" selectable="0">FFFFFF</color><color id="99998" index="1" club="0" selectable="0">FAFAFA</color></palette></colors>
               <sets><!--<settype type="bd" paletteid="3"/>--><settype type="hd" paletteid="3" mand_m_1="1"><set id="99999" gender="U" club="0"><part id="1" type="bd" index="0" colorindex="1"/><part id="1" type="hd" index="0" colorindex="1"/><hiddenlayers><layer parttype="hr"/></hiddenlayers></set></settype>
               <settype type="lg" paletteid="3"><set id="1" gender="U" club="0"/></settype></sets></figuredata>"#,
        )
        .unwrap();
        assert_eq!((data.color(3, 61), data.color(3, 99998)), (Some(0x119911), Some(0xFAFAFA)));
        let (_, head) = data.set(kind!("hd"), 99999).unwrap();
        assert_eq!((head.parts.len(), head.parts[0].color_index, head.hidden.clone()), (2, 1, vec![kind!("hr")]));
        let mut figure = Vec::new();
        data.complete(&mut figure, SetGender::Male);
        assert!(figure.iter().any(|entry| entry.kind == kind!("lg") && entry.set == 275));
        assert!(data.set_type(kind!("bd")).is_none());
    }
}
