use avatar::figure::SetGender;
use avatar::kind;
use avatar::kind::PartKind;

pub const HEAD: PartKind = kind!("hd");
pub const HAIR: PartKind = kind!("hr");
pub const HEAD_ACCESSORY: PartKind = kind!("ha");
pub const HEAD_ACCESSORY_EXTRA: PartKind = kind!("he");
pub const EYE_ACCESSORY: PartKind = kind!("ea");
pub const FACE_ACCESSORY: PartKind = kind!("fa");
pub const CHEST: PartKind = kind!("ch");
pub const COAT_CHEST: PartKind = kind!("cc");
pub const CHEST_ACCESSORY: PartKind = kind!("ca");
pub const CHEST_PRINT: PartKind = kind!("cp");
pub const LEGS: PartKind = kind!("lg");
pub const SHOES: PartKind = kind!("sh");
pub const WAIST_ACCESSORY: PartKind = kind!("wa");
pub const MISC: PartKind = kind!("mc");
pub const PET: PartKind = kind!("pt");

const EDITABLE: [PartKind; 15] = [
    HEAD,
    HAIR,
    HEAD_ACCESSORY,
    HEAD_ACCESSORY_EXTRA,
    EYE_ACCESSORY,
    FACE_ACCESSORY,
    CHEST,
    COAT_CHEST,
    CHEST_ACCESSORY,
    CHEST_PRINT,
    LEGS,
    SHOES,
    WAIST_ACCESSORY,
    MISC,
    PET,
];

pub const DEFAULT_MALE_FIGURE: &str = "hr-100.hd-180-7.ch-215-66.lg-270-79.sh-305-62.ha-1002-70.wa-2007";
pub const DEFAULT_FEMALE_FIGURE: &str = "hr-515-33.hd-600-1.ch-635-70.lg-716-66-62.sh-735-68";
pub const PREVIEW_DIRECTION: u8 = 4;
pub const NO_EFFECT: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub fn code(self) -> &'static str {
        match self {
            Gender::Male => "M",
            Gender::Female => "F",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "M" | "m" => Some(Gender::Male),
            "F" | "f" => Some(Gender::Female),
            _ => None,
        }
    }

    pub fn or_male(code: &str) -> Self {
        Self::from_code(code).unwrap_or(Gender::Male)
    }

    pub fn wears(self, set: SetGender) -> bool {
        match set {
            SetGender::Unisex => true,
            SetGender::Male => self == Gender::Male,
            SetGender::Female => self == Gender::Female,
        }
    }

    pub fn set_gender(self) -> SetGender {
        match self {
            Gender::Male => SetGender::Male,
            Gender::Female => SetGender::Female,
        }
    }

    pub fn default_figure(self) -> &'static str {
        match self {
            Gender::Male => DEFAULT_MALE_FIGURE,
            Gender::Female => DEFAULT_FEMALE_FIGURE,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EditorFigure {
    parts: Vec<(PartKind, i32)>,
    colors: Vec<(PartKind, Vec<i32>)>,
    pub gender: Gender,
    pub direction: u8,
    pub effect: i32,
}

fn editable(kind: PartKind) -> bool {
    EDITABLE.contains(&kind)
}

impl EditorFigure {
    pub fn new(figure: &str, gender: Gender) -> Self {
        let mut out = Self { parts: Vec::new(), colors: Vec::new(), gender, direction: PREVIEW_DIRECTION, effect: NO_EFFECT };
        out.load(figure, gender);
        out
    }

    pub fn load(&mut self, figure: &str, gender: Gender) {
        self.parts.clear();
        self.colors.clear();
        self.gender = gender;
        for item in figure.split('.') {
            let fields: Vec<&str> = item.split('-').collect();
            if fields.len() < 2 {
                continue;
            }
            let Some(kind) = PartKind::new(fields[0]) else { continue };
            let Some(set) = leading_int(fields[1]) else { continue };
            let mut colors: Vec<i32> = fields[2..].iter().filter_map(|c| leading_int(c)).collect();
            if colors.is_empty() {
                colors.push(0);
            }
            self.save_part_set_id(kind, set);
            self.save_colors(kind, colors);
        }
    }

    pub fn part_set_id(&self, kind: PartKind) -> i32 {
        self.parts.iter().find(|(k, _)| *k == kind).map_or(-1, |(_, id)| *id)
    }

    pub fn stored_colors(&self, kind: PartKind) -> Option<&[i32]> {
        self.colors.iter().find(|(k, _)| *k == kind).map(|(_, c)| c.as_slice())
    }

    pub fn colour_ids(&self, kind: PartKind, default: impl FnOnce() -> i32) -> Vec<i32> {
        self.stored_colors(kind).map_or_else(|| vec![default()], <[i32]>::to_vec)
    }

    pub fn figure_string(&self) -> String {
        let mut out = String::new();
        for (kind, id) in &self.parts {
            if !out.is_empty() {
                out.push('.');
            }
            out.push_str(kind.as_str());
            out.push('-');
            out.push_str(&id.to_string());
            for color in self.stored_colors(*kind).unwrap_or_default() {
                out.push('-');
                out.push_str(&color.to_string());
            }
        }
        out
    }

    pub fn figure_with_face(&self, face: i32) -> String {
        let Some(colors) = self.stored_colors(HEAD) else { return String::new() };
        let mut out = format!("{HEAD}-{face}");
        if face >= 0 {
            for color in colors {
                out.push('-');
                out.push_str(&color.to_string());
            }
        }
        out
    }

    pub fn save_part(&mut self, kind: PartKind, id: i32, colors: Vec<i32>) {
        self.save_part_set_id(kind, id);
        self.save_colors(kind, colors);
    }

    pub fn save_part_set_id(&mut self, kind: PartKind, id: i32) {
        if !editable(kind) {
            return;
        }
        let slot = self.parts.iter().position(|(k, _)| *k == kind);
        match (slot, id >= 0) {
            (Some(i), true) => self.parts[i].1 = id,
            (None, true) => self.parts.push((kind, id)),
            (Some(i), false) => {
                self.parts.remove(i);
            }
            (None, false) => {}
        }
    }

    pub fn save_colors(&mut self, kind: PartKind, colors: Vec<i32>) {
        if !editable(kind) {
            return;
        }
        match self.colors.iter_mut().find(|(k, _)| *k == kind) {
            Some(entry) => entry.1 = colors,
            None => self.colors.push((kind, colors)),
        }
    }
}

pub fn dressed(figure: &str, gender: &str, sets: &[(PartKind, u32)]) -> String {
    let mut container = EditorFigure::new(figure, Gender::or_male(gender));
    for &(kind, id) in sets {
        let colors = container.stored_colors(kind).unwrap_or_default().to_vec();
        container.save_part(kind, id as i32, colors);
    }
    container.figure_string()
}

fn leading_int(text: &str) -> Option<i32> {
    let text = text.trim_start();
    let end =
        text.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+')))).map_or(text.len(), |(i, _)| i);
    text[..end].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figure_strings_round_trip_in_insertion_order() {
        let figure = EditorFigure::new(DEFAULT_MALE_FIGURE, Gender::Male);
        assert_eq!(figure.figure_string(), "hr-100-0.hd-180-7.ch-215-66.lg-270-79.sh-305-62.ha-1002-70.wa-2007-0");
        assert_eq!(figure.part_set_id(CHEST), 215);
        assert_eq!(figure.colour_ids(LEGS, || 1), vec![79]);
        assert_eq!(figure.colour_ids(CHEST_PRINT, || 9), vec![9]);
        assert_eq!(figure.part_set_id(MISC), -1);
    }

    #[test]
    fn unknown_parts_are_ignored_and_removals_keep_colors() {
        let mut figure = EditorFigure::new("hd-180-1.xx-5-5.lg-716-66-62", Gender::Female);
        assert_eq!(figure.figure_string(), "hd-180-1.lg-716-66-62");
        figure.save_part(LEGS, -1, vec![3]);
        figure.save_part(HAIR, 515, vec![33]);
        assert_eq!(figure.figure_string(), "hd-180-1.hr-515-33");
        assert_eq!(figure.stored_colors(LEGS), Some(&[3][..]));
        figure.save_part_set_id(HEAD, 190);
        assert_eq!(figure.figure_string(), "hd-190-1.hr-515-33");
    }

    #[test]
    fn faces_use_the_head_colours() {
        let figure = EditorFigure::new("hd-180-7-8.hr-100", Gender::Male);
        assert_eq!(figure.figure_with_face(205), "hd-205-7-8");
        assert_eq!(figure.figure_with_face(-1), "hd--1");
        assert_eq!(EditorFigure::new("hr-100", Gender::Male).figure_with_face(205), "");
    }

    #[test]
    fn genders_parse_like_the_editor() {
        assert_eq!(Gender::or_male("f"), Gender::Female);
        assert_eq!(Gender::or_male("x"), Gender::Male);
        assert_eq!(Gender::from_code("U"), None);
        assert!(Gender::Female.wears(SetGender::Unisex) && !Gender::Female.wears(SetGender::Male));
    }
}
