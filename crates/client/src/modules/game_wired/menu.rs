use ui::layout::{Node, localize};
use ui::skin::State;

use super::layout::Env;
use super::style::{MENU_RIGHT_OFFSET, WiredStyle};

const LIST: &str = "menu_list";
const ITEM: &str = "menu_item_template";
const SPACER: &str = "spacer_template";
const TEXT: &str = "text";
const CHECKBOX: &str = "checkbox";
const ITEM_PREFIX: &str = "wired_menu_";
const DISABLED_BLEND: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Copy,
    Paste,
    PasteInto,
    ClearPicks,
    Reset,
    OpenMenu,
    Save,
    Close,
    Erase,
}

impl MenuAction {
    fn caption(self) -> &'static str {
        match self {
            Self::Copy => "${wiredfurni.params.menu.copy}",
            Self::Paste => "${wiredfurni.params.menu.paste}",
            Self::PasteInto => "${wiredfurni.params.menu.paste_into}",
            Self::ClearPicks => "${wiredfurni.params.menu.clear_picks}",
            Self::Reset => "${wiredfurni.params.menu.reset}",
            Self::OpenMenu => "${wiredfurni.params.menu.open_menu}",
            Self::Save => "${wiredfurni.params.menu.save}",
            Self::Close => "${wiredfurni.params.menu.close}",
            Self::Erase => "Erase from existence",
        }
    }

    pub fn has_checkbox(self) -> bool {
        self == Self::PasteInto
    }

    pub fn disabled(self, p: Permissions) -> bool {
        match self {
            Self::Copy | Self::PasteInto | Self::Reset | Self::Save => !p.write,
            Self::Paste => !p.write || !p.clipboard,
            Self::ClearPicks => !p.write || !p.picks,
            Self::OpenMenu | Self::Close | Self::Erase => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Item(MenuAction),
    Spacer,
}

pub fn entries(erase: bool) -> Vec<Entry> {
    use MenuAction::*;
    let mut list = vec![
        Entry::Item(Copy),
        Entry::Item(Paste),
        Entry::Item(PasteInto),
        Entry::Spacer,
        Entry::Item(ClearPicks),
        Entry::Item(Reset),
        Entry::Spacer,
        Entry::Item(OpenMenu),
        Entry::Spacer,
        Entry::Item(Save),
        Entry::Item(Close),
    ];
    if erase {
        list.push(Entry::Spacer);
        list.push(Entry::Item(Erase));
    }
    list
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Permissions {
    pub write: bool,
    pub clipboard: bool,
    pub picks: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FrameMenu {
    pub entries: Vec<Entry>,
    pub copy_into: bool,
    pub hovered: Option<usize>,
}

impl FrameMenu {
    pub fn new(erase: bool) -> Self {
        Self { entries: entries(erase), copy_into: false, hovered: None }
    }

    pub fn action(&self, index: usize) -> Option<MenuAction> {
        match self.entries.get(index)? {
            Entry::Item(action) => Some(*action),
            Entry::Spacer => None,
        }
    }

    pub fn build<E: Env>(&self, style: &WiredStyle, env: &mut E, permissions: Permissions) -> Node {
        let mut root = style.quick_menu();
        let (width, height) = (root.rect.w, root.rect.h);
        let Some(list) = root.find_mut(LIST) else { return root };
        let (extra_w, extra_h) = (width - list.rect.w, height - list.rect.h);
        let (Some(item), Some(spacer)) = (list.take(ITEM), list.take(SPACER)) else { return root };
        let mut rows = Vec::with_capacity(self.entries.len());
        let mut widest = 0;
        let mut y = 0;
        for (i, entry) in self.entries.iter().enumerate() {
            let mut row = match *entry {
                Entry::Spacer => spacer.clone(),
                Entry::Item(action) => {
                    let (node, min_width) = self.item(&item, i, action, env, permissions);
                    widest = widest.max(min_width);
                    node
                }
            };
            row.rect.x = 0;
            row.rect.y = y;
            y += row.rect.h;
            rows.push(row);
        }
        if let Some(list) = root.find_mut(LIST) {
            list.children = rows;
        }
        root.resize(widest + extra_w + MENU_RIGHT_OFFSET, y + extra_h);
        if let Some(list) = root.find_mut(LIST) {
            list.rect.h = y;
        }
        root
    }

    fn item<E: Env>(&self, template: &Node, index: usize, action: MenuAction, env: &mut E, permissions: Permissions) -> (Node, i32) {
        let mut row = template.clone();
        row.name = format!("{ITEM_PREFIX}{index}").into();
        let disabled = action.disabled(permissions);
        row.background = self.hovered == Some(index) && !disabled;
        if disabled {
            row.state = State::Disabled;
        }
        let mut min_width = 0;
        if let Some(text) = row.find_mut(TEXT) {
            text.caption = localize(action.caption(), |k| env.text(k));
            env.fit(text);
            if disabled {
                text.blend *= DISABLED_BLEND;
            }
            min_width = text.rect.x + text.rect.w;
        }
        if let Some(checkbox) = row.find_mut(CHECKBOX) {
            checkbox.visible = action.has_checkbox();
            checkbox.state = match (disabled, self.copy_into && action.has_checkbox()) {
                (true, _) => State::Disabled,
                (false, true) => State::Selected,
                (false, false) => State::Default,
            };
        }
        (row, min_width)
    }
}

pub fn item_at(path: &[String]) -> Option<usize> {
    path.iter().rev().find_map(|p| p.strip_prefix(ITEM_PREFIX)?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_actions_offer_erase_after_a_spacer() {
        assert_eq!(entries(false).len(), 11);
        let with = entries(true);
        assert_eq!(&with[11..], &[Entry::Spacer, Entry::Item(MenuAction::Erase)]);
    }

    #[test]
    fn disabled_states_follow_write_permission_clipboard_and_picks() {
        let read_only = Permissions::default();
        assert!(MenuAction::Copy.disabled(read_only));
        assert!(!MenuAction::OpenMenu.disabled(read_only));
        assert!(!MenuAction::Close.disabled(read_only));
        let write = Permissions { write: true, ..Permissions::default() };
        assert!(MenuAction::Paste.disabled(write));
        assert!(MenuAction::ClearPicks.disabled(write));
        assert!(!MenuAction::Paste.disabled(Permissions { clipboard: true, ..write }));
        assert!(!MenuAction::ClearPicks.disabled(Permissions { picks: true, ..write }));
    }

    #[test]
    fn item_hits_skip_spacers() {
        let menu = FrameMenu::new(false);
        assert_eq!(item_at(&["quick_menu".into(), "wired_menu_4".into(), "text".into()]), Some(4));
        assert_eq!(menu.action(4), Some(MenuAction::ClearPicks));
        assert_eq!(menu.action(3), None);
    }
}
