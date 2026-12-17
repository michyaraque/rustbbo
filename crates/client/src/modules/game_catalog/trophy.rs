pub const COLOURS: [u32; 3] = [0xFFCC00, 0xCCCCCC, 0xCC6600];
const GRADES: [&str; 3] = ["g", "s", "b"];
const YEARLY: &str = "prizetrophy_2011_";

pub fn trophy_type(localization: &str) -> &str {
    if localization.contains(YEARLY) {
        return "";
    }
    let Some(at) = localization.rfind('_') else { return "" };
    let kind = &localization[at + 1..];
    if GRADES.contains(&kind) { kind } else { "" }
}

pub fn base_name(localization: &str) -> &str {
    let kind = trophy_type(localization);
    if kind.is_empty() { localization } else { &localization[..localization.len() - 1 - kind.len()] }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrophyPicker {
    models: Vec<(String, Vec<(String, usize)>)>,
    index: usize,
    grade: usize,
}

impl TrophyPicker {
    pub fn new<'a>(localizations: impl IntoIterator<Item = &'a str>) -> Self {
        let mut models: Vec<(String, Vec<(String, usize)>)> = Vec::new();
        for (offer, name) in localizations.into_iter().enumerate() {
            let (base, kind) = (base_name(name), trophy_type(name));
            let at = match models.iter().position(|(b, _)| b == base) {
                Some(at) => at,
                None => {
                    models.push((base.to_string(), Vec::new()));
                    models.len() - 1
                }
            };
            let grades = &mut models[at].1;
            match grades.iter_mut().find(|(k, _)| k == kind) {
                Some(slot) => slot.1 = offer,
                None => grades.push((kind.to_string(), offer)),
            }
        }
        Self { models, index: 0, grade: 0 }
    }

    pub fn selected(&self) -> Option<usize> {
        let (_, grades) = self.models.get(self.index)?;
        let grade = GRADES[self.grade];
        grades.iter().find(|(k, _)| k == grade).or_else(|| grades.first()).map(|(_, offer)| *offer)
    }

    pub fn grade(&self) -> usize {
        self.grade
    }

    pub fn set_grade(&mut self, index: usize) {
        if index < GRADES.len() {
            self.grade = index;
        }
    }

    pub fn step(&mut self, forward: bool) {
        let count = self.models.len();
        if count == 0 {
            return;
        }
        self.index = if forward { (self.index + 1) % count } else { (self.index + count - 1) % count };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_split_into_model_and_grade() {
        assert_eq!((base_name("trophy_duck_s"), trophy_type("trophy_duck_s")), ("trophy_duck", "s"));
        assert_eq!((base_name("trophy_plain"), trophy_type("trophy_plain")), ("trophy_plain", ""));
        assert_eq!(trophy_type("prizetrophy_2011_g"), "");
        assert_eq!(trophy_type("trophy_gold"), "");
    }

    #[test]
    fn picker_cycles_models_and_grades() {
        let mut p = TrophyPicker::new(["t_a_g", "t_a_s", "t_a_b", "t_b_g", "t_c"]);
        assert_eq!(p.selected(), Some(0));
        p.set_grade(2);
        assert_eq!(p.selected(), Some(2));
        p.step(true);
        assert_eq!(p.selected(), Some(3));
        p.step(true);
        assert_eq!(p.selected(), Some(4));
        p.step(true);
        assert_eq!(p.selected(), Some(2));
        p.step(false);
        p.step(false);
        assert_eq!(p.selected(), Some(3));
    }
}
