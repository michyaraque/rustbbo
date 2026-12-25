use std::ops::Range;

use crate::content::localization::Params;
use assets::gamedata::Variables;
use ui::layout::Node;
use ui::skin::State as WidgetState;
use ui::window::Window;

use super::controls::{Access, Click, Control, KeyLook, Line, Page, WORD_FIELD};
use super::place::Section;
use super::texts::Texts;
use crate::additions::AddedTab;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::Stats;
use crate::views::Views;
use crate::widgets::slider;
use crate::windows::{disable_section, lists, text_width};

pub const VIEW: &str = "settings_window";
const CONTROLS: &str = "settings_controls";
const ROWS: &str = "rows";
const RESET: &str = "reset";
const TIP: &str = "tip";
const HEADING: &str = "section_of_";
const PAGE_TEMPLATE: &str = "page_template";
const PAGE_SELECTED: &str = "page_selected";
const ADDED_ICON: &str = "reward_track_tasks_place_item";
const MOST_ADDED: usize = 8;
const PAGE_PITCH: i32 = 51;
const WIDTH: i32 = 720;
const HEIGHT: i32 = 651;
const LEAST_HEIGHT: i32 = 360;
const DESKTOP_MARGIN: i32 = 10;
const NAVIGATION_PADDING: i32 = 6;
const PAGE_GAP: i32 = 3;
const LEAST_HINTED_PITCH: i32 = 40;
const NAME_AND_HINT: i32 = 34;
const RIGHT_EDGE: i32 = 464;
const TEXT_GAP: i32 = 8;
const LONE_TITLE_Y: i32 = 11;
const SEGMENT_GAP: i32 = 5;
const NARROW_SEGMENT: i32 = 35;
const WIDE_SEGMENTS: usize = 3;
const LABEL_PADDING: i32 = 10;
const FAINT_TEXT: &str = "0x999999";
const WAITING_TEXT: &str = "0x397a91";
const CHOSEN_TEXT: &str = "0xffffff";
const WAITING_BOX: u32 = 0xc3d8df;
const UNAVAILABLE: f32 = 0.4;
const MIB: u64 = 1 << 20;

pub struct SettingsWindow {
    pub window: Window,
    templates: Node,
    entry: Node,
    added: Vec<(u32, String)>,
    open: Option<u32>,
    page: Page,
    fitted: i32,
}

fn caption(root: &mut Node, name: &str, text: impl Into<String>) {
    if let Some(node) = root.find_mut(name) {
        node.caption = text.into();
    }
}

fn picture(root: &mut Node, name: &str, asset: &str) {
    if let Some(node) = root.find_mut(name) {
        node.vars.insert("asset_uri".into(), asset.into());
    }
}

fn text_color(root: &mut Node, name: &str, color: &str) {
    if let Some(node) = root.find_mut(name) {
        node.vars.insert("text_color".into(), color.into());
    }
}

fn width(node: &mut Node, width: i32) {
    let height = node.rect.h;
    node.resize(width, height);
}

fn heading(section: Section) -> String {
    format!("{HEADING}{}", section.slug())
}

fn rows_of(lines: &[Node], section: Section) -> Range<usize> {
    let heading = heading(section);
    let Some(start) = lines.iter().position(|line| *line.name == *heading).map(|at| at + 1) else { return 0..0 };
    let rows = lines[start..].iter().take_while(|line| !line.name.starts_with(HEADING)).count();
    start..start + rows
}

struct Builder<'a> {
    templates: &'a Node,
    ui: &'a UiContent,
    cache: &'a mut TextCache,
    editing_word: bool,
}

impl Builder<'_> {
    fn template(&self, name: &str) -> Node {
        self.templates.find(name).cloned().unwrap_or_default()
    }

    fn section(&mut self, own: Section, title: &str) -> Node {
        let mut section = self.template("section");
        section.name = heading(own).into();
        caption(&mut section, "section_title", title);
        let measured = section.find("section_title").map_or(0, |node| text_width(self.ui, self.cache, node));
        if let Some(label) = section.find_mut("section_label") {
            width(label, measured + LABEL_PADDING);
        }
        section
    }

    fn setting(&mut self, title: &str, detail: &str, control: &Control, access: Access) -> Node {
        let mut row = self.template("setting");
        let controls = self.control(control);
        let left = controls.iter().map(|node| node.rect.x).min().unwrap_or(RIGHT_EDGE);
        for (name, text) in [("setting_title", title), ("setting_detail", detail)] {
            if let Some(node) = row.find_mut(name) {
                node.caption = text.into();
                width(node, left - TEXT_GAP - node.rect.x);
            }
        }
        if detail.is_empty()
            && let Some(title) = row.find_mut("setting_title")
        {
            title.rect.y = LONE_TITLE_Y;
        }
        row.children.extend(controls);
        if access == Access::Locked {
            disable_section(&mut row, true);
        }
        row
    }

    fn control(&self, control: &Control) -> Vec<Node> {
        match control {
            Control::None => Vec::new(),
            Control::Menu { choice, items, selected } => {
                let mut menu = self.template("menu");
                menu.name = choice.name().into();
                ui::dropmenu::populate(&mut menu, items.clone());
                ui::dropmenu::select(&mut menu, *selected);
                vec![menu]
            }
            Control::Segments { segments, labels, selected, available } => labels
                .iter()
                .enumerate()
                .map(|(index, label)| {
                    let name = Click::Segment(*segments, index).name();
                    self.segment(name, label, (index, labels.len()), index == *selected, index < *available)
                })
                .collect(),
            Control::Switch { switch, on } => {
                let mut node = self.template("switch");
                node.name = Click::Switch(*switch).name().into();
                node.state = if *on { WidgetState::Selected } else { WidgetState::Default };
                vec![node]
            }
            Control::Slider { slider, position, label } => {
                let mut node = self.template("slider");
                caption(&mut node, "slider_value", label.as_str());
                slider::place(&mut node, *position);
                if let Some(area) = node.find_mut("slider_area") {
                    area.name = Click::Slider(*slider).name().into();
                }
                vec![node]
            }
            Control::Key { shortcut, label, look } => {
                let mut node = self.template("key");
                node.name = Click::Key(*shortcut).name().into();
                caption(&mut node, "key_label", label.as_str());
                match look {
                    KeyLook::Bound => {}
                    KeyLook::Unbound => text_color(&mut node, "key_label", FAINT_TEXT),
                    KeyLook::Waiting => {
                        text_color(&mut node, "key_label", WAITING_TEXT);
                        if let Some(key_box) = node.find_mut("key_box") {
                            key_box.color = Some(WAITING_BOX);
                        }
                    }
                }
                vec![node]
            }
            Control::Button { button, label } => vec![self.action(Click::Button(*button), label)],
            Control::Word { label } => {
                let mut field = self.template("field");
                if let Some(input) = field.find_mut(WORD_FIELD) {
                    input.vars.insert("caret".into(), if self.editing_word { "true" } else { "false" }.into());
                }
                vec![field, self.action(Click::Button(super::controls::Button::AddWord), label)]
            }
        }
    }

    fn action(&self, click: Click, label: &str) -> Node {
        let mut button = self.template("action");
        button.set_caption(label);
        button.name = click.name().into();
        button
    }

    fn segment(&self, name: String, label: &str, (index, count): (usize, usize), chosen: bool, available: bool) -> Node {
        let mut node = self.template("segment");
        let size = if count > WIDE_SEGMENTS { NARROW_SEGMENT } else { node.rect.w };
        let shrink = node.rect.w - size;
        for part in &mut node.children {
            width(part, part.rect.w - shrink);
            if !available {
                part.blend = UNAVAILABLE;
            }
        }
        node.rect.w = size;
        node.rect.x = RIGHT_EDGE - (count - index) as i32 * (size + SEGMENT_GAP) + SEGMENT_GAP;
        node.name = name.into();
        caption(&mut node, "segment_label", label);
        if chosen {
            text_color(&mut node, "segment_label", CHOSEN_TEXT);
        }
        let hidden = if chosen { "segment_other" } else { "segment_chosen" };
        node.children.retain(|part| &*part.name != hidden);
        node
    }
}

pub struct Look<'a> {
    pub ui: &'a UiContent,
    pub cache: &'a mut TextCache,
    pub draft: &'a str,
    pub editing_word: bool,
}

impl SettingsWindow {
    pub fn new(views: &mut Views, ui: &UiContent, localization: &Variables, cache: &mut TextCache, texts: &Texts) -> Option<Self> {
        let templates = views.root(CONTROLS, ui, localization, cache, &[])?;
        let captions = [
            (VIEW, texts.title.to_string()),
            ("applied", texts.applied.to_string()),
            (RESET, texts.reset.to_string()),
            ("tip_title", texts.tip.title.to_string()),
            ("tip_text", texts.tip.detail.to_string()),
        ];
        let mut window = views.window(VIEW, ui, localization, cache, &captions)?;
        let mut entry_template = Node::default();
        if let Some(navigation) = window.node_mut("navigation") {
            let at = navigation.children.iter().position(|child| &*child.name == PAGE_TEMPLATE)?;
            let template = navigation.children.remove(at);
            entry_template = template.clone();
            navigation.children.extend(Page::available().iter().map(|&page| {
                let words = texts.page(page);
                let mut entry = template.clone();
                entry.name = Click::Page(page).name().into();
                caption(&mut entry, "page_name", words.name);
                caption(&mut entry, "page_hint", words.hint);
                picture(&mut entry, "page_image", page.icon());
                entry
            }));
        }
        let mut view = Self { window, templates, entry: entry_template, added: Vec::new(), open: None, page: Page::Graphics, fitted: 0 };
        view.stack_pages(PAGE_PITCH);
        view.turn(Page::Graphics, texts);
        Some(view)
    }

    pub fn page(&self) -> Page {
        self.page
    }

    fn entries(&self) -> Vec<String> {
        let own = Page::available().iter().map(|&page| Click::Page(page).name());
        own.chain(self.added.iter().map(|(id, _)| Click::Added(*id).name())).collect()
    }

    fn mark(&mut self, chosen: &str) {
        for name in self.entries() {
            if let Some(mark) = self.window.node_at_mut(&[&name, PAGE_SELECTED]) {
                mark.visible = name == chosen;
            }
        }
    }

    pub fn set_added(&mut self, tabs: &[AddedTab]) {
        let tabs = &tabs[..tabs.len().min(MOST_ADDED)];
        if self.added.iter().map(|(id, title)| (*id, title)).eq(tabs.iter().map(|tab| (tab.id, &tab.title))) {
            return;
        }
        let gone: Vec<String> = self.added.iter().map(|(id, _)| Click::Added(*id).name()).collect();
        self.added = tabs.iter().map(|tab| (tab.id, tab.title.clone())).collect();
        if let Some(navigation) = self.window.node_mut("navigation") {
            navigation.children.retain(|child| !gone.iter().any(|name| *name == *child.name));
            navigation.children.extend(tabs.iter().map(|tab| {
                let mut entry = self.entry.clone();
                entry.name = Click::Added(tab.id).name().into();
                caption(&mut entry, "page_name", tab.title.as_str());
                caption(&mut entry, "page_hint", "");
                picture(&mut entry, "page_image", ADDED_ICON);
                entry
            }));
        }
        self.fitted = 0;
        let chosen = self.open.map_or_else(|| Click::Page(self.page).name(), |id| Click::Added(id).name());
        self.mark(&chosen);
    }

    pub fn open_added(&self) -> Option<u32> {
        self.open
    }

    pub fn turn_added(&mut self, tab: u32) {
        let Some((_, title)) = self.added.iter().find(|(id, _)| *id == tab).cloned() else { return };
        self.open = Some(tab);
        self.mark(&Click::Added(tab).name());
        self.window.caption("page_title", title);
        self.window.caption("page_summary", "");
        picture(&mut self.window.root, "page_icon", ADDED_ICON);
        for name in ["frame_rate", "graphics_memory", RESET] {
            self.window.show(name, false);
        }
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            items.scroll = 0;
            items.children.clear();
        }
    }

    pub fn show_added(&mut self, body: &Node) {
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            items.children = vec![body.clone()];
        }
        self.window.arrange();
    }

    pub fn turn(&mut self, page: Page, texts: &Texts) {
        self.page = page;
        self.open = None;
        self.mark(&Click::Page(page).name());
        let words = texts.page(page);
        self.window.caption("page_title", words.name);
        self.window.caption("page_summary", words.summary);
        picture(&mut self.window.root, "page_icon", page.icon());
        for name in ["frame_rate", "graphics_memory"] {
            self.window.show(name, page == Page::Graphics);
        }
        self.window.show(RESET, page != Page::Account);
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            items.scroll = 0;
        }
    }

    pub fn fill(&mut self, lines: &[Line], look: &mut Look) {
        let mut builder = Builder { templates: &self.templates, ui: look.ui, cache: look.cache, editing_word: look.editing_word };
        let rows = lines
            .iter()
            .map(|line| match line {
                Line::Section(section, title) => builder.section(*section, title),
                Line::Setting { title, detail, control, access } => builder.setting(title, detail, control, *access),
            })
            .collect();
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            items.children = rows;
        }
        self.window.caption(WORD_FIELD, look.draft);
        self.window.arrange();
    }

    pub fn paint_rows(&mut self, section: Section, color: u32) {
        if let Some(items) = lists::items_mut(&mut self.window.root, ROWS) {
            let rows = rows_of(&items.children, section);
            items.children[rows].iter_mut().for_each(|row| row.color = Some(color));
        }
    }

    pub fn scroll_to(&mut self, section: Section) {
        let Some(items) = lists::items_mut(&mut self.window.root, ROWS) else { return };
        let rows = &items.children[rows_of(&items.children, section)];
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return };
        let (top, bottom, room) = (first.rect.y, last.rect.y + last.rect.h, items.rect.h);
        if bottom > room {
            items.scroll = top - (room - (bottom - top)).max(first.rect.h) / 2;
        }
        self.window.arrange();
    }

    pub fn fit(&mut self, desktop: (i32, i32)) {
        let height = (desktop.1 - DESKTOP_MARGIN).clamp(LEAST_HEIGHT, HEIGHT);
        if self.fitted == height {
            return;
        }
        self.fitted = height;
        self.window.root.resize(WIDTH, height);
        let room = self.window.root.find("navigation").map_or(0, |navigation| navigation.rect.h);
        let entries = self.entries().len() as i32;
        let pages = entries * PAGE_PITCH;
        let tip = self.window.root.find(TIP).map_or(0, |tip| tip.rect.h);
        self.window.show(TIP, room >= pages + tip);
        self.stack_pages((room - 2 * NAVIGATION_PADDING) / entries);
        self.window.arrange();
    }

    fn stack_pages(&mut self, room: i32) {
        let pitch = room.min(PAGE_PITCH);
        let height = pitch - PAGE_GAP;
        for (index, name) in (0..).zip(self.entries()) {
            let Some(entry) = self.window.node_mut(&name) else { continue };
            (entry.rect.y, entry.rect.h) = (NAVIGATION_PADDING + index * pitch, height);
            let hinted = pitch >= LEAST_HINTED_PITCH;
            for part in &mut entry.children {
                match &*part.name {
                    PAGE_SELECTED | "page_image" => part.rect.h = height,
                    "page_hint" => part.visible = hinted,
                    "page_name" => part.rect.y = if hinted { (height - NAME_AND_HINT) / 2 } else { (height - part.rect.h) / 2 },
                    _ => {}
                }
            }
            let below = entry.find("page_name").map_or(0, |name| name.rect.y + name.rect.h);
            if let Some(hint) = entry.find_mut("page_hint") {
                hint.rect.y = below;
            }
        }
    }

    pub fn show_performance(&mut self, stats: &Stats, texts: &Texts) {
        self.window.caption("frame_rate", format!("{:.0} FPS · {:.1} ms", stats.fps, stats.frame_ms));
        let memory = stats.gpu_memory.map(|bytes| texts.video_memory.fill_param("size", &(bytes / MIB).to_string()));
        let parts: Vec<String> = stats.adapter.as_ref().map(|adapter| adapter.api.to_string()).into_iter().chain(memory).collect();
        self.window.caption("graphics_memory", parts.join(" · "));
    }

    pub fn slider_value(&self, area: &str, x: i32) -> Option<f32> {
        let track = self.window.rect_at(&[area, slider::TRACK])?;
        let knob = self.window.rect_at(&[area, slider::KNOB])?;
        Some(slider::position(track.x, track.w, knob.w, x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_has_the_rows_up_to_the_next_one() {
        let line = |name: String| Node { name: name.into(), ..Node::default() };
        let row = || line("setting".into());
        let lines = [line(heading(Section::Screen)), row(), line(heading(Section::Lighting)), row(), row()];
        assert_eq!([Section::Screen, Section::Lighting, Section::Wired].map(|section| rows_of(&lines, section)), [1..2, 3..5, 0..0]);
    }
}
