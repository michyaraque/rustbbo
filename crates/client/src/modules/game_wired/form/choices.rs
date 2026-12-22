use super::blocks::Block;
use super::caption::Caption;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioItem {
    pub id: i32,
    pub caption: Caption,
    pub icon: Option<&'static str>,
    pub new_line: bool,
    pub under: Option<Block>,
    pub beside: Option<Block>,
    pub disabled: bool,
}

impl RadioItem {
    pub fn text(id: i32, caption: Caption) -> Self {
        Self { id, caption, icon: None, new_line: false, under: None, beside: None, disabled: false }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Radio {
    pub items: Vec<RadioItem>,
    pub columns: usize,
    pub selected: i32,
}

impl Radio {
    pub fn new(options: Vec<(i32, Caption)>) -> Self {
        Self::grid(options.into_iter().map(|(id, caption)| RadioItem::text(id, caption)).collect(), 1)
    }

    pub fn grid(items: Vec<RadioItem>, columns: usize) -> Self {
        let mut radio = Self { items, columns, selected: 0 };
        radio.select(0);
        radio
    }

    pub fn select(&mut self, id: i32) {
        if self.items.iter().any(|o| o.id == id) {
            self.selected = id;
        }
    }

    pub fn is_disabled(&self, id: i32) -> bool {
        self.items.iter().any(|o| o.id == id && o.disabled)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checks {
    pub options: Vec<(i32, Caption)>,
    pub selected: Vec<bool>,
    pub disabled: Vec<bool>,
    pub under: Vec<Option<Block>>,
    pub beside: Vec<Option<Block>>,
    pub icons: Vec<Option<String>>,
    pub columns: usize,
    pub last_toggled: Option<i32>,
}

impl Checks {
    pub fn new(options: Vec<(i32, Caption)>) -> Self {
        let options: Vec<(i32, Caption)> =
            options.into_iter().enumerate().map(|(i, (id, c))| (if id == -1 { i as i32 } else { id }, c)).collect();
        let selected = vec![false; options.len()];
        let disabled = vec![false; options.len()];
        let under = vec![None; options.len()];
        let beside = vec![None; options.len()];
        let icons = vec![None; options.len()];
        Self { options, selected, disabled, under, beside, icons, columns: 1, last_toggled: None }
    }

    pub fn bare() -> Self {
        Self::new(vec![(0, Caption::Raw(String::new()))])
    }

    pub fn is_bare(&self) -> bool {
        matches!(self.options.as_slice(), [(_, Caption::Raw(text))] if text.is_empty())
    }

    pub fn with_beside(mut self, id: i32, block: Block) -> Self {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.beside[i] = Some(block);
        }
        self
    }

    pub fn with_under(mut self, id: i32, block: Block) -> Self {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.under[i] = Some(block);
        }
        self
    }

    pub fn is_disabled(&self, id: i32) -> bool {
        self.options.iter().position(|(o, _)| *o == id).is_some_and(|i| self.disabled[i])
    }

    pub fn set_disabled(&mut self, id: i32, disabled: bool) {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.disabled[i] = disabled;
        }
    }

    pub fn get(&self, id: i32) -> bool {
        self.options.iter().position(|(o, _)| *o == id).is_some_and(|i| self.selected[i])
    }

    pub fn set(&mut self, id: i32, on: bool) {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.selected[i] = on;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropdownOption {
    pub id: i32,
    pub caption: Caption,
    pub advanced: bool,
}

impl DropdownOption {
    pub fn new(id: i32, caption: Caption) -> Self {
        Self { id, caption, advanced: false }
    }

    pub fn advanced(id: i32, caption: Caption) -> Self {
        Self { id, caption, advanced: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Same,
    Changed,
    ShowMore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropdownWidth {
    Flexible,
    Fixed(i32),
    OfText(Caption, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionSearch {
    Off,
    ByName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropdown {
    pub options: Vec<DropdownOption>,
    pub selected: i32,
    pub width: DropdownWidth,
    pub disabled: bool,
    pub show_more: Option<Caption>,
    pub advanced_shown: bool,
    pub search: OptionSearch,
}

impl Dropdown {
    pub fn new(width: DropdownWidth) -> Self {
        Self { options: Vec::new(), selected: -1, width, disabled: false, show_more: None, advanced_shown: false, search: OptionSearch::Off }
    }

    pub fn searchable(mut self) -> Self {
        self.search = OptionSearch::ByName;
        self
    }

    pub fn reinit(&mut self, options: Vec<DropdownOption>, selected: i32) {
        let found = options.iter().find(|o| o.id == selected);
        self.advanced_shown = found.is_some_and(|o| o.advanced);
        self.selected = if found.is_some() { selected } else { -1 };
        self.options = options;
    }

    pub fn shown(&self) -> impl Iterator<Item = &DropdownOption> {
        self.options.iter().filter(|o| !o.advanced || self.advanced_shown)
    }

    pub fn items(&self) -> Vec<Caption> {
        let mut items: Vec<Caption> = self.shown().map(|o| o.caption.clone()).collect();
        if let Some(more) = self.show_more.as_ref().filter(|_| !self.advanced_shown && self.options.iter().any(|o| o.advanced)) {
            items.push(more.clone());
        }
        items
    }

    pub fn index(&self) -> Option<usize> {
        self.shown().position(|o| o.id == self.selected)
    }

    pub fn pick(&mut self, index: usize) -> Pick {
        let Some(id) = self.shown().nth(index).map(|o| o.id) else {
            if index == self.shown().count() && self.items().len() > index {
                self.advanced_shown = true;
                return Pick::ShowMore;
            }
            return Pick::Same;
        };
        let changed = id != self.selected;
        self.selected = id;
        if changed { Pick::Changed } else { Pick::Same }
    }

    pub fn collapsed(&mut self) {
        let selected_advanced = self.options.iter().find(|o| o.id == self.selected).is_some_and(|o| o.advanced);
        if self.advanced_shown && !selected_advanced {
            self.advanced_shown = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_ids_default_to_their_position() {
        let mut c = Checks::new(vec![(1, Caption::Raw("a".into())), (0, Caption::Raw("b".into())), (-1, Caption::Raw("c".into()))]);
        c.set(0, true);
        assert_eq!(c.selected, vec![false, true, false]);
        assert!(c.get(0) && !c.get(1) && !c.get(2));
        assert_eq!(c.options[2].0, 2);
    }

    #[test]
    fn advanced_dropdown_options_hide_behind_show_more() {
        let mut d = Dropdown::new(DropdownWidth::Flexible);
        d.show_more = Some(Caption::Raw("more".into()));
        let raw = |s: &str| Caption::Raw(s.into());
        d.reinit(vec![DropdownOption::new(0, raw("a")), DropdownOption::advanced(9, raw("z"))], 0);
        assert_eq!(d.items(), vec![raw("a"), raw("more")]);
        assert_eq!(d.pick(1), Pick::ShowMore);
        assert_eq!(d.items(), vec![raw("a"), raw("z")]);
        assert_eq!(d.pick(1), Pick::Changed);
        d.collapsed();
        assert!(d.advanced_shown);
        d.reinit(d.options.clone(), 0);
        assert!(!d.advanced_shown);
        d.reinit(d.options.clone(), 9);
        assert_eq!(d.index(), Some(1));
    }

    #[test]
    fn radio_ignores_unknown_ids() {
        let mut r = Radio::new(vec![(1, Caption::Raw("a".into())), (0, Caption::Raw("b".into()))]);
        assert_eq!(r.selected, 0);
        r.select(7);
        assert_eq!(r.selected, 0);
        r.select(1);
        assert_eq!(r.selected, 1);
    }
}
