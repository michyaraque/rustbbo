use std::collections::BTreeSet;

use ui::layout::Node;
use ui::window::Window;

use super::items::{Item, Preview};
use crate::host::State;
use crate::windows::lazy_list::LazyList;
use crate::windows::lists;

const VIEW: &str = "catalogue_window";
const PARTS: &str = "catalogue_parts";
const GROUPS: &str = "groups";
const ITEMS: &str = "items";
const WIDTH: i32 = 720;
const HEIGHT: i32 = 600;
const LEAST_HEIGHT: i32 = 360;
const DESKTOP_MARGIN: i32 = 10;
const ITEM_HEIGHT: i32 = 58;
const WHOLE_WIDTH: i32 = 438;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Group(usize),
    Copy(usize),
    Listen(usize),
}

const LISTEN: &str = "item_play";

impl Click {
    pub fn of(path: &[String]) -> Option<Self> {
        let number = |prefix: &str| path.iter().find_map(|name| name.strip_prefix(prefix)?.parse().ok());
        if let Some(group) = number("group_") {
            return Some(Self::Group(group));
        }
        let item = number("item_")?;
        Some(if path.iter().any(|name| name == LISTEN) { Self::Listen(item) } else { Self::Copy(item) })
    }
}

pub struct CatalogueWindow {
    pub window: Window,
    group: Node,
    item: Node,
    rows: LazyList,
    asked: BTreeSet<String>,
}

fn caption(root: &mut Node, name: &str, text: impl Into<String>) {
    if let Some(node) = root.find_mut(name) {
        node.caption = text.into();
    }
}

/// The image of a preview: its name for the views and where it comes from.
fn picture(state: &State, preview: &Preview) -> Option<String> {
    let boot = state.boot.as_ref()?;
    match preview {
        Preview::Bubble(style) => boot.content.chat.selector_preview(*style).and_then(|asset| boot.content.chat.bundle.url(&asset)),
        Preview::Furni(class) => boot.gamedata.furni_icon_url(class, &state.assets.aliases),
        Preview::None | Preview::Sound(_) => None,
    }
}

fn row(template: &Node, index: usize, item: &Item, image: Option<&str>) -> Node {
    let mut row = template.clone();
    row.name = format!("item_{index}").into();
    caption(&mut row, "item_code", item.code.as_str());
    caption(&mut row, "item_detail", item.detail.as_ref());
    caption(&mut row, "item_needs", item.needs.map(|needs| format!("Needs {}: {}", needs.name(), needs.description())).unwrap_or_default());
    let is_heard = matches!(item.preview, Preview::Sound(_));
    if image.is_none() && !is_heard {
        for name in ["item_code", "item_detail", "item_needs"] {
            if let Some(node) = row.find_mut(name) {
                node.resize(WHOLE_WIDTH, node.rect.h);
            }
        }
    }
    if let Some(node) = row.find_mut(LISTEN) {
        node.visible = is_heard;
    }
    if let Some(node) = row.find_mut("item_picture") {
        node.visible = image.is_some();
        node.vars.insert("asset_uri".into(), image.unwrap_or_default().into());
    }
    row
}

impl CatalogueWindow {
    pub fn open(state: &mut State) -> Option<Self> {
        let boot = state.boot.clone()?;
        let (ui, texts) = (&boot.content.ui, &boot.gamedata.texts);
        let parts = state.views.root(PARTS, ui, texts, &mut state.text, &[])?;
        let window = state.views.window(VIEW, ui, texts, &mut state.text, &[])?;
        let (group, item) = (parts.find("group")?.clone(), parts.find("item")?.clone());
        let mut view = Self { window, group, item, rows: LazyList::default(), asked: BTreeSet::new() };
        view.fit(state.screen.size());
        view.window.center(state.screen.size());
        state.ui.activate(view.window.id());
        Some(view)
    }

    pub fn fit(&mut self, desktop: (i32, i32)) {
        let height = (desktop.1 - DESKTOP_MARGIN).clamp(LEAST_HEIGHT, HEIGHT);
        if self.window.root.rect.h != height {
            self.window.root.resize(WIDTH, height);
            self.window.arrange();
            self.rows.invalidate();
        }
    }

    pub fn show_groups(&mut self, groups: impl Iterator<Item = (&'static str, usize)>, chosen: Option<usize>) {
        let rows = groups.enumerate().map(|(index, (name, count))| {
            let mut row = self.group.clone();
            row.name = format!("group_{index}").into();
            caption(&mut row, "group_name", name);
            caption(&mut row, "group_count", if count == 0 { String::new() } else { count.to_string() });
            if let Some(mark) = row.find_mut("group_chosen") {
                mark.visible = chosen == Some(index);
            }
            row
        });
        let rows = rows.collect();
        if let Some(list) = lists::items_mut(&mut self.window.root, GROUPS) {
            list.children = rows;
        }
        self.window.arrange();
    }

    /// Starts a list of this many things from its top.
    pub fn show_count(&mut self, count: usize) {
        self.rows.set_heights(std::iter::repeat_n(ITEM_HEIGHT, count));
        if let Some(list) = lists::items_mut(&mut self.window.root, ITEMS) {
            list.scroll = 0;
        }
    }

    /// Writes the rows that can be seen.
    pub fn refresh<'a>(&mut self, state: &mut State, item: impl Fn(usize) -> Option<&'a Item>) {
        let Some(list) = lists::items_mut(&mut self.window.root, ITEMS) else { return };
        let (template, asked) = (&self.item, &mut self.asked);
        let is_written = self.rows.refresh(list, |index, _| {
            let Some(item) = item(index) else { return Node::default() };
            let image = picture(state, &item.preview);
            asked.extend(image.clone());
            row(template, index, item, image.as_deref())
        });
        if is_written {
            for image in std::mem::take(asked) {
                state.assets.request_image(&image, || Some(image.clone()));
            }
            self.window.arrange();
            let (x, y) = state.ui.mouse;
            self.window.hover(x, y, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_knows_its_row_and_the_button_in_it() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(Click::of(&path(&["catalogue_window", "groups", "group_3"])), Some(Click::Group(3)));
        assert_eq!(Click::of(&path(&["items", "item_12", "item_card"])), Some(Click::Copy(12)));
        assert_eq!(Click::of(&path(&["items", "item_12", "item_card", "item_play"])), Some(Click::Listen(12)));
        assert_eq!(Click::of(&path(&["items"])), None);
    }
}
