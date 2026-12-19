pub const FURNI: i32 = 0;
pub const USERS: i32 = 1;
pub const GLOBAL: i32 = -10;
pub const CONTEXT: i32 = -20;

const FURNI_COLOR: u32 = 12228630;
const USERS_COLOR: u32 = 2526761;
const CONTEXT_COLOR: u32 = 11558430;
const GLOBAL_COLOR: u32 = 1934221;

pub fn type_name(source: i32) -> &'static str {
    match source {
        FURNI => "furni",
        USERS => "users",
        CONTEXT => "context",
        GLOBAL => "global",
        _ => "",
    }
}

pub fn color(source: i32) -> u32 {
    match source {
        USERS => USERS_COLOR,
        FURNI => FURNI_COLOR,
        CONTEXT => CONTEXT_COLOR,
        _ => GLOBAL_COLOR,
    }
}

pub fn merged_options(custom: &[i32], context_visible: bool, current: i32) -> Vec<i32> {
    let mut options = vec![FURNI, USERS];
    options.extend(custom.iter().copied().filter(|&s| context_visible || s != CONTEXT || current == CONTEXT));
    options
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceTypes {
    pub options: Vec<i32>,
    pub selected: i32,
    pub hovered: Option<i32>,
    pub disabled: bool,
}

impl SourceTypes {
    pub fn reinit(&mut self, options: Vec<i32>, selected: i32) {
        self.selected = if options.contains(&selected) { selected } else { options.first().copied().unwrap_or(selected) };
        self.options = options;
        self.hovered = None;
    }

    pub fn select(&mut self, option: i32) -> bool {
        let changed = self.options.contains(&option) && option != self.selected;
        if changed {
            self.selected = option;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_is_offered_only_when_visible_or_already_chosen() {
        assert_eq!(merged_options(&[CONTEXT], false, FURNI), vec![FURNI, USERS]);
        assert_eq!(merged_options(&[CONTEXT], false, CONTEXT), vec![FURNI, USERS, CONTEXT]);
        assert_eq!(merged_options(&[GLOBAL, CONTEXT], true, FURNI), vec![FURNI, USERS, GLOBAL, CONTEXT]);
        let mut s = SourceTypes::default();
        s.reinit(vec![FURNI, USERS], GLOBAL);
        assert_eq!(s.selected, FURNI);
        assert!(s.select(USERS) && !s.select(USERS) && !s.select(CONTEXT));
    }
}
