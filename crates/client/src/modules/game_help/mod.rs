pub mod booklets;
mod clicks;
mod feedback;
mod flow;
pub mod guide;
mod help_window;
mod links;
mod lists;
pub mod pending;
pub mod quiz;
mod registry;
mod report;
pub mod report_status;
mod reporting;
pub mod sanctions;
pub mod tour;
mod view;
mod views;
pub mod welcome;

use std::time::Duration;

use avatar::compose::{Composer, Portrait, Scale};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CallForHelpResult, CfhCategory, Chat, ConsoleMessage, IssueCloseNotification, MessageHistory, RoomInvite, parse_cfh_topics,
    parse_guest_room_result, parse_units, ticket_creation_code, ticket_resolution_code,
};
use proto::wire::Reader;
use render::Quad;

use self::feedback::Feedback;
use self::flow::ReportKind;
use self::help_window::Dialog;
use self::registry::{ChatRegistry, MessageRegistry, UserRegistry};
use self::report::{ForumPost, Report, ReportedPhoto};
use self::reporting::message_text;
use crate::host::{Alert, AlertKind, AlertLink, Client, Ctx, Event, Focus, Frame, Notice, tab_next};
use crate::session::notification::HelpRequest;
use crate::windows::{self, WindowPainter, view_panel as panel};

const NAME: &str = "game_help";
const FIELDS: [&str; 3] = ["message", "name", "email"];
const SOUTH_EAST: u8 = 3;
const HEAD: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: true };
const WHEEL_STEP: i32 = 21;
const FAQ_URL: &str = "cfh.faq.url";
const GUIDES_ENABLED: &str = "guides.enabled";
const FEEDBACK_ENABLED: &str = "chatreviewreporterfeedbackctrl.enabled";

#[derive(Default)]
pub struct Help {
    categories: Vec<CfhCategory>,
    users: UserRegistry,
    chats: ChatRegistry,
    ims: MessageRegistry,
    feedback: Option<Feedback>,
    entered: Option<(i32, String)>,
    report: Report,
    inputs: [String; 3],
    focused: Option<usize>,
    confirmed: bool,
    dialog: Option<Dialog>,
    composer: Composer,
    faces: Vec<(String, Vec<Quad>)>,
    faces_ready: bool,
}

impl ModuleDef<Client> for Help {
    const MANIFEST: Manifest = Manifest::new("game_help")
        .views(views::VIEWS)
        .describe("Help window and call for help reports")
        .autoload(39)
        .packets(&[
            "CfhTopicsInit",
            "Users",
            "RoomReady",
            "GetGuestRoomResult",
            "RoomEntryInfo",
            "Chat",
            "Shout",
            "Whisper",
            "CallForHelpDisabledNotify",
            "NewConsole",
            "ConsoleMessageHistory",
            "RoomInvite",
            "CallForHelpReply",
            "CallForHelpResult",
            "IssueCloseNotification",
            "CallForHelpPendingCallsDeleted",
            "GuideTicketResolution",
            "GuideTicketCreationResult",
        ])
        .layer(210);
}

fn track_event(ctx: &mut Ctx, [category, kind, action, text]: [&str; 4], value: i32) {
    ctx.send("EventLog", |w| {
        w.str(category).str(kind).str(action).str(text).int(value);
    });
}

fn alert(ctx: &mut Ctx, title: &str, summary: String) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary }));
}

fn modal_alert(ctx: &mut Ctx, summary: &str) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::ModalAlert, title: "${generic.alert.title}".into(), summary: summary.into() }));
}

impl Help {
    fn text(ctx: &Ctx, key: &str) -> String {
        ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_default()
    }

    fn flag(ctx: &Ctx, key: &str) -> bool {
        ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v == "true" || v == "1")
    }

    fn show_feedback(&mut self, ctx: &Ctx, code: &str) {
        if !Self::flag(ctx, FEEDBACK_ENABLED) {
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let feedback = self.feedback.get_or_insert_with(|| Feedback::new(&boot.content.ui.help.reporter_feedback.root));
        feedback.show(code, |k| boot.gamedata.texts.get(k));
    }
}

impl Help {
    fn draw_feedback(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(f) = self.feedback.as_mut().filter(|f| f.window.visible) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        if !f.laid_out {
            windows::autosize(&mut f.window, ui, &mut state.text);
            let caption = f.window.root.find("caption_txt").map_or(0, |n| windows::text_height(ui, &mut state.text, n));
            f.layout(caption);
        }
        if !f.placed {
            f.window.center(state.screen.size());
            f.placed = true;
        }
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut f.window, &mut state.ui);
    }
}

impl Module<Client> for Help {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "CfhTopicsInit" => {
                if let Ok(categories) = parse_cfh_topics(r) {
                    self.categories = categories;
                }
            }
            "Users" => {
                let own = ctx.state.me.as_ref().map_or(0, |m| m.id);
                for unit in parse_units(r).unwrap_or_default() {
                    if unit.web_id != own && unit.kind == proto::messages::UnitKind::User {
                        self.users.register_user(unit.web_id, &unit.name, &unit.figure);
                    }
                }
            }
            "RoomReady" => {
                if let (Ok(_), Ok(id)) = (r.string(), r.int()) {
                    self.users.register_room(id, "");
                }
            }
            "GetGuestRoomResult" => {
                let Ok(result) = parse_guest_room_result(r) else { return };
                self.users.register_room(result.room.id, &result.room.name);
                if result.enter_room || self.entered.as_ref().is_some_and(|e| e.0 == result.room.id) {
                    self.entered = Some((result.room.id, result.room.name));
                }
            }
            "RoomEntryInfo" => self.entered = None,
            "Chat" | "Shout" | "Whisper" => {
                if let Ok(chat) = Chat::parse(r) {
                    self.register_chat(ctx, &chat);
                }
            }
            "NewConsole" => {
                if let Ok(m) = ConsoleMessage::parse(r) {
                    self.ims.add(m.chat_id, &m.sender_name, message_text(&m.content), Duration::from_secs_f64(ctx.time()));
                }
            }
            "ConsoleMessageHistory" => {
                let Ok(history) = MessageHistory::parse(r) else { return };
                let now = Duration::from_secs_f64(ctx.time());
                for e in history.entries.iter().filter(|e| e.sender_id == history.chat_id) {
                    self.ims.add(history.chat_id, &e.sender_name, message_text(&e.content), now);
                }
            }
            "RoomInvite" => {
                if let Ok(invite) = RoomInvite::parse(r) {
                    self.ims.add(invite.sender_id, "", &invite.text, Duration::from_secs_f64(ctx.time()));
                }
            }
            "CallForHelpReply" => {
                if let Ok(message) = r.string() {
                    alert(ctx, "${help.cfh.reply.title}", message);
                }
            }
            "CallForHelpResult" => {
                if let Ok(result) = CallForHelpResult::parse(r) {
                    let text = if result.message.is_empty() { "${help.cfh.sent.text}".to_string() } else { result.message };
                    alert(ctx, "${help.cfh.sent.title}", text);
                }
            }
            "IssueCloseNotification" => {
                if let Ok(issue) = IssueCloseNotification::parse(r) {
                    let text =
                        if issue.message.is_empty() { format!("${{help.cfh.closed.{}}}", issue.reason.key()) } else { issue.message };
                    alert(ctx, "${mod.alert.title}", text);
                }
            }
            "CallForHelpPendingCallsDeleted" => self.submit(ctx, false),
            "GuideTicketResolution" => {
                if let Ok(resolution) = r.int() {
                    self.show_feedback(ctx, ticket_resolution_code(resolution));
                }
            }
            "GuideTicketCreationResult" => {
                if let Ok(result) = r.int() {
                    self.show_feedback(ctx, ticket_creation_code(result));
                }
            }
            "CallForHelpDisabledNotify" => {
                let link = AlertLink { caption: "${help.emergency.global_mute.link}".into(), url: r.string().unwrap_or_default() };
                ctx.emit(Event::Alert(Alert {
                    kind: AlertKind::Notice(Box::new(Notice {
                        subtitle: "${help.emergency.global_mute.subtitle}".into(),
                        link: Some(link),
                        ..Notice::default()
                    })),
                    title: "${help.emergency.global_mute.caption}".into(),
                    summary: Self::text(ctx, "help.emergency.global_mute.message"),
                }));
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            &Event::FocusNext { owner, field, backward } if owner == NAME && self.dialog.is_some() => {
                let Some(next) = tab_next(&FIELDS, field, backward) else { return };
                let Some(i) = FIELDS.iter().position(|f| *f == next) else { return };
                ctx.state.focus = Some(Focus::tabbed(NAME, next, self.inputs[i].clone()));
                self.focused = Some(i);
                self.refresh_inputs();
            }
            Event::Help(HelpRequest::Toggle) => self.toggle(ctx),
            Event::Help(HelpRequest::ReportUser { user_id }) => self.report_user(ctx, *user_id),
            Event::Help(HelpRequest::ReportInstantMessages { user_id }) => self.report_instant_messages(ctx, *user_id),
            Event::Help(HelpRequest::ReportPhoto { user_id, user_name, extra_data_id, room_object_id }) => {
                let photo = ReportedPhoto { extra_data_id: extra_data_id.clone(), room_object_id: *room_object_id };
                self.report_photo(ctx, (*user_id, user_name), photo);
            }
            &Event::Help(HelpRequest::ReportForumThread { group_id, thread_id }) => {
                self.report_forum(ctx, ReportKind::ForumThread, ForumPost { group_id, thread_id, message_id: 0 });
            }
            &Event::Help(HelpRequest::ReportForumMessage { group_id, thread_id, message_id }) => {
                self.report_forum(ctx, ReportKind::ForumMessage, ForumPost { group_id, thread_id, message_id });
            }
            Event::Help(HelpRequest::Feedback(code)) => self.show_feedback(ctx, code),
            Event::ClientLink(link) => {
                if let Some((room_id, name)) = links::reported_room(link) {
                    self.report_room(ctx, room_id, name);
                }
            }
            Event::Help(HelpRequest::ReportRoom { room_id, name }) => self.report_room(ctx, *room_id, name.clone()),
            Event::RoomLeft => self.entered = None,
            &Event::Hover { x, y } => {
                if let Some(d) = self.dialog.as_mut() {
                    d.window.hover(x as i32, y as i32, false);
                }
                if let Some(f) = self.feedback.as_mut().filter(|f| f.window.visible) {
                    f.window.hover(x as i32, y as i32, false);
                }
            }
            &Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(f) = self.feedback.as_mut().filter(|f| f.window.visible && f.window.accepts(&ctx.state.ui, x, y)) {
                    if f.window.hit(x, y).is_some_and(|p| feedback::closes(&p)) {
                        f.window.visible = false;
                    }
                    return;
                }
                let Some(d) = self.dialog.as_ref().filter(|d| d.window.accepts(&ctx.state.ui, x, y)) else { return };
                if let Some(click) = d.window.hit(x, y).and_then(|p| view::classify(&p)) {
                    self.click(ctx, click);
                }
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(d) = self.dialog.as_mut() {
                    d.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if self.dialog.is_some() {
            self.sync_focus(ctx);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_feedback(ctx, frame);
        if self.dialog.is_none() {
            return;
        }
        self.draw_faces(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let screen = state.screen.size();
        let Some(dialog) = self.dialog.as_mut() else { return };
        if !dialog.placed || dialog.window.root.rect.w != screen.0 || dialog.window.root.rect.h != screen.1 {
            windows::autosize(&mut dialog.window, ui, &mut state.text);
            crate::windows::modal::fit(&mut dialog.window, screen);
            dialog.placed = true;
        }
        let slots: Vec<(&str, &[Quad])> = self.faces.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_fields_follow_the_widget_order() {
        assert_eq!(FIELDS.len(), view::INPUTS.len());
        assert_eq!(view::INPUTS[0], view::MESSAGE);
    }
}
