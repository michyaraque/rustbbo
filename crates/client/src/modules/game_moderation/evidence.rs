use assets::gamedata::Variables;
use proto::messages::{ChatLine, ChatRecord, ChatRecordKind, ForumMessageState, ModerateMessage, ModerateThread};
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use super::actions::{go_to_room, open_url};
use super::event::{Anchor, ModerationEvent, ToolKind};
use super::look::{Look, caption, has, numbered, paint};
use crate::host::{Ctx, Event};
use crate::windows::lazy_list::LazyList;

pub const LIST: &str = "evidence_list";
const SCROLLER: &str = "scroller";
const SCROLLER_WIDTH: i32 = 22;
const LINE_PREFIX: &str = "chatline_";
const RECORD_PREFIX: &str = "record_";
const PRIMARY: &str = "btnHeaderAction";
const SECONDARY: &str = "btnHeaderAction2";
const TIME: &str = "time_txt";
const CHATTER: &str = "chatter_txt";
const MESSAGE: &str = "msg_txt";
const TEXT_MARGIN: i32 = 5;
const FIRST: u32 = 0xF0_D6A3;
const SECOND: u32 = 0xA3_BDF0;
const STRIPES: [u32; 2] = [0xC3_ECFA, 0xFF_FFFF];
const PHOTO_TOOL: &str = "stories.admin.tool.base.url";
const DEFAULT_PHOTO_TOOL: &str = "https://theallseeingeye.sulake.com/habbo-stories-admin/#/photos/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Highlighted {
    pub first: Option<i32>,
    pub second: Option<i32>,
}

impl Highlighted {
    fn color(self, user_id: i32) -> Option<u32> {
        if self.second == Some(user_id) { Some(SECOND) } else { (self.first == Some(user_id)).then_some(FIRST) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Record(usize),
    Line { record: usize, line: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceClick {
    User(i32),
    RoomTool(i32),
    ViewRoom(i32),
    OpenLink(String),
    HideThread { group_id: i32, thread_id: i32 },
    HideMessage { group_id: i32, thread_id: i32, message_id: i32 },
    OpenPage(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Kept,
    Closed,
}

struct Templates {
    record: Node,
    line: Node,
}

pub struct Evidence {
    templates: Option<Templates>,
    records: Vec<ChatRecord>,
    rows: Vec<Row>,
    highlighted: Highlighted,
    list: LazyList,
    base_width: i32,
    message_width: i32,
    remeasure: bool,
}

struct Heading {
    title: Option<String>,
    primary: Option<&'static str>,
    secondary: Option<&'static str>,
}

fn heading(record: &ChatRecord) -> Heading {
    let heading = |title: &str, primary, secondary| Heading { title: Some(title.into()), primary, secondary };
    match record.kind {
        ChatRecordKind::RoomChat if record.context.room_id > 0 => {
            heading(&format!("Room: {}", record.context.room_name), Some("Room tool"), Some("View room"))
        }
        ChatRecordKind::ImSession => heading("IM session", None, None),
        ChatRecordKind::ForumThread => heading("Forum thread", Some("Delete"), Some("Open thread")),
        ChatRecordKind::ForumMessage => heading("Forum message", Some("Delete"), Some("Open Message")),
        ChatRecordKind::Selfie => heading("Selfie report", Some("Room tool"), Some("View selfie")),
        ChatRecordKind::Photo => heading("Photo report", Some("Room tool"), Some("Moderate photo")),
        ChatRecordKind::RoomChat | ChatRecordKind::Simple | ChatRecordKind::Other(_) => {
            Heading { title: None, primary: None, secondary: None }
        }
    }
}

fn primary_click(record: &ChatRecord) -> Option<EvidenceClick> {
    let context = &record.context;
    let (group_id, thread_id) = (context.group_id, context.thread_id);
    match record.kind {
        ChatRecordKind::RoomChat if context.room_id > 0 => Some(EvidenceClick::RoomTool(context.room_id)),
        ChatRecordKind::Selfie | ChatRecordKind::Photo => Some(EvidenceClick::RoomTool(context.room_id)),
        ChatRecordKind::ForumThread => Some(EvidenceClick::HideThread { group_id, thread_id }),
        ChatRecordKind::ForumMessage => Some(EvidenceClick::HideMessage { group_id, thread_id, message_id: context.message_id }),
        _ => None,
    }
}

fn secondary_click(record: &ChatRecord, variables: &Variables) -> Option<EvidenceClick> {
    let context = &record.context;
    let (group_id, thread_id) = (context.group_id, context.thread_id);
    Some(match record.kind {
        ChatRecordKind::RoomChat if context.room_id > 0 => EvidenceClick::ViewRoom(context.room_id),
        ChatRecordKind::ForumThread => EvidenceClick::OpenLink(format!("groupforum/{group_id}/{thread_id}")),
        ChatRecordKind::ForumMessage => EvidenceClick::OpenLink(format!("groupforum/{group_id}/{thread_id}/{}", context.message_index)),
        ChatRecordKind::Selfie => EvidenceClick::OpenPage(context.url.clone()),
        ChatRecordKind::Photo => {
            let base = variables.get(PHOTO_TOOL).filter(|url| !url.is_empty()).unwrap_or_else(|| DEFAULT_PHOTO_TOOL.into());
            EvidenceClick::OpenPage(format!("{base}{}", context.extra_data_id))
        }
        _ => return None,
    })
}

struct LineSize {
    width: i32,
    message_width: i32,
    height: i32,
}

fn record_row(template: &Node, record: &ChatRecord, index: usize, width: i32) -> Node {
    let mut row = template.clone();
    row.name = format!("{RECORD_PREFIX}{index}").into();
    let Heading { title, primary, secondary } = heading(record);
    if let Some(title) = title {
        caption(&mut row, "text", &title);
    }
    if let Some(primary) = primary {
        caption(&mut row, PRIMARY, primary);
    }
    if let Some(button) = row.find_mut(SECONDARY) {
        button.visible = secondary.is_some();
        button.set_caption(secondary.unwrap_or_default());
    }
    let height = row.rect.h;
    row.resize(width, height);
    row
}

fn chatter(line: &ChatLine) -> &str {
    match line.user_id {
        0 => "Bot / pet",
        1.. => &line.user_name,
        _ => "-",
    }
}

fn line_row(template: &Node, line: &ChatLine, index: usize, color: u32, LineSize { width, message_width, height }: LineSize) -> Node {
    let mut row = template.clone();
    row.name = format!("{LINE_PREFIX}{index}").into();
    row.color = Some(color);
    let own_height = row.rect.h;
    row.resize(width, own_height);
    row.rect.h = height;
    for (name, text) in [(TIME, line.time.as_str()), (CHATTER, chatter(line)), (MESSAGE, &line.text)] {
        caption(&mut row, name, text);
        paint(&mut row, name, color);
        if let Some(text) = row.find_mut(name) {
            text.rect.h = height;
        }
    }
    if let Some(name) = row.find_mut(CHATTER) {
        name.vars.insert("underline".into(), if line.user_id > 0 { "true" } else { "false" }.into());
    }
    if let Some(message) = row.find_mut(MESSAGE) {
        message.rect.w = message_width;
    }
    row
}

impl Evidence {
    pub fn new(templates: Option<(Node, Node)>) -> Self {
        Self {
            templates: templates.map(|(record, line)| Templates { record, line }),
            records: Vec::new(),
            rows: Vec::new(),
            highlighted: Highlighted::default(),
            list: LazyList::default(),
            base_width: 0,
            message_width: 0,
            remeasure: false,
        }
    }

    pub fn take_templates(root: &mut Node) -> Option<(Node, Node)> {
        let list = root.find_mut(LIST)?;
        let mut rows = std::mem::take(&mut list.children).into_iter();
        Some((rows.next()?, rows.next()?))
    }

    fn line(&self, record: usize, line: usize) -> Option<&ChatLine> {
        self.records.get(record)?.lines.get(line)
    }

    fn heights(&self, templates: &Templates, message_width: i32, least: i32, look: &mut Look) -> Vec<i32> {
        let Some(mut message) = templates.line.find(MESSAGE).cloned() else { return Vec::new() };
        message.rect.w = message_width;
        let mut measure = |text: &str| {
            text.clone_into(&mut message.caption);
            (look.text_height(&message) + TEXT_MARGIN).max(least)
        };
        self.rows
            .iter()
            .map(|row| match *row {
                Row::Record(_) => templates.record.rect.h,
                Row::Line { record, line } => self.line(record, line).map_or(0, |line| measure(&line.text)),
            })
            .collect()
    }

    fn highlighted_row(&self) -> Option<usize> {
        self.records.iter().rev().find_map(|record| record.lines.iter().position(|line| line.highlighted))
    }

    fn set_records(&mut self, records: Vec<ChatRecord>, highlighted: Highlighted) {
        self.rows.clear();
        for (record, chat) in records.iter().enumerate() {
            self.rows.push(Row::Record(record));
            self.rows.extend((0..chat.lines.len()).map(|line| Row::Line { record, line }));
        }
        (self.records, self.highlighted) = (records, highlighted);
    }

    pub fn show(&mut self, window: &mut Window, records: Vec<ChatRecord>, highlighted: Highlighted, look: &mut Look) {
        self.set_records(records, highlighted);
        let Some(list) = window.root.find_mut(LIST) else { return };
        self.base_width = list.rect.w;
        if let (Some(row), Some(templates)) = (self.highlighted_row(), &self.templates) {
            let size = |name: &str| templates.line.find(name).map_or(Rect::default(), |node| node.rect);
            let first = self.heights(templates, size(MESSAGE).w, size(TIME).h, look);
            let total: i32 = first.iter().sum();
            if total > list.rect.h {
                list.scroll = first[..row].iter().sum::<i32>().min(total - list.rect.h);
            }
        }
        self.measure(window, look);
    }

    fn measure(&mut self, window: &mut Window, look: &mut Look) {
        let (Some(templates), Some(list)) = (&self.templates, window.root.find(LIST)) else { return };
        let left = templates.line.find(MESSAGE).map_or(0, |message| message.rect.x);
        self.message_width = templates.line.rect.w + list.rect.w - self.base_width - left;
        let heights = self.heights(templates, self.message_width, 0, look);
        self.list.set_heights(heights);
        self.fit_scroller(&mut window.root);
        self.remeasure = false;
    }

    fn fit_scroller(&self, root: &mut Node) {
        let Some(list) = root.find(LIST) else { return };
        let needed = self.list.height() > list.rect.h;
        let (width, height) = (list.rect.w, list.rect.h);
        let Some(scroller) = root.find_mut(SCROLLER).filter(|scroller| scroller.visible != needed) else { return };
        scroller.visible = needed;
        if let Some(list) = root.find_mut(LIST) {
            list.resize(if needed { width - SCROLLER_WIDTH } else { width + SCROLLER_WIDTH }, height);
        }
    }

    pub fn remeasure(&mut self) {
        self.remeasure = true;
    }

    pub fn prepare(&mut self, window: &mut Window, look: &mut Look) -> bool {
        if self.remeasure {
            self.measure(window, look);
        }
        let Some(list) = window.root.find_mut(LIST) else { return false };
        let grown = list.rect.w - self.base_width;
        let Self { templates: Some(templates), records, rows, highlighted, list: lazy, message_width, .. } = self else { return false };
        lazy.refresh(list, |index, height| match rows[index] {
            Row::Record(record) => record_row(&templates.record, &records[record], record, templates.record.rect.w + grown),
            Row::Line { record, line } => {
                let chat = &records[record].lines[line];
                let color = highlighted.color(chat.user_id).unwrap_or(STRIPES[line % STRIPES.len()]);
                let size = LineSize { width: templates.line.rect.w + grown, message_width: *message_width, height };
                line_row(&templates.line, chat, index, color, size)
            }
        })
    }

    fn user_of(&self, line: &ChatLine) -> Option<i32> {
        let named =
            self.records.iter().flat_map(|record| &record.lines).find(|other| other.user_id > 0 && other.user_name == line.user_name);
        named.filter(|_| line.user_id > 0).map(|other| other.user_id)
    }

    pub fn click(&self, path: &[String], variables: &Variables) -> Option<EvidenceClick> {
        if let Some(row) = numbered(path, LINE_PREFIX).filter(|_| has(path, CHATTER)) {
            let Row::Line { record, line } = *self.rows.get(row)? else { return None };
            return self.user_of(self.line(record, line)?).map(EvidenceClick::User);
        }
        let record = self.records.get(numbered(path, RECORD_PREFIX)?)?;
        if has(path, PRIMARY) {
            return primary_click(record);
        }
        has(path, SECONDARY).then(|| secondary_click(record, variables)).flatten()
    }
}

pub fn perform(ctx: &mut Ctx, click: EvidenceClick, issue_id: Option<i32>, caller: Rect, tools_beside: Option<Anchor>) -> Outcome {
    let state = i32::from(ForumMessageState::PermanentlyHiddenByMod.to_wire());
    match click {
        EvidenceClick::User(user_id) => {
            let tool = ToolKind::UserInfo { user_id, issue_id };
            ctx.emit(Event::Moderation(ModerationEvent::Toggle { tool, anchor: Some(Anchor::right_of(caller)) }));
        }
        EvidenceClick::RoomTool(room_id) => {
            ctx.emit(Event::Moderation(ModerationEvent::Toggle { tool: ToolKind::RoomInfo { room_id }, anchor: tools_beside }));
        }
        EvidenceClick::ViewRoom(room_id) => go_to_room(ctx, room_id),
        EvidenceClick::OpenLink(link) => ctx.emit(Event::ClientLink(link)),
        EvidenceClick::OpenPage(url) => open_url(&url),
        EvidenceClick::HideThread { group_id, thread_id } => {
            ctx.post(&ModerateThread { group_id, thread_id, state });
            return Outcome::Closed;
        }
        EvidenceClick::HideMessage { group_id, thread_id, message_id } => {
            ctx.post(&ModerateMessage { group_id, thread_id, message_id, state });
            return Outcome::Closed;
        }
    }
    Outcome::Kept
}

#[cfg(test)]
mod tests {
    use proto::messages::ChatRecordContext;

    use super::*;

    fn line(user_id: i32, name: &str) -> ChatLine {
        ChatLine { time: "10:00".into(), user_id, user_name: name.into(), text: "hi".into(), highlighted: false }
    }

    fn record(kind: ChatRecordKind, lines: Vec<ChatLine>) -> ChatRecord {
        let context = ChatRecordContext { room_id: 5, group_id: 2, thread_id: 3, message_id: 4, message_index: 9, ..Default::default() };
        ChatRecord { kind, context, lines }
    }

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn evidence(records: Vec<ChatRecord>) -> Evidence {
        let mut evidence = Evidence::new(None);
        evidence.set_records(records, Highlighted::default());
        evidence
    }

    #[test]
    fn names_open_the_first_user_who_used_them() {
        let evidence = evidence(vec![record(ChatRecordKind::RoomChat, vec![line(7, "Alma"), line(0, ""), line(8, "Alma")])]);
        let click = |row: &str| evidence.click(&path(&["evidence_list", row, "chatter_txt"]), &Variables::default());
        assert_eq!((click("chatline_1"), click("chatline_3")), (Some(EvidenceClick::User(7)), Some(EvidenceClick::User(7))));
        assert_eq!((click("chatline_2"), click("chatline_9")), (None, None));
    }

    #[test]
    fn headers_offer_the_actions_of_their_record() {
        let evidence =
            evidence(vec![record(ChatRecordKind::RoomChat, vec![line(7, "Alma")]), record(ChatRecordKind::ForumMessage, vec![])]);
        let click = |row: &str, button: &str| evidence.click(&path(&[row, button]), &Variables::default());
        assert_eq!(click("record_0", PRIMARY), Some(EvidenceClick::RoomTool(5)));
        assert_eq!(click("record_0", SECONDARY), Some(EvidenceClick::ViewRoom(5)));
        assert_eq!(click("record_1", SECONDARY), Some(EvidenceClick::OpenLink("groupforum/2/3/9".into())));
        assert_eq!(click("record_1", PRIMARY), Some(EvidenceClick::HideMessage { group_id: 2, thread_id: 3, message_id: 4 }));
    }

    #[test]
    fn photos_open_in_the_configured_tool() {
        let mut photo = record(ChatRecordKind::Photo, Vec::new());
        photo.context.extra_data_id = "abc".into();
        let mut variables = Variables::default();
        assert_eq!(secondary_click(&photo, &variables), Some(EvidenceClick::OpenPage(format!("{DEFAULT_PHOTO_TOOL}abc"))));
        variables.extend("stories.admin.tool.base.url=https://photos.test/#/");
        assert_eq!(secondary_click(&photo, &variables), Some(EvidenceClick::OpenPage("https://photos.test/#/abc".into())));
    }

    #[test]
    fn both_sides_of_an_issue_have_their_colour() {
        let highlighted = Highlighted { first: Some(1), second: Some(2) };
        assert_eq!((highlighted.color(1), highlighted.color(2), highlighted.color(3)), (Some(FIRST), Some(SECOND), None));
        assert_eq!(Highlighted { first: Some(1), second: Some(1) }.color(1), Some(SECOND));
    }

    #[test]
    fn the_last_record_with_a_highlighted_line_decides_the_scroll() {
        let mut marked = line(7, "Alma");
        marked.highlighted = true;
        let records = vec![
            record(ChatRecordKind::RoomChat, vec![line(1, "a"), line(1, "a"), marked.clone()]),
            record(ChatRecordKind::RoomChat, vec![line(1, "a"), marked]),
            record(ChatRecordKind::RoomChat, vec![line(1, "a")]),
        ];
        assert_eq!(evidence(records).highlighted_row(), Some(1));
    }
}
