use ui::edit::{Editor, FieldLayout, Rules, Selection};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Access {
    #[default]
    Edit,
    Read,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Focus {
    pub owner: &'static str,
    pub field: &'static str,
    pub text: String,
    pub selection: Selection,
    pub tabbed: bool,
    pub access: Access,
}

impl Focus {
    pub fn new(owner: &'static str, field: &'static str, text: impl Into<String>) -> Self {
        let text = text.into();
        let selection = Selection::at(text.chars().count());
        Self { owner, field, text, selection, tabbed: false, access: Access::Edit }
    }

    pub fn tabbed(owner: &'static str, field: &'static str, text: impl Into<String>) -> Self {
        let text = text.into();
        let selection = Selection::range(0, text.chars().count());
        Self { owner, field, text, selection, tabbed: true, access: Access::Edit }
    }

    pub fn reading(owner: &'static str, field: &'static str, text: impl Into<String>) -> Self {
        Self { access: Access::Read, ..Self::new(owner, field, text) }
    }

    pub fn is(&self, owner: &str, field: &str) -> bool {
        self.owner == owner && self.field == field
    }

    pub fn insert(&mut self, text: &str) {
        let rules = Rules { multiline: true, ..Rules::default() };
        Editor { text: &mut self.text, selection: &mut self.selection, rules: &rules, layout: &FieldLayout::default() }.insert(text);
    }
}

pub fn tab_next(order: &[&'static str], current: &str, backward: bool) -> Option<&'static str> {
    let at = order.iter().position(|f| *f == current)?;
    match backward {
        true => at.checked_sub(1).map(|i| order[i]),
        false => order.get(at + 1).copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_moves_through_the_order_and_stops_at_its_ends() {
        let order = ["a", "b", "c"];
        assert_eq!(tab_next(&order, "a", false), Some("b"));
        assert_eq!(tab_next(&order, "c", false), None);
        assert_eq!(tab_next(&order, "b", true), Some("a"));
        assert_eq!(tab_next(&order, "a", true), None);
        assert_eq!(tab_next(&order, "x", false), None);
    }

    #[test]
    fn tabbed_focus_selects_the_whole_text() {
        let focus = Focus::tabbed("o", "f", "héllo");
        assert_eq!((focus.selection, focus.tabbed), (Selection::range(0, 5), true));
    }
}
