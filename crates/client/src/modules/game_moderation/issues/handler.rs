use proto::messages::{CfhChatlog, ModeratorToolPreferences, ModeratorUserInfo};
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::State;
use ui::window::Window;

use super::super::event::Anchor;
use super::super::evidence::{self, Evidence, EvidenceClick, Highlighted};
use super::super::look::{Look, caption, has, numbered};
use super::super::sanction::TOPICS;
use super::super::shelf::{Shelf, Tool, clamp_inside, move_to};
use super::super::user_panel::{self, UserAction, UserPanel};
use super::bundle::{Bundle, Case};
use super::names;
use crate::windows::lists;

pub const VIEW: &str = "issue_handler";
pub const CALLER: &str = "caller_user_info";
pub const REPORTED: &str = "reported_user_info";
const REPORTED_CAPTION: &str = "reported_user_info_caption";
const COLUMN: &str = "issue_cont";
const ISSUES: &str = "issues_item_list";
const MESSAGES: &str = "msg_item_list";
const CHAT: &str = "chat_cont";
const NEXT: &str = "handle_next_checkbox";
const SANCTION: &str = "sanction_label";
const ROW_PREFIX: &str = "case_";
const FIRST_FACE: &str = "Volter Bold";
const FACE: &str = "Volter";
const MESSAGE_MARGIN: i32 = 10;
const PREFERENCES_PAUSE: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Caller,
    Reported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerClick {
    Close,
    Useless,
    Resolved,
    Sanction,
    Release,
    Topics,
    Next,
    Issue(i32),
    User(Side, UserAction),
    Evidence(EvidenceClick),
}

struct Templates {
    issue: Node,
    message: Node,
}

pub struct Handler {
    pub bundle_id: i32,
    pub reported_id: i32,
    pub issue_id: i32,
    pub window: Window,
    pub caller: Option<UserPanel>,
    pub reported: Option<UserPanel>,
    templates: Option<Templates>,
    evidence: Evidence,
    received: Option<CfhChatlog>,
    waiting: bool,
    cases: Vec<Case>,
    first: i32,
    now_ms: f64,
    column_extra: i32,
    opened_at: f64,
    sent: ModeratorToolPreferences,
    stale: bool,
    dirty: bool,
}

fn first_row(root: &mut Node, list: &str) -> Option<Node> {
    let items = lists::items_mut(root, list)?;
    (!items.children.is_empty()).then(|| items.children.remove(0))
}

fn button(path: &[String]) -> Option<HandlerClick> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => HandlerClick::Close,
            "close_useless" => HandlerClick::Useless,
            "close_resolved" => HandlerClick::Resolved,
            "close_sanction" => HandlerClick::Sanction,
            "release" => HandlerClick::Release,
            TOPICS => HandlerClick::Topics,
            NEXT => HandlerClick::Next,
            _ => return None,
        })
    })
}

fn limited(size: i32, (least, most): (i32, i32)) -> i32 {
    let size = size.max(least);
    if most > 0 { size.min(most) } else { size }
}

impl Tool for Handler {
    type Key = i32;

    fn key(&self) -> &i32 {
        &self.bundle_id
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        if self.window.take_resize().is_some_and(|(_, height)| height != 0) {
            self.fit_lists();
        }
        if std::mem::take(&mut self.stale) {
            self.list_issues(look);
            self.list_messages(look);
            self.dirty = true;
        }
        if let Some(log) = self.received.take() {
            let highlighted = Highlighted { first: Some(log.caller_id), second: Some(log.reported_id) };
            self.evidence.show(&mut self.window, vec![log.record], highlighted, look);
        }
        if self.evidence.prepare(&mut self.window, look) || std::mem::take(&mut self.dirty) {
            look.arrange(&mut self.window);
        }
    }
}

impl Handler {
    pub fn new(mut root: Node, evidence: Option<(Node, Node)>, bundle: &Bundle, now: f64, sent: ModeratorToolPreferences) -> Self {
        let templates = first_row(&mut root, ISSUES).zip(first_row(&mut root, MESSAGES));
        let column_extra = root.find(COLUMN).map_or(0, |column| column.rect.h) - root.rect.h;
        let mut window = Window::new(root);
        window.enable("move_to_player_support", false);
        window.select(NEXT, true);
        Self {
            bundle_id: bundle.id,
            reported_id: bundle.reported_id,
            issue_id: bundle.first().map_or(0, |case| case.issue.id),
            window,
            caller: None,
            reported: None,
            templates: templates.map(|(issue, message)| Templates { issue, message }),
            evidence: Evidence::new(evidence),
            received: None,
            waiting: true,
            cases: Vec::new(),
            first: 0,
            now_ms: 0.0,
            column_extra,
            opened_at: now,
            sent,
            stale: false,
            dirty: true,
        }
    }

    pub fn open(shelf: &mut Shelf<Self>, mut handler: Self, desktop: (i32, i32)) {
        let ModeratorToolPreferences { x, y, width, height } = handler.sent;
        let window = &mut handler.window;
        if shelf.close(&handler.bundle_id) {
            let root = &mut *window.root;
            root.resize(limited(width, root.width_limits), limited(height, root.height_limits));
            move_to(window, (x, y));
            handler.fit_lists();
        } else {
            move_to(window, (x, y));
            clamp_inside(window, desktop);
        }
        shelf.put(handler);
    }

    pub fn hide_reported(&mut self) {
        if let Some(column) = self.window.node_mut(COLUMN) {
            column.children.retain(|child| !matches!(&*child.name, REPORTED | REPORTED_CAPTION));
        }
    }

    pub fn refresh(&mut self, bundle: &Bundle, now_ms: f64) {
        self.cases = bundle.cases().to_vec();
        self.first = bundle.first().map_or(0, |case| case.issue.id);
        self.now_ms = now_ms;
        self.stale = true;
    }

    pub fn select_issue(&mut self, issue_id: i32) -> Option<i32> {
        let case = self.cases.iter().find(|case| case.issue.id == issue_id)?;
        self.issue_id = issue_id;
        let reporter = Some(case.issue.reporter_id).filter(|reporter| *reporter != 0)?;
        self.waiting = true;
        Some(reporter)
    }

    pub fn receive_chat(&mut self, log: &CfhChatlog) {
        if self.waiting && log.call_id == self.issue_id {
            self.waiting = false;
            self.received = Some(log.clone());
        }
    }

    pub fn receive_user(&mut self, info: &ModeratorUserInfo) {
        for (panel, name) in [(&mut self.caller, CALLER), (&mut self.reported, REPORTED)] {
            if let (Some(panel), Some(host)) = (panel.as_mut(), self.window.root.find_mut(name)) {
                self.dirty |= panel.receive(host, info);
            }
        }
    }

    pub fn show_sanction(&mut self, account_id: i32, text: &str) {
        if account_id == self.reported_id {
            caption(&mut self.window.root, SANCTION, text);
            self.dirty = true;
        }
    }

    pub fn close_chat(&mut self) {
        self.window.root.take(CHAT);
        self.dirty = true;
    }

    pub fn takes_next(&self) -> bool {
        self.window.root.find(NEXT).is_some_and(|check| check.state == State::Selected)
    }

    pub fn toggle_next(&mut self) {
        let next = self.takes_next();
        self.window.select(NEXT, !next);
    }

    pub fn moved(&mut self, now: f64) -> Option<ModeratorToolPreferences> {
        let bounds = self.window.bounds();
        let placed = ModeratorToolPreferences { x: bounds.x, y: bounds.y, width: bounds.w, height: bounds.h };
        if placed == self.sent || now - self.opened_at <= PREFERENCES_PAUSE {
            return None;
        }
        self.sent = placed;
        Some(placed)
    }

    pub fn chat_bounds(&self) -> ui::skin::Rect {
        self.window.root.find(CHAT).map(|chat| chat.rect).unwrap_or_default()
    }

    pub fn anchor(&self) -> Anchor {
        Anchor::right_of(self.window.bounds())
    }

    pub fn click(&self, path: &[String], variables: &assets::gamedata::Variables) -> Option<HandlerClick> {
        if let Some(row) = numbered(path, ROW_PREFIX) {
            return self.cases.get(row).map(|case| HandlerClick::Issue(case.issue.id));
        }
        for (side, name) in [(Side::Caller, CALLER), (Side::Reported, REPORTED)] {
            if has(path, name) {
                return user_panel::classify(path).map(|action| HandlerClick::User(side, action));
            }
        }
        if has(path, evidence::LIST) {
            return self.evidence.click(path, variables).map(HandlerClick::Evidence);
        }
        button(path)
    }

    fn fit_lists(&mut self) {
        let height = self.window.root.rect.h + self.column_extra;
        let Some(column) = self.window.node_mut(COLUMN) else { return };
        let spacing = column.var("spacing").and_then(|spacing| spacing.parse().ok()).unwrap_or(0);
        let gaps = spacing * (column.children.len() as i32 - 1).max(0);
        let lists = [ISSUES, MESSAGES];
        let fixed: i32 = column.children.iter().filter(|child| !lists.contains(&&*child.name)).map(|child| child.rect.h).sum();
        let each = ((height - fixed - gaps) / 2).max(0);
        for list in column.children.iter_mut().filter(|child| lists.contains(&&*child.name)) {
            let width = list.rect.w;
            list.resize(width, each);
        }
        self.dirty = true;
    }

    fn list_issues(&mut self, look: &Look) {
        let (Some(templates), Some(items)) = (&self.templates, lists::items_mut(&mut self.window.root, ISSUES)) else { return };
        let several = self.cases.len() > 1;
        items.children.clear();
        for (index, case) in self.cases.iter().enumerate() {
            let mut row = templates.issue.clone();
            row.name = format!("{ROW_PREFIX}{index}").into();
            row.background = index % 2 == 0;
            caption(&mut row, "reporter", &case.issue.reporter_name);
            caption(&mut row, "type", names::source(case.issue.category_id));
            caption(&mut row, "category", &names::category(look.texts, case.issue.reported_category_id));
            caption(&mut row, "time_open", &case.open_time(self.now_ms));
            if let Some(category) = row.find_mut("category") {
                let face = if several && case.issue.id == self.first { FIRST_FACE } else { FACE };
                category.vars.insert("font_face".into(), face.into());
            }
            items.children.push(row);
        }
    }

    fn list_messages(&mut self, look: &mut Look) {
        let (Some(templates), Some(items)) = (&self.templates, lists::items_mut(&mut self.window.root, MESSAGES)) else { return };
        let width = items.rect.w;
        items.children.clear();
        for (index, case) in self.cases.iter().enumerate() {
            let mut row = templates.message.clone();
            row.background = index % 2 == 0;
            row.rect.w = width;
            row.params |= PARENT_CONTEXT;
            row.vars.insert("editable".into(), "false".into());
            row.caption = format!("{}: {}", case.issue.reporter_name, case.issue.message);
            row.rect.h = look.text_height(&row) + MESSAGE_MARGIN;
            items.children.push(row);
        }
    }
}

#[cfg(test)]
mod tests {
    use assets::gamedata::Variables;
    use proto::messages::Issue;
    use ui::skin::Rect;

    use super::*;

    fn part(name: &str, height: i32) -> Node {
        Node { name: name.into(), rect: Rect::new(0, 0, 280, height), ..Node::default() }
    }

    fn bundle() -> Bundle {
        let issue = Issue { id: 5, reporter_id: 9, reported_id: 30, ..Issue::default() };
        Bundle::new(2, Case { issue, received_ms: 0.0 })
    }

    fn handler() -> Handler {
        let mut column = part(COLUMN, 624);
        column.children = vec![part("issues_header", 13), part(ISSUES, 70), part(MESSAGES, 70), part(REPORTED, 207)];
        column.vars.insert("spacing".into(), "3".into());
        let root = Node {
            rect: Rect::new(0, 0, 750, 650),
            width_limits: (750, 750),
            height_limits: (390, 0),
            children: vec![column, part(NEXT, 17)],
            ..Node::default()
        };
        let mut handler = Handler::new(root, None, &bundle(), 10.0, ModeratorToolPreferences::default());
        handler.refresh(&bundle(), 0.0);
        handler
    }

    #[test]
    fn both_lists_share_the_height_the_rest_of_the_column_leaves() {
        let mut handler = handler();
        handler.fit_lists();
        let height = |handler: &Handler, name: &str| handler.window.root.find(name).map(|list| list.rect.h);
        assert_eq!((height(&handler, ISSUES), height(&handler, MESSAGES)), (Some(197), Some(197)));
        handler.hide_reported();
        handler.fit_lists();
        assert_eq!(height(&handler, ISSUES), Some(302));
    }

    #[test]
    fn the_window_is_remembered_only_after_a_while() {
        let mut handler = handler();
        assert_eq!(handler.moved(15.0), None);
        assert_eq!(handler.moved(15.1), Some(ModeratorToolPreferences { x: 0, y: 0, width: 750, height: 650 }));
        assert_eq!(handler.moved(16.0), None);
    }

    #[test]
    fn a_handler_opened_again_takes_the_remembered_size() {
        let mut shelf = Shelf::default();
        Handler::open(&mut shelf, handler(), (1000, 800));
        assert_eq!(shelf.find_mut(&2).map(|handler| handler.window.bounds()), Some(Rect::new(0, 0, 750, 650)));
        let mut again = handler();
        again.sent = ModeratorToolPreferences { x: 20, y: 30, width: 100, height: 100 };
        Handler::open(&mut shelf, again, (1000, 800));
        assert_eq!(shelf.find_mut(&2).map(|handler| handler.window.bounds()), Some(Rect::new(20, 30, 750, 390)));
    }

    #[test]
    fn clicks_tell_both_users_apart() {
        let handler = handler();
        let click = |names: &[&str]| {
            let path: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
            handler.click(&path, &Variables::default())
        };
        assert_eq!(click(&[CALLER, "user_info", "message_but"]), Some(HandlerClick::User(Side::Caller, UserAction::Message)));
        assert_eq!(click(&[REPORTED, "user_info", "chatlog_but"]), Some(HandlerClick::User(Side::Reported, UserAction::Chatlog)));
        assert_eq!((click(&[ISSUES, "case_0"]), click(&[ISSUES, "case_4"])), (Some(HandlerClick::Issue(5)), None));
        assert_eq!(click(&["buttons", "close_useless"]), Some(HandlerClick::Useless));
    }
}
