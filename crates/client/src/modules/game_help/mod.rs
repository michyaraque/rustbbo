mod flow;
mod lists;
mod registry;
mod report;
mod view;

use avatar::compose::{Composer, Portrait, Scale};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{CfhCategory, Chat, IgnoreUser, parse_cfh_topics, parse_guest_room_result, parse_units, write_id_list};
use proto::wire::Reader;
use render::Quad;
use ui::layout::localize;

use self::flow::{BackStep, Container, ReportKind};
use self::registry::{ChatRegistry, UserRegistry};
use self::report::{MAX_MESSAGE, MIN_MESSAGE, ROOM_REPORT_TOPIC, Report, Unlawful, topic_named};
use self::view::{Click, Templates, UserData};
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Focus, Frame};
use crate::notification::HelpRequest;
use crate::windows::{self, WindowPainter};

const NAME: &str = "game_help";
const FIELDS: [&str; 3] = ["message", "name", "email"];
const SOUTH_EAST: u8 = 3;
const HEAD: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: true };
const LICENSES_KEY: &str = "memenu.settings.other.licenses";
const LICENSES_FALLBACK: &str = "Third-party licenses";
const MIN_LENGTH_VAR: &str = "help.cfh.length.minimum";
const WHEEL_STEP: i32 = 21;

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
        ])
        .layer(210);
}

fn modal_alert(ctx: &mut Ctx, summary: &str) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::ModalAlert, title: "${generic.alert.title}".into(), summary: summary.into() }));
}

impl Help {
    fn text(ctx: &Ctx, key: &str) -> String {
        ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_default()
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
            ReportKind::Default if self.report.user_id > 0 => {
                let entry = self.users.get(self.report.user_id);
                let name = entry.map_or(self.report.user_name.clone(), |e| e.name.clone());
                view::set_user_data(&mut dialog.window, UserData { kind: ReportKind::Default, name: &name, avatar: entry.is_some() });
            }
            ReportKind::Default => {}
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

    fn submit(&mut self, ctx: &mut Ctx) {
        if let Some(user) = self.report.ignores_reported_user() {
            ctx.post(&IgnoreUser(user));
            if ctx.state.friends.contains_key(&user) {
                ctx.send("RemoveFriend", |w| write_id_list(w, &[user]));
            }
        }
        if let Some(call) = self.report.call(&self.chats, &self.inputs[1], &self.inputs[2]) {
            ctx.post(&call);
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
            Click::Account | Click::Faq => log::info!("help: web pages are not opened by this client"),
            Click::SanctionInfo | Click::ReportsStatus | Click::Licenses => {
                log::info!("help: {click:?} is not ported yet");
                self.close(ctx);
            }
            Click::GuideHelp(what) => {
                log::info!("help: {what} is not ported yet");
                self.close(ctx);
            }
            Click::Submit => match self.report.topic.is_some() {
                true => {
                    self.submit(ctx);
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
                if let Some(selected) = self.report.toggle_chat(&mut self.chats, index)
                    && let Some(d) = self.dialog.as_mut()
                {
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
            Container::Chat if self.chats.selected().next().is_none() => modal_alert(ctx, "${help.cfh.error.chatmissing}"),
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
            "CallForHelpDisabledNotify" => {
                let _ = r.string();
                ctx.emit(Event::Alert(Alert {
                    kind: AlertKind::Simple { subtitle: "${help.emergency.global_mute.subtitle}".into() },
                    title: "${help.emergency.global_mute.caption}".into(),
                    summary: Self::text(ctx, "help.emergency.global_mute.message"),
                }));
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Help(HelpRequest::Toggle) => self.toggle(ctx),
            Event::Help(HelpRequest::ReportUser { user_id }) => self.report_user(ctx, *user_id),
            Event::Help(HelpRequest::ReportRoom { room_id, name }) => self.report_room(ctx, *room_id, name.clone()),
            Event::RoomLeft => self.entered = None,
            &Event::Hover { x, y } => {
                if let Some(d) = self.dialog.as_mut() {
                    d.window.hover(x as i32, y as i32, false);
                }
            }
            &Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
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
        if self.dialog.is_none() {
            return;
        }
        self.draw_faces(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let screen = (state.screen.width as i32, state.screen.height as i32);
        let Some(dialog) = self.dialog.as_mut() else { return };
        if !dialog.placed || dialog.window.root.rect.w != screen.0 || dialog.window.root.rect.h != screen.1 {
            windows::autosize(&mut dialog.window, ui, &mut state.text);
            crate::modal::fit(&mut dialog.window, screen);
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
