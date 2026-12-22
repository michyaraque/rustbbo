use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use proto::messages::{ForumData, ForumThread, ForumsList};
use render::Quad;
use ui::layout::Node;
use ui::skin::State as WidgetState;
use ui::window::Window;

use super::data::{MessagesPage, Pages, ReadMarks, ThreadsPage};
use super::messages::{self, FIGURE_PREFIX, Freshness, MessageBody, message_row};
use super::rows::{self, GROUP_ICON, Look, forum_row, set_caption, set_visible, thread_row};
use super::texts::Texts;
use super::top;
use crate::content::UiContent;
use crate::host::{Ctx, Frame, State};
use crate::imaging::badge_slots::BadgeSlots;
use crate::imaging::portrait::Faces;
use crate::windows::html_labels::HtmlLabels;
use crate::windows::{WindowPainter, autosize, lists};

const LIST: &str = "scrollable_message_list";
const LIST_HEADER: &str = "list_header";
const STATUS: &str = "status";
const POST: &str = "post_button";
const DEFAULT_Y: i32 = 100;
const LIST_MARGIN: i32 = 2;
const FIT_PASSES: usize = 2;
const SOUTH_EAST: u8 = 2;
const PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
const SHORTCUTS: [(&str, &str); 3] = [
    ("my", "groupforum.view.shortcuts.my"),
    ("active", "groupforum.view.shortcuts.active"),
    ("popular", "groupforum.view.shortcuts.popular"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Forums,
    Threads,
    Messages,
}

struct Figure {
    slot: String,
    figure: String,
    quads: Vec<Quad>,
}

pub struct ForumWindow {
    pub window: Window,
    pub page: Page,
    pub pages: Pages,
    labels: HtmlLabels,
    badges: BadgeSlots,
    bodies: Vec<MessageBody>,
    figures: Vec<Figure>,
    read_index: i32,
    composer: Composer,
    unread_forums: i32,
    fitted: Option<i32>,
    reveal: Option<usize>,
    dirty: bool,
    placed: bool,
}

impl ForumWindow {
    pub fn new(ui: &UiContent) -> Self {
        let root = ui.forums.window.root.clone();
        Self {
            window: Window::new(root),
            page: Page::Forums,
            pages: Pages::new(0, 0),
            labels: HtmlLabels::default(),
            badges: BadgeSlots::default(),
            bodies: Vec::new(),
            figures: Vec::new(),
            read_index: -1,
            composer: Composer::default(),
            unread_forums: 0,
            fitted: None,
            reveal: None,
            dirty: true,
            placed: false,
        }
    }

    fn reset(&mut self, page: Page, pages: Pages) {
        (self.page, self.pages) = (page, pages);
        self.labels.clear();
        self.badges.clear();
        self.bodies.clear();
        self.figures.clear();
        self.reveal = None;
        self.invalidate();
    }

    fn invalidate(&mut self) {
        self.fitted = None;
        self.dirty = true;
    }

    fn set_rows(&mut self, rows: Vec<Node>) {
        if let Some(items) = lists::items_mut(&mut self.window.root, LIST) {
            items.children = rows;
            items.scroll = 0;
        }
    }

    fn replace_row(&mut self, index: usize, row: Node) {
        if let Some(slot) = lists::items_mut(&mut self.window.root, LIST).and_then(|items| items.children.get_mut(index)) {
            *slot = row;
        }
        self.invalidate();
    }

    fn set_status(&mut self, html: &str, look: &mut Look) {
        if let (Some(node), Some(template)) = (self.window.root.find_mut(STATUS), look.ui.forums.window.root.find(STATUS)) {
            *node = template.clone();
            self.labels.attach(node, "status_text", html, look.ui, look.cache);
        }
    }

    pub fn show_forums(&mut self, list: &ForumsList, look: &mut Look) {
        self.reset(Page::Forums, Pages::new(list.total_amount, list.start_index));
        let rows = list.forums.iter().enumerate().map(|(index, forum)| forum_row(forum, index, look, &mut self.labels)).collect();
        for forum in &list.forums {
            self.badges.show(format!("{GROUP_ICON}_{}", forum.group_id), &forum.icon);
        }
        self.set_rows(rows);
        let text = |part: &str| look.texts.get(&format!("groupforum.view.{part}.{}", list.list_code));
        self.window.caption(LIST_HEADER, text("forums_list"));
        top::show_list(&mut self.window.root, list.list_code, &text("forums_header"), &text("forums_description"));
        self.show_controls(None, look);
        self.set_status(&look.texts.get("groupforum.view.forums_list.status"), look);
    }

    pub fn show_threads(&mut self, forum: &ForumData, threads: &ThreadsPage, marks: &ReadMarks, look: &mut Look) {
        self.reset(Page::Threads, Pages::new(threads.total, threads.start));
        let rows = threads
            .threads
            .iter()
            .enumerate()
            .map(|(index, thread)| thread_row(thread, index, forum, marks, look, &mut self.labels))
            .collect();
        self.set_rows(rows);
        self.window.caption(LIST_HEADER, look.texts.get("groupforum.view.all_threads"));
        self.show_forum(forum, look);
        self.window.enable(POST, forum.can_post_thread());
        self.set_status(&look.texts.error("post_thread", &forum.post_thread_error), look);
    }

    pub fn update_thread(&mut self, index: usize, thread: &ForumThread, forum: &ForumData, marks: &ReadMarks, look: &mut Look) {
        if self.page == Page::Threads {
            let row = thread_row(thread, index, forum, marks, look, &mut self.labels);
            self.replace_row(index, row);
        }
    }

    pub fn show_messages(&mut self, forum: &ForumData, thread: &ForumThread, messages: &MessagesPage, read_index: i32, look: &mut Look) {
        self.reset(Page::Messages, Pages::new(messages.total, messages.start));
        self.read_index = read_index;
        let mut rows = Vec::with_capacity(messages.messages.len());
        for message in &messages.messages {
            let freshness = if message.message_index > read_index { Freshness::Unread } else { Freshness::Read };
            let (row, body) = message_row(message, forum, freshness, look);
            self.figures.push(Figure { slot: format!("{FIGURE_PREFIX}{}", body.id), figure: body.figure.clone(), quads: Vec::new() });
            self.bodies.push(body);
            rows.push(row);
        }
        self.set_rows(rows);
        self.window.caption(LIST_HEADER, thread.header.as_str());
        self.show_forum(forum, look);
        let (allowed, status) = if !forum.can_post_message() {
            (false, look.texts.error("post_message", &forum.post_message_error))
        } else if forum.can_moderate() || !thread.locked {
            (true, String::new())
        } else {
            (false, look.texts.error("post_in_locked", &forum.moderate_error))
        };
        self.window.enable(POST, allowed);
        self.set_status(&status, look);
    }

    pub fn update_message(&mut self, index: usize, messages: &MessagesPage, forum: &ForumData, look: &mut Look) {
        let Some(message) = messages.messages.get(index).filter(|_| self.page == Page::Messages) else { return };
        let (row, body) = message_row(message, forum, Freshness::Read, look);
        let prefix = format!("text_{}_", body.id);
        self.labels.retain(|slot| !slot.starts_with(&prefix));
        if let Some(known) = self.bodies.get_mut(index) {
            *known = body;
        }
        self.replace_row(index, row);
    }

    pub fn reveal(&mut self, index: usize) {
        self.reveal = Some(index);
    }

    fn show_forum(&mut self, forum: &ForumData, look: &mut Look) {
        top::show_group(&mut self.window.root, forum);
        self.badges.show(GROUP_ICON.to_owned(), &forum.summary.icon);
        self.show_controls(Some(forum), look);
    }

    fn show_controls(&mut self, forum: Option<&ForumData>, look: &mut Look) {
        let root = &mut self.window.root;
        set_visible(root, "settings_button", forum.is_some_and(|forum| forum.can_change_settings));
        let back = if self.page == Page::Messages { "groupforum.view.back" } else { "groupforum.view.mark_read" };
        set_caption(root, "back_button_label", &look.texts.get(back));
        set_visible(root, POST, self.page != Page::Forums);
        let post = if self.page == Page::Messages { "groupforum.view.reply" } else { "groupforum.view.start_thread" };
        set_caption(root, "post_button_label", &look.texts.get(post));
        set_caption(root, "page_info", &format!("{} / {}", self.pages.current + 1, self.pages.count));
        for (button, enabled) in [
            ("show_first", self.pages.has_previous()),
            ("show_previous", self.pages.has_previous()),
            ("show_next", self.pages.has_next()),
            ("show_last", self.pages.has_next()),
        ] {
            if let Some(node) = root.find_mut(button) {
                node.state = if enabled { WidgetState::Default } else { WidgetState::Disabled };
            }
        }
        self.show_shortcuts(look);
    }

    fn show_shortcuts(&mut self, look: &mut Look) {
        for (name, key) in SHORTCUTS {
            let html = if name == "my" && self.unread_forums > 0 {
                look.texts.with("groupforum.view.shortcuts.my.unread", &[("unread_count", &self.unread_forums.to_string())])
            } else {
                look.texts.get(key)
            };
            if let (Some(node), Some(template)) = (self.window.root.find_mut(name), look.ui.forums.window.root.find(name)) {
                *node = template.clone();
                self.labels.attach(node, &format!("shortcut_{name}"), &html, look.ui, look.cache);
            }
        }
    }

    pub fn set_unread_forums(&mut self, count: i32, look: &mut Look) {
        if self.unread_forums != count {
            self.unread_forums = count;
            self.show_shortcuts(look);
            self.dirty = true;
        }
    }

    fn fit_rows(&mut self, look: &mut Look) {
        for _ in 0..FIT_PASSES {
            self.window.arrange();
            let Some(items) = lists::items_mut(&mut self.window.root, LIST) else { return };
            let width = items.rect.w - LIST_MARGIN;
            if self.fitted == Some(width) {
                return;
            }
            self.fitted = Some(width);
            if self.page == Page::Messages {
                for (row, body) in items.children.iter_mut().zip(&self.bodies) {
                    messages::fit(row, body, width, look, &mut self.labels);
                }
            } else {
                items.children.iter_mut().for_each(|row| rows::stretch(row, width));
            }
        }
        self.window.arrange();
    }

    fn scroll_to_revealed(&mut self) {
        let Some(index) = self.reveal.take() else { return };
        let Some(items) = lists::items_mut(&mut self.window.root, LIST) else { return };
        let Some(before) = index.checked_sub(1).and_then(|before| items.children.get(before)) else { return };
        let bottom = before.rect.y + items.scroll + before.rect.h;
        items.scroll = bottom.clamp(0, (items.extent - items.rect.h).max(0));
        self.window.arrange();
    }

    pub fn link_at(&self, x: i32, y: i32) -> Option<String> {
        self.labels.link_at(&self.window, x, y)
    }

    fn draw_figures(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref() else { return };
        let Some(viewport) = self.window.rect_of(LIST) else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        for Figure { slot, figure, quads } in &mut self.figures {
            quads.clear();
            if self.window.rect_of(slot).is_none_or(|area| area.intersect(viewport).is_empty()) {
                continue;
            }
            let image = faces.avatar_image(&mut self.composer, &mut state.compositions, &parse_figure(figure), PORTRAIT, false, None);
            quads.extend(image.map(|image| Quad::sprite(image, 0.0, 0.0, false)));
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        self.badges.load(ctx, &mut self.window.root);
        let state = &mut *ctx.state;
        if self.window.take_resize().is_some() {
            self.dirty = true;
        }
        if std::mem::take(&mut self.dirty) {
            autosize(&mut self.window, ui, &mut state.text);
            self.fit_rows(&mut Look { ui, texts: Texts(&boot.gamedata), cache: &mut state.text });
            self.scroll_to_revealed();
        }
        let opening = !std::mem::replace(&mut self.placed, true);
        if opening {
            self.window.center(state.screen.size());
            self.window.origin.1 = DEFAULT_Y - self.window.root.rect.y;
        }
        self.labels.draw(&self.window, &mut state.text);
        self.draw_figures(state);
        let figures = self.figures.iter().map(|figure| (figure.slot.as_str(), figure.quads.as_slice()));
        let bitmaps: Vec<(&str, &[Quad])> = self.labels.bitmaps().chain(figures).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut self.window, &mut state.ui);
        if opening {
            state.ui.activate(self.window.id());
        }
    }
}
