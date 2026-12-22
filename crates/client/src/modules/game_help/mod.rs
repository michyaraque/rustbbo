pub mod booklets;
mod dates;
mod feedback;
mod flow;
pub mod guide;
mod links;
mod lists;
pub mod pending;
pub mod quiz;
mod registry;
mod report;
pub mod report_status;
pub mod sanctions;
pub mod tour;
mod view;
mod views;
pub mod welcome;

use std::time::Duration;

use avatar::compose::{Composer, Portrait, Scale};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CallForHelpResult, CfhCategory, Chat, ConsoleMessage, GuideTicket, IgnoreUser, IssueCloseNotification, MessageContent, MessageHistory, RoomInvite,
    parse_cfh_topics, parse_guest_room_result, parse_units, ticket_creation_code, ticket_resolution_code, write_id_list,
};
use proto::wire::Reader;
use render::Quad;
use ui::layout::localize;

use self::feedback::Feedback;
use self::flow::{BackStep, Container, ReportKind};
use self::registry::{ChatRegistry, MessageRegistry, UserRegistry};
use self::report::{
    ForumPost, MAX_MESSAGE, MIN_MESSAGE, ROOM_REPORT_TOPIC, Report, ReportedPhoto, Submission, Unlawful, topic_named,
};
use self::view::{Click, Templates, UserData};
use crate::engine::browser;
use crate::host::{Alert, AlertKind, AlertLink, Client, Ctx, Event, Focus, Frame, Notice, tab_next};
use crate::session::notification::HelpRequest;
use crate::windows::{self, WindowPainter, view_panel as panel};

const NAME: &str = "game_help";
const FIELDS: [&str; 3] = ["message", "name", "email"];
const SOUTH_EAST: u8 = 3;
const HEAD: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: true };
const LICENSES_KEY: &str = "memenu.settings.other.licenses";
const LICENSES_FALLBACK: &str = "Third-party licenses";
const MIN_LENGTH_VAR: &str = "help.cfh.length.minimum";
const WHEEL_STEP: i32 = 21;
const WAY_ENABLED: &str = "habboway.enabled";
const WAY_URL: &str = "habboway.url";
const ACCOUNT_URL: &str = "zendesk.url";
const FAQ_URL: &str = "cfh.faq.url";
const LICENSES_LINK: &str = "toolbar/third-party-licenses";
const GUIDES_ENABLED: &str = "guides.enabled";
const GUARDIANS_ENABLED: &str = "guardians.enabled";
const FEEDBACK_ENABLED: &str = "chatreviewreporterfeedbackctrl.enabled";

struct Dialog {
    window: ui::window::Window,
    templates: Templates,
    current: Container,
    placed: bool,
}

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
    const MANIFEST: Manifest = Manifest::new("game_help").views(views::VIEWS)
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

fn open_web_page(ctx: &Ctx, key: &str) {
    let url = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(key)).unwrap_or_default();
    if url.starts_with("http") {
        browser::open(&url);
    }
}

fn alert(ctx: &mut Ctx, title: &str, summary: String) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary }));
}

fn message_text(content: &MessageContent) -> &str {
    match content {
        MessageContent::Text(text) => text,
        MessageContent::Habbicon(_) => "",
    }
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

    fn report_instant_messages(&mut self, ctx: &mut Ctx, user_id: i32) {
        self.report.user_id = user_id;
        self.report.kind = ReportKind::InstantMessage;
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", false);
        }
        self.show(ctx, Container::Chat);
        if !self.populate_messages() {
            modal_alert(ctx, "${help.cfh.error.no_user_data}");
            self.close(ctx);
        }
    }

    fn open(&mut self, ctx: &mut Ctx) {
        if self.dialog.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let texts = |k: &str| boot.gamedata.texts.get(k);
        let (mut window, templates) = view::build(&ui.help.topics_flow.root, &ui.messenger.input.root, |t| localize(t, texts));
        let licenses = texts(LICENSES_KEY).unwrap_or_else(|| LICENSES_FALLBACK.into());
        window.caption("third_party_licenses_link", licenses);
        if !boot.gamedata.variables.get("my.reports.status.enabled").is_some_and(|v| v == "true" || v == "1") {
            window.show("reports_status_bitmap", false);
            window.show("reports_status", false);
        }
        self.chats.deselect();
        self.ims.deselect();
        self.dialog = Some(Dialog { window, templates, current: Container::Start, placed: false });
        self.faces_ready = false;
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.dialog = None;
        self.faces.clear();
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
        self.focused = None;
    }

    fn leave_to(&mut self, ctx: &mut Ctx, request: HelpRequest) {
        self.close(ctx);
        ctx.emit(Event::Help(request));
    }

    fn toggle(&mut self, ctx: &mut Ctx) {
        if self.dialog.is_some() {
            self.close(ctx);
            return;
        }
        self.report.kind = ReportKind::Default;
        self.open(ctx);
        self.show(ctx, Container::Start);
    }

    fn show(&mut self, ctx: &Ctx, container: Container) {
        let unlawful = self.report.unlawful();
        let kind = self.report.kind;
        let Some(dialog) = self.dialog.as_mut() else { return };
        dialog.current = container;
        let texts = ctx.state.boot.as_ref().map(|b| b.gamedata.clone());
        let localize = |t: &str| localize(t, |k| texts.as_ref().and_then(|g| g.texts.get(k)));
        view::show_container(&mut dialog.window, container, kind, unlawful, localize);
        if container.needs_user_data() {
            self.update_user_data();
        }
        self.refresh_inputs();
        self.faces_ready = false;
        if let Some(d) = self.dialog.as_mut() {
            d.window.arrange();
        }
    }

    fn update_user_data(&mut self) {
        let Some(dialog) = self.dialog.as_mut() else { return };
        match self.report.kind {
            ReportKind::Room => {
                view::set_user_data(&mut dialog.window, UserData { kind: ReportKind::Room, name: &self.report.room_name, avatar: false });
            }
            kind @ (ReportKind::Default | ReportKind::InstantMessage | ReportKind::Photo) if self.report.user_id > 0 => {
                let entry = self.users.get(self.report.user_id);
                let name = entry.map_or(self.report.user_name.clone(), |e| e.name.clone());
                view::set_user_data(&mut dialog.window, UserData { kind, name: &name, avatar: entry.is_some() });
            }
            kind @ (ReportKind::ForumThread | ReportKind::ForumMessage) => {
                view::set_user_data(&mut dialog.window, UserData { kind, name: "", avatar: false });
            }
            ReportKind::Default | ReportKind::InstantMessage | ReportKind::Photo => {}
        }
    }

    fn report_user(&mut self, ctx: &mut Ctx, user_id: i32) {
        self.report.user_id = user_id;
        self.report.kind = ReportKind::Default;
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", true);
        }
        self.populate_users(ctx);
        if self.report.user_id <= 0 {
            modal_alert(ctx, "${help.cfh.error.no_user_data}");
            self.close(ctx);
            return;
        }
        self.show(ctx, Container::Chat);
        self.populate_chats(ctx);
    }

    fn report_room(&mut self, ctx: &mut Ctx, room_id: i32, name: String) {
        self.report.room_id = room_id;
        self.report.room_name = name;
        self.report.user_id = -1;
        self.report.user_name.clear();
        self.report.kind = ReportKind::Room;
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", false);
        }
        self.show(ctx, Container::Reason);
        self.populate_room_report(ctx);
    }

    fn report_photo(&mut self, ctx: &mut Ctx, user: (i32, &str), photo: ReportedPhoto) {
        self.report.room_id = ctx.state.room.as_ref().map_or(-1, |room| room.room_id);
        self.report.user_id = user.0;
        self.report.user_name = user.1.to_string();
        self.report.photo = photo;
        self.report.kind = ReportKind::Photo;
        self.open_without_user(ctx);
    }

    fn report_forum(&mut self, ctx: &mut Ctx, kind: ReportKind, post: ForumPost) {
        self.report.forum = post;
        self.report.user_id = -1;
        self.report.user_name.clear();
        self.report.kind = kind;
        self.open_without_user(ctx);
    }

    fn open_without_user(&mut self, ctx: &mut Ctx) {
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", false);
        }
        self.show(ctx, Container::Reason);
        self.populate_reasons(ctx);
    }

    fn submit(&mut self, ctx: &mut Ctx, from_button: bool) {
        if self.report.message.is_empty() || self.report.topic.is_none() {
            return;
        }
        if let Some(user) = self.report.ignores_reported_user() {
            ctx.post(&IgnoreUser(user));
            if ctx.state.friends.contains_key(&user) {
                ctx.send("RemoveFriend", |w| write_id_list(w, &[user]));
            }
        }
        let chat_review = from_button && Self::flag(ctx, GUIDES_ENABLED) && Self::flag(ctx, GUARDIANS_ENABLED);
        match self.report.submission(&self.chats, &self.ims, (&self.inputs[1], &self.inputs[2]), chat_review) {
            Some(Submission::Call(call)) => ctx.post(&call),
            Some(Submission::InstantMessages(call)) => ctx.post(&call),
            Some(Submission::ChatReview(review)) => ctx.post(&review),
            Some(Submission::Photo(call)) => ctx.post(&call),
            Some(Submission::ForumThread(call)) => ctx.post(&call),
            Some(Submission::ForumMessage(call)) => ctx.post(&call),
            None => {}
        }
    }

    fn click(&mut self, ctx: &mut Ctx, click: Click) {
        let current = self.dialog.as_ref().map_or(Container::Start, |d| d.current);
        if !matches!(click, Click::Input(_)) && ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
            self.focused = None;
            self.refresh_inputs();
        }
        match click {
            Click::Close => self.close(ctx),
            Click::Back => match flow::back(current) {
                BackStep::Show(c) => self.show(ctx, c),
                BackStep::Reasons => {
                    self.show(ctx, Container::Reason);
                    self.populate_reasons(ctx);
                }
                BackStep::UsersOrStart => {
                    let next = if self.populate_users(ctx) { Container::Users } else { Container::Start };
                    self.show(ctx, next);
                }
            },
            Click::Continue => self.advance(ctx, current),
            Click::HelpTopics => self.show(ctx, Container::Help),
            Click::UserReport => {
                if self.populate_users(ctx) {
                    self.show(ctx, Container::Users);
                } else {
                    modal_alert(ctx, "${help.cfh.error.nochathistory}");
                }
            }
            Click::Account => {
                open_web_page(ctx, ACCOUNT_URL);
                self.close(ctx);
            }
            Click::Faq => open_web_page(ctx, FAQ_URL),
            Click::Way if !Self::flag(ctx, WAY_ENABLED) => {
                open_web_page(ctx, WAY_URL);
                self.close(ctx);
            }
            Click::Way => self.leave_to(ctx, HelpRequest::Way),
            Click::SafetyBooklet => self.leave_to(ctx, HelpRequest::SafetyBooklet),
            Click::SanctionInfo => self.leave_to(ctx, HelpRequest::Sanctions),
            Click::ReportsStatus => self.leave_to(ctx, HelpRequest::ReportStatus),
            Click::Instructions => self.leave_to(ctx, HelpRequest::Guide(GuideTicket::Instructions)),
            Click::Tour => {
                let new = ctx.state.boot.as_ref().is_some_and(|boot| ctx.state.hotel.is_new_identity(&boot.gamedata.variables));
                self.leave_to(ctx, HelpRequest::Guide(if new { GuideTicket::NewUserTour } else { GuideTicket::UserTour }));
            }
            Click::Bully => {
                self.close(ctx);
                self.toggle(ctx);
            }
            Click::Licenses => {
                self.close(ctx);
                ctx.emit(Event::ClientLink(LICENSES_LINK.into()));
            }
            Click::Submit => match self.report.topic.is_some() {
                true => {
                    self.submit(ctx, true);
                    self.close(ctx);
                }
                false => modal_alert(ctx, "${help.cfh.error.notopic}"),
            },
            Click::User(id) => {
                self.report.user_id = id;
                if let Some(user) = self.users.get(id) {
                    self.report.room_id = user.room_id;
                }
                if let Some(d) = self.dialog.as_mut() {
                    view::select_user(&mut d.window, id);
                }
            }
            Click::Category(i) => self.populate_topics(ctx, i),
            Click::Topic(i) => {
                let category = self.categories.iter().find(|c| c.name == self.report.category);
                self.report.topic = category.and_then(|c| c.topics.get(i)).cloned();
                self.show(ctx, Container::Message);
            }
            Click::RoomReport => {
                self.report.topic = topic_named(&self.categories, ROOM_REPORT_TOPIC).cloned();
                self.show(ctx, Container::Message);
            }
            Click::Chat(index) => {
                let toggled = match self.report.kind {
                    ReportKind::InstantMessage => self.report.toggle_message(&mut self.ims, index),
                    _ => self.report.toggle_chat(&mut self.chats, index),
                };
                if let (Some(selected), Some(d)) = (toggled, self.dialog.as_mut()) {
                    view::check(&mut d.window, index, selected);
                }
            }
            Click::Input(i) => {
                ctx.state.focus = Some(Focus::new(NAME, FIELDS[i], self.inputs[i].clone()));
                self.focused = Some(i);
                self.refresh_inputs();
            }
            Click::Confirm => {
                self.confirmed = !self.confirmed;
                if let Some(d) = self.dialog.as_mut() {
                    d.window.select(view::UNLAWFUL_CONFIRM, self.confirmed);
                }
            }
        }
    }

    fn advance(&mut self, ctx: &mut Ctx, current: Container) {
        match current {
            Container::Users if self.report.user_id == -1 => modal_alert(ctx, "${guide.bully.request.usermissing}"),
            Container::Users => {
                self.show(ctx, Container::Chat);
                self.populate_chats(ctx);
            }
            Container::Message => {
                let minimum = ctx
                    .state
                    .boot
                    .as_ref()
                    .and_then(|b| b.gamedata.variables.get(MIN_LENGTH_VAR))
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(MIN_MESSAGE);
                let unlawful = Unlawful { confirmed: self.confirmed, name: &self.inputs[1], email: &self.inputs[2] };
                match self.report.check_message(&self.inputs[0], unlawful, minimum) {
                    Ok(()) => {
                        self.report.message = self.inputs[0].clone();
                        self.show(ctx, Container::Summary);
                    }
                    Err(e) => modal_alert(ctx, e.text()),
                }
            }
            Container::Chat if !self.report.has_selection(&self.chats, &self.ims) => modal_alert(ctx, "${help.cfh.error.chatmissing}"),
            Container::Chat => {
                self.show(ctx, Container::Reason);
                self.populate_reasons(ctx);
            }
            _ => {}
        }
    }

    fn refresh_inputs(&mut self) {
        let Some(d) = self.dialog.as_mut() else { return };
        view::set_inputs(&mut d.window, [&self.inputs[0], &self.inputs[1], &self.inputs[2]], self.focused);
    }

    fn sync_focus(&mut self, ctx: &mut Ctx) {
        let focus = ctx.state.focus.as_mut().filter(|f| f.owner == NAME);
        let Some(focus) = focus else {
            if self.focused.take().is_some() {
                self.refresh_inputs();
            }
            return;
        };
        let Some(i) = FIELDS.iter().position(|f| *f == focus.field) else { return };
        if i == 0 && focus.text.chars().count() > MAX_MESSAGE {
            focus.text = focus.text.chars().take(MAX_MESSAGE).collect();
        }
        if focus.text != self.inputs[i] || self.focused != Some(i) {
            self.inputs[i] = focus.text.clone();
            self.focused = Some(i);
            self.refresh_inputs();
        }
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
