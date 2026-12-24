use ui::layout::Node;
use ui::skin::State as Look;
use ui::window::Window;

use super::click::Click;
use super::pages::{Content, Page};
use super::parts::OWN_SETTINGS;
use super::texts::Texts;
use super::{NAME, SEARCH};
use crate::additions::PLUGINS_ICON;
use crate::host::{Ctx, State};
use crate::windows::dialog::{Caret, show_input};
use crate::windows::lists;

const VIEW: &str = "plugins_window";
const PAGE: &str = "plugin_page";
const ROWS: &str = "rows";
const CARD_BACK: &str = "card_back";
const TIP: &str = "tip";
const PAGE_TEMPLATE: &str = "page_template";
const PAGE_SELECTED: &str = "page_selected";
pub const DISCOVER_ICON: &str = "reward_track_tasks_buy_from_catalogue";
const FIRST_PAGE_Y: i32 = 6;
const PAGE_PITCH: i32 = 51;
const WIDTH: i32 = 720;
const HEIGHT: i32 = 651;
const LEAST_HEIGHT: i32 = 360;
const DESKTOP_MARGIN: i32 = 10;

struct Entry {
    click: Click,
    name: &'static str,
    hint: &'static str,
    icon: &'static str,
}

fn entries(texts: &Texts, is_for_developers: bool) -> Vec<Entry> {
    let entry = |click, name, hint, icon| Entry { click, name, hint, icon };
    let mut entries = vec![
        entry(Click::Installed, texts.installed, texts.installed_hint, PLUGINS_ICON),
        entry(Click::Discover, texts.discover, texts.discover_hint, DISCOVER_ICON),
    ];
    if is_for_developers {
        entries.push(entry(Click::Catalogue, texts.developers, texts.developers_hint, "dialog_icons_keyboard"));
    }
    entries
}

fn picture(root: &mut Node, name: &str, asset: &str) {
    if let Some(node) = root.find_mut(name) {
        node.vars.insert("asset_uri".into(), asset.into());
    }
}

fn caption(root: &mut Node, name: &str, text: &str) {
    if let Some(node) = root.find_mut(name) {
        node.caption = text.into();
    }
}

pub struct ManagerWindow {
    pub window: Window,
    pages: i32,
    settings: Option<Settings>,
}

struct Settings {
    body: Node,
    revision: u32,
}

pub struct Heading<'a> {
    pub icon: &'a str,
    pub title: &'a str,
    pub summary: &'a str,
    pub status: &'a str,
}

impl ManagerWindow {
    pub fn open(state: &mut State, texts: &Texts, is_for_developers: bool) -> Option<Self> {
        let boot = state.boot.clone()?;
        let captions = [
            (VIEW, texts.title.to_string()),
            (TIP_TITLE, texts.about_title.to_string()),
            (TIP_TEXT, texts.about_detail.to_string()),
            ("open_folder", texts.open_folder.to_string()),
            ("back", texts.back.to_string()),
        ];
        let mut window = state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions)?;
        window.show(&Click::OpenFolder.name(), is_for_developers);
        let entries = entries(texts, is_for_developers);
        let navigation = window.node_mut("navigation")?;
        let at = navigation.children.iter().position(|child| &*child.name == PAGE_TEMPLATE)?;
        let template = navigation.children.remove(at);
        navigation.children.extend((0..).zip(&entries).map(|(index, entry)| {
            let mut node = template.clone();
            node.name = entry.click.name().into();
            node.rect.y = FIRST_PAGE_Y + index * PAGE_PITCH;
            caption(&mut node, "page_name", entry.name);
            caption(&mut node, "page_hint", entry.hint);
            picture(&mut node, "page_image", entry.icon);
            node
        }));
        let mut view = Self { window, pages: entries.len() as i32, settings: None };
        view.fit(state.screen.size());
        view.window.center(state.screen.size());
        state.ui.activate(view.window.id());
        Some(view)
    }

    pub fn fit(&mut self, desktop: (i32, i32)) {
        let height = (desktop.1 - DESKTOP_MARGIN).clamp(LEAST_HEIGHT, HEIGHT);
        if self.window.root.rect.h == height {
            return;
        }
        self.window.root.resize(WIDTH, height);
        let find = |name: &str| self.window.root.find(name).map_or(0, |node| node.rect.h);
        let has_room = find("navigation") >= self.pages * PAGE_PITCH + find(TIP);
        self.window.show(TIP, has_room);
        self.window.arrange();
    }

    pub fn turn(&mut self, page: &Page, list: &Page) {
        self.settings = None;
        let chosen = if *list == Page::Discover { Click::Discover } else { Click::Installed };
        for click in [Click::Installed, Click::Discover, Click::Catalogue] {
            if let Some(mark) = self.window.node_at_mut(&[&click.name(), PAGE_SELECTED]) {
                mark.visible = click == chosen;
            }
        }
        self.window.show(&Click::Back.name(), matches!(page, Page::Plugin(_)));
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            items.scroll = 0;
        }
    }

    pub fn scroll(&mut self) -> i32 {
        lists::items_mut(&mut self.window.root, ROWS).map(|items| items.scroll).unwrap_or_default()
    }

    pub fn scroll_to(&mut self, scroll: i32) {
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            items.scroll = scroll;
        }
        self.window.arrange();
    }

    pub fn head(&mut self, heading: &Heading) {
        picture(&mut self.window.root, "page_icon", heading.icon);
        self.window.caption("page_title", heading.title);
        self.window.caption("page_summary", heading.summary);
        self.window.caption("status", heading.status);
    }

    pub fn fill(&mut self, ctx: &mut Ctx, content: &Content) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let mut page = match ctx.state.views.filled(PAGE, content.elements.clone(), &boot.content.ui, &mut ctx.state.text) {
            Ok(page) => page,
            Err(e) => return log::error!("the page of the plugins: {e}"),
        };
        for name in &content.on {
            if let Some(switch) = page.find_mut(name) {
                switch.state = Look::Selected;
            }
        }
        for card in &mut page.children {
            let height = card.rect.h;
            if let Some(back) = card.children.iter_mut().find(|child| &*child.name == CARD_BACK) {
                back.rect.h = height;
            }
        }
        if let Some(menu) = page.find_mut(&Click::Categories.name()) {
            ui::dropmenu::select(menu, content.category);
        }
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            items.children = page.children;
        }
        self.seat_settings();
        self.window.arrange();
        let (x, y) = ctx.state.ui.mouse;
        self.window.hover(x, y, false);
    }

    pub fn show_settings(&mut self, ctx: &Ctx, body: &Node, revision: u32) {
        if self.settings.as_ref().is_some_and(|settings| settings.revision == revision) {
            return;
        }
        self.settings = Some(Settings { body: body.clone(), revision });
        self.seat_settings();
        self.window.arrange();
        let (x, y) = ctx.state.ui.mouse;
        self.window.hover(x, y, false);
    }

    fn seat_settings(&mut self) {
        let Some((settings, seat)) = self.settings.as_ref().zip(self.window.root.find_mut(OWN_SETTINGS)) else { return };
        seat.rect.h = settings.body.rect.h;
        seat.children = vec![settings.body.clone()];
    }

    pub fn write_search(&mut self, state: &State, words: &str) {
        let editing = state.focus.as_ref().filter(|focus| focus.is(NAME, SEARCH));
        show_input(&mut self.window, SEARCH, words, Caret::of(editing));
    }
}

const TIP_TITLE: &str = "tip_title";
const TIP_TEXT: &str = "tip_text";
