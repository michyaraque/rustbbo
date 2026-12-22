use avatar::figure::{FigureData, FigureEntry, SetGender};
use avatar::kind;
use avatar::kind::PartKind;

use super::figures::{FEMALE, MALE};

pub const CATEGORIES: [PartKind; 5] = [HAIR, HEAD, CHEST, LEGS, kind!("sh")];
pub const COLOR_COLUMNS: usize = 4;
const HAIR: PartKind = kind!("hr");
const HEAD: PartKind = kind!("hd");
const CHEST: PartKind = kind!("ch");
const LEGS: PartKind = kind!("lg");
const COLOR_ROWS: usize = 4;
const SETS_PER_CATEGORY: usize = 5;
const SECOND_COLOR: u32 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Gender {
    #[default]
    Male,
    Female,
}

impl Gender {
    pub fn code(self) -> &'static str {
        match self {
            Self::Male => "m",
            Self::Female => "f",
        }
    }

    fn accepts(self, gender: SetGender) -> bool {
        let own = match self {
            Self::Male => SetGender::Male,
            Self::Female => SetGender::Female,
        };
        gender == own || gender == SetGender::Unisex
    }

    fn figures(self) -> &'static [&'static str] {
        match self {
            Self::Male => &MALE,
            Self::Female => &FEMALE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch {
    pub id: u32,
    pub rgb: u32,
    index: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thumb {
    pub kind: PartKind,
    pub set: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Plain,
    Selected,
    Edited,
}

#[derive(Debug, Clone, Default)]
struct Outfit {
    sets: Vec<(PartKind, u32)>,
    colors: Vec<(PartKind, Vec<u32>)>,
}

fn put<T>(list: &mut Vec<(PartKind, T)>, kind: PartKind, value: T) {
    match list.iter_mut().find(|(known, _)| *known == kind) {
        Some(entry) => entry.1 = value,
        None => list.push((kind, value)),
    }
}

impl Outfit {
    fn set(&self, kind: PartKind) -> Option<u32> {
        self.sets.iter().find(|(known, _)| *known == kind).map(|(_, set)| *set)
    }

    fn colors(&self, kind: PartKind) -> &[u32] {
        self.colors.iter().find(|(known, _)| *known == kind).map_or(&[], |(_, colors)| colors)
    }
}

pub struct Look {
    pub gender: Gender,
    outfits: [Outfit; 2],
    swatches: Vec<(PartKind, Vec<Swatch>)>,
    two_colored: Vec<u32>,
    pub edited_kind: PartKind,
    edited: Option<Thumb>,
    marked: Vec<(PartKind, u32)>,
}

fn swatches(data: &FigureData, kind: PartKind) -> Vec<Swatch> {
    let Some(set_type) = data.set_type(kind) else { return Vec::new() };
    let selectable = data.palette_colors(set_type.palette).iter().filter(|color| color.selectable);
    let mut swatches: Vec<Swatch> =
        selectable.take(COLOR_ROWS * COLOR_COLUMNS).map(|color| Swatch { id: color.id, rgb: color.rgb, index: color.index }).collect();
    swatches.sort_by_key(|swatch| swatch.index);
    swatches
}

fn differing(figure: &str, outfit: &Outfit) -> usize {
    let parts = figure.split('.').filter(|part| {
        let mut fields = part.split('-');
        let (kind, set) = (fields.next().and_then(PartKind::new), fields.next().and_then(|set| set.parse().ok()));
        kind.and_then(|kind| outfit.set(kind)) != set
    });
    parts.count()
}

impl Look {
    pub fn new(data: &FigureData) -> Self {
        Self {
            gender: Gender::default(),
            outfits: Default::default(),
            swatches: CATEGORIES.map(|kind| (kind, swatches(data, kind))).to_vec(),
            two_colored: Vec::new(),
            edited_kind: HAIR,
            edited: None,
            marked: Vec::new(),
        }
    }

    fn outfit(&self) -> &Outfit {
        &self.outfits[self.gender as usize]
    }

    fn outfit_mut(&mut self) -> &mut Outfit {
        &mut self.outfits[self.gender as usize]
    }

    pub fn thumbs(&self, data: &FigureData, kind: PartKind) -> Vec<Thumb> {
        let Some(set_type) = data.set_type(kind) else { return Vec::new() };
        if !data.has_palette(set_type.palette) {
            return Vec::new();
        }
        let fits = |set: &avatar::figure::FigureSet| set.club <= 0 && set.preselectable && self.gender.accepts(set.gender);
        set_type.ordered().filter(|(_, set)| fits(set)).take(SETS_PER_CATEGORY).map(|(set, _)| Thumb { kind, set }).collect()
    }

    pub fn thumb_figure(&self, thumb: Thumb) -> FigureEntry {
        FigureEntry { kind: thumb.kind, set: thumb.set, colors: self.outfit().colors(thumb.kind).to_vec() }
    }

    fn remember_two_colored(&mut self, data: &FigureData) {
        for kind in CATEGORIES {
            if self.outfit().colors(kind).len() > 1 {
                let sets: Vec<u32> = self.thumbs(data, kind).into_iter().map(|thumb| thumb.set).collect();
                self.two_colored.extend(sets);
            }
        }
        self.two_colored.sort_unstable();
        self.two_colored.dedup();
    }

    pub fn mark(&self, thumb: Thumb) -> Mark {
        if self.edited == Some(thumb) {
            Mark::Edited
        } else if CATEGORIES.iter().any(|kind| self.outfit().set(*kind) == Some(thumb.set)) {
            Mark::Selected
        } else {
            Mark::Plain
        }
    }

    pub fn shown_swatches(&self) -> &[Swatch] {
        self.swatches.iter().find(|(kind, _)| *kind == self.edited_kind).map_or(&[], |(_, swatches)| swatches)
    }

    pub fn is_marked(&self, swatch: Swatch) -> bool {
        self.marked.contains(&(self.edited_kind, swatch.id))
    }

    fn mark_color(&mut self, kind: PartKind, color: u32) {
        self.marked.retain(|(known, _)| *known != kind);
        let shown = self.swatches.iter().any(|(known, swatches)| *known == kind && swatches.iter().any(|swatch| swatch.id == color));
        if shown {
            self.marked.push((kind, color));
        }
    }

    pub fn figure(&self) -> Vec<FigureEntry> {
        let outfit = self.outfit();
        let entry = |&(kind, set): &(PartKind, u32)| {
            let mut colors = outfit.colors(kind).to_vec();
            if let Some(second) = colors.get_mut(1) {
                *second = SECOND_COLOR;
            }
            FigureEntry { kind, set, colors }
        };
        outfit.sets.iter().map(entry).collect()
    }

    pub fn figure_text(&self) -> String {
        let part = |entry: FigureEntry| {
            let colors: String = entry.colors.iter().map(|color| format!("-{color}")).collect();
            format!("{}-{}{colors}", entry.kind, entry.set)
        };
        self.figure().into_iter().map(part).collect::<Vec<_>>().join(".")
    }

    pub fn randomize(&mut self, data: &FigureData, dice: f64) {
        let figures = self.gender.figures();
        let fresh: Vec<&str> = figures.iter().copied().filter(|figure| differing(figure, self.outfit()) > 1).collect();
        let choices = if fresh.is_empty() { figures } else { &fresh };
        let picked = choices[((dice * choices.len() as f64) as usize).min(choices.len() - 1)];
        let mut hair = None;
        for entry in avatar::figure::parse_figure(picked) {
            let Some(&color) = entry.colors.first() else { continue };
            put(&mut self.outfit_mut().sets, entry.kind, entry.set);
            put(&mut self.outfit_mut().colors, entry.kind, entry.colors.into_iter().take(2).collect());
            self.mark_color(entry.kind, color);
            if entry.kind == HAIR {
                hair = Some(Thumb { kind: HAIR, set: entry.set });
            }
        }
        self.edited_kind = HAIR;
        self.edited = hair.filter(|thumb| self.thumbs(data, HAIR).contains(thumb));
        self.remember_two_colored(data);
    }

    pub fn pick(&mut self, thumb: Thumb) {
        let worn = CATEGORIES.iter().any(|kind| self.outfit().set(*kind) == Some(thumb.set));
        let required = thumb.kind == HEAD || thumb.kind == LEGS || (self.gender == Gender::Female && thumb.kind == CHEST);
        self.edited_kind = thumb.kind;
        if worn && !required {
            self.outfit_mut().sets.retain(|(kind, _)| *kind != thumb.kind);
            self.edited = None;
        } else {
            put(&mut self.outfit_mut().sets, thumb.kind, thumb.set);
            self.edited = Some(thumb);
        }
    }

    pub fn paint(&mut self, data: &FigureData, swatch: Swatch) {
        let kind = self.edited_kind;
        let two = self.outfit().set(kind).is_some_and(|set| self.two_colored.contains(&set));
        let colors = if two { vec![swatch.id, SECOND_COLOR] } else { vec![swatch.id] };
        put(&mut self.outfit_mut().colors, kind, colors);
        self.mark_color(kind, swatch.id);
        self.remember_two_colored(data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> FigureData {
        let palette = |id: u32| {
            let colors: Vec<String> = (0..20)
                .map(|n| {
                    format!(r#"{{"id":{},"index":{},"club":0,"selectable":{},"content":"AABBCC"}}"#, 30 + n, 19 - n, u32::from(n != 1))
                })
                .collect();
            format!(r#"{{"id":{id},"color":[{}]}}"#, colors.join(","))
        };
        let set = |id: u32, gender: &str, club: u32, pre: u32| {
            format!(r#"{{"id":{id},"gender":"{gender}","club":{club},"colorable":1,"selectable":1,"preselectable":{pre},"part":[]}}"#)
        };
        let hair = [
            set(891, "U", 0, 1),
            set(100, "M", 0, 1),
            set(500, "F", 0, 1),
            set(889, "M", 1, 1),
            set(101, "M", 0, 0),
            set(110, "M", 0, 1),
            set(893, "M", 0, 1),
            set(145, "M", 0, 1),
            set(890, "M", 0, 1),
        ];
        let kinds = [("hr", hair.join(",")), ("hd", set(180, "M", 0, 1)), ("ch", set(255, "U", 0, 1))];
        let types: Vec<String> = kinds.iter().map(|(kind, sets)| format!(r#"{{"type":"{kind}","paletteid":1,"set":[{sets}]}}"#)).collect();
        let json = format!(r#"{{"colors":{{"palette":[{}]}},"sets":{{"settype":[{}]}}}}"#, palette(1), types.join(","));
        FigureData::parse_json(&json).unwrap()
    }

    #[test]
    fn the_first_five_free_sets_of_the_gender_are_offered() {
        let data = data();
        let mut look = Look::new(&data);
        let hair = |look: &Look| look.thumbs(&data, HAIR).iter().map(|thumb| thumb.set).collect::<Vec<_>>();
        assert_eq!(hair(&look), [891, 100, 110, 893, 145]);
        look.gender = Gender::Female;
        assert_eq!(hair(&look), [891, 500]);
    }

    #[test]
    fn sixteen_selectable_colours_follow_their_index() {
        let look = Look::new(&data());
        let ids: Vec<u32> = look.shown_swatches().iter().map(|swatch| swatch.id).collect();
        assert_eq!((ids.len(), ids[0], ids[15]), (16, 46, 30));
        assert!(!ids.contains(&31));
    }

    #[test]
    fn a_random_figure_dresses_the_gender_and_edits_its_hair() {
        let data = data();
        let mut look = Look::new(&data);
        look.randomize(&data, 0.0);
        assert_eq!(look.figure_text(), "hr-891-34.hd-209-10.ch-255-71.lg-280-81");
        assert_eq!(look.mark(Thumb { kind: HAIR, set: 891 }), Mark::Edited);
        assert_eq!(look.mark(Thumb { kind: CHEST, set: 255 }), Mark::Selected);
        assert!(look.is_marked(look.shown_swatches().iter().copied().find(|swatch| swatch.id == 34).unwrap()));
        look.randomize(&data, 0.999);
        assert!(look.figure_text().starts_with("hr-891-34.hd-207-14.ch-230-81.lg-270-76"));
    }

    #[test]
    fn worn_parts_come_off_unless_they_are_required() {
        let data = data();
        let mut look = Look::new(&data);
        look.randomize(&data, 0.0);
        look.pick(Thumb { kind: HAIR, set: 891 });
        assert!(!look.figure_text().contains("hr-"));
        assert_eq!(look.mark(Thumb { kind: HAIR, set: 891 }), Mark::Plain);
        look.pick(Thumb { kind: HEAD, set: 209 });
        assert!(look.figure_text().contains("hd-209"));
        look.pick(Thumb { kind: HAIR, set: 100 });
        assert!(look.figure_text().ends_with("hr-100-34"));
    }

    #[test]
    fn a_two_coloured_part_keeps_its_second_colour() {
        let data = data();
        let mut look = Look::new(&data);
        look.randomize(&data, 0.0);
        look.outfit_mut().colors = vec![(CHEST, vec![80, 7])];
        look.remember_two_colored(&data);
        look.pick(Thumb { kind: HEAD, set: 180 });
        look.edited_kind = CHEST;
        look.paint(&data, Swatch { id: 40, rgb: 0, index: 0 });
        assert!(look.figure_text().contains("ch-255-40-25"));
        look.edited_kind = HEAD;
        look.paint(&data, Swatch { id: 41, rgb: 0, index: 0 });
        assert!(look.figure_text().contains("hd-180-41"));
    }
}
