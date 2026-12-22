use render::Quad;
use ui::layout::Node;
use ui::param::ALIGN_MIDDLE;

use crate::content::localization::fill;
use crate::host::{Ctx, Event, State};
use crate::imaging::product_icon::Catalogue;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::windows::view_panel::Panel;

pub const LOADED: &str = "loaded_content";
pub const LOADING_CONTENTS: &str = "loading_contents";
const STAMP_ICON: &str = "icon_curator_stamp_large_png";

pub type Slots<'a> = Vec<(&'a str, &'a [Quad])>;

pub fn text(state: &State, key: &str) -> String {
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default()
}

pub fn text_with(state: &State, key: &str, params: &[(&str, &str)]) -> String {
    params.iter().fold(text(state, key), |text, (name, value)| fill(&text, name, value))
}

pub fn flag(state: &State, key: &str) -> bool {
    state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(key))
}

pub fn notify(ctx: &mut Ctx, text: String) {
    let icon = NotificationIcon::Asset(STAMP_ICON.into());
    ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info).icon(icon)));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links {
    Plain,
    Styled,
}

pub fn write_html(panel: &mut Panel, state: &mut State, path: &[&str], slot: &str, html: &str, links: Links) {
    let Some(boot) = state.boot.clone() else { return };
    let Panel { window, labels, .. } = &mut *panel;
    let Some(node) = path.iter().try_fold(&mut *window.root, |node, name| node.find_mut(name)) else { return };
    let height = node.rect.h;
    match links {
        Links::Plain => labels.attach(node, slot, html, &boot.content.ui, &mut state.text),
        Links::Styled => labels.attach_with_links(node, slot, html, &boot.content.ui, &mut state.text),
    }
    if node.params & ALIGN_MIDDLE == ALIGN_MIDDLE {
        node.rect.y -= (node.rect.h - height) / 2;
    }
    panel.resettle();
}

pub struct Stage<'a> {
    pub panel: &'a mut Panel,
    pub container: &'static str,
}

impl Stage<'_> {
    pub fn root(&mut self) -> Option<&mut Node> {
        self.panel.window.root.find_mut(self.container)
    }

    pub fn with<T>(&mut self, change: impl FnOnce(&mut Node) -> T) -> Option<T> {
        self.root().map(change)
    }

    pub fn change(&mut self, change: impl FnOnce(&mut Node)) {
        self.with(change);
        self.panel.resettle();
    }

    pub fn html(&mut self, state: &mut State, name: &str, slot: &str, html: &str) {
        write_html(self.panel, state, &[self.container, name], slot, html, Links::Plain);
    }

    pub fn set_ready(&mut self, ready: bool) {
        self.change(|root| {
            super::nodes::show(root, LOADED, ready);
            super::nodes::show(root, LOADING_CONTENTS, !ready);
        });
    }
}

pub fn with_catalogue<T>(state: &State, use_it: impl FnOnce(&Catalogue) -> T) -> Option<T> {
    let boot = state.boot.as_ref()?;
    Some(use_it(&Catalogue { ui: &boot.content.ui, chat: &boot.content.chat, gamedata: &boot.gamedata }))
}
