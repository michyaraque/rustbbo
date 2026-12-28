use proto::messages::{Chat, IgnoreUser, KickUser, MuteUser, PeerUsersClassification, RoomUsersClassification, SpecialRoomEffect, UnignoreUser};

use super::{Caller, Command, Expression, Moderation, Restore, Special};
use crate::engine::options::Switch;
use crate::engine::pick::Target;
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event, LockedWindow, State};
use crate::modules::game_chat::system::GENERIC_STYLE;
use crate::modules::game_wired::menu::MenuLink;

const ROOM_CONTROLLER: i32 = 1;
const GUILD_ADMIN: i32 = 3;
const ROOM_OWNER: i32 = 4;
const MODERATOR: i32 = 5;
const MUTE_MINUTES: i32 = 2;
const PLAIN_STYLE: i32 = 0;
const UNTRACKED: i32 = -1;
const OPEN_CAMERA_LINK: &str = "camera/open";
const EXPRESSION_67_ENABLED: &str = "avatar.expression.67.enabled";
const NEWS_ENABLED: &str = "client.news.embed.enabled";
const MAIL_ENABLED: &str = "client.minimail.embed.enabled";
const CONFIRM_TITLE: &str = "${generic.alert.title}";

pub fn caller(ctx: &Ctx) -> Caller {
    let state = &*ctx.state;
    let enabled = |key: &str| state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(key));
    Caller {
        employee: state.me.as_ref().is_some_and(|me| me.is_employee()),
        vip: state.me.as_ref().is_some_and(|me| me.has_vip()),
        expression_67: enabled(EXPRESSION_67_ENABLED),
        news: enabled(NEWS_ENABLED),
        mail: enabled(MAIL_ENABLED),
        selected: match state.selected {
            Some(Target::Unit(index)) => state.units.get(index).map(|unit| unit.info.name.clone()),
            _ => None,
        },
    }
}

fn track(ctx: &mut Ctx, action: &str, value: i32) {
    ctx.send("EventLog", |w| {
        w.str("OwnAvatarMenu").str("chat").str(action).str("").int(value);
    });
}

fn express(ctx: &mut Ctx, expression: Expression) {
    ctx.send("AvatarExpression", |w| {
        w.int(expression.id);
    });
    if let Some(action) = expression.tracked_as {
        track(ctx, action, 0);
    }
}

fn is_staff(ctx: &Ctx) -> bool {
    ctx.state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR)
}

pub fn may_edit_the_floor(state: &State) -> bool {
    state.controller_level() >= GUILD_ADMIN || state.unlocked_windows.contains(LockedWindow::FloorEditor)
}

fn is_owner(ctx: &Ctx) -> bool {
    ctx.state.room.as_ref().is_some_and(|room| room.rights.owner)
}

fn command_the_server(ctx: &mut Ctx, text: &str) {
    ctx.send("Chat", |w| {
        w.str(text).int(PLAIN_STYLE).int(UNTRACKED);
    });
}

fn ask(ctx: &mut Ctx, title: &str, summary: &str, action: ConfirmAction) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::ConfirmThen(action), title: title.into(), summary: summary.into() }));
}

fn ask_special(ctx: &mut Ctx, special: Special) {
    if !is_owner(ctx) && !is_staff(ctx) && ctx.state.controller_level() < ROOM_CONTROLLER {
        return;
    }
    let summary = match special {
        Special::PickAll => "${room.confirm.pick_all}",
        Special::PickAllBuilder => "${room.confirm.pick_all_bc}",
        Special::ResetScores => "${room.confirm.resetscores}",
        Special::EjectAll => "${room.confirm.eject_all}",
    };
    ask(ctx, CONFIRM_TITLE, summary, ConfirmAction::SpecialCommand(special));
}

pub fn confirmed(ctx: &mut Ctx, special: Special, eject_all: &str) {
    let text = match special {
        Special::PickAll => ":pickall",
        Special::PickAllBuilder => ":pickallbc",
        Special::ResetScores => ":resetscores",
        Special::EjectAll => eject_all,
    };
    command_the_server(ctx, text);
}

fn moderate(ctx: &mut Ctx, name: &str, action: Moderation) {
    let controls = ctx.state.controller_level() >= ROOM_CONTROLLER;
    let named = ctx.state.units.map.values().find(|unit| unit.info.name == name).map(|unit| unit.info.web_id);
    let (Some(user_id), Some(room_id)) = (named, ctx.state.room.as_ref().map(|room| room.room_id)) else { return };
    match action {
        Moderation::Kick if controls => ctx.post(&KickUser(user_id)),
        Moderation::Mute if controls => ctx.post(&MuteUser { user_id, room_id, minutes: MUTE_MINUTES }),
        Moderation::Ignore if !name.is_empty() => ctx.post(&IgnoreUser(user_id)),
        Moderation::Unignore if !name.is_empty() => ctx.post(&UnignoreUser(user_id)),
        _ => {}
    }
}

fn classify(ctx: &mut Ctx, send: impl FnOnce(&mut Ctx)) {
    if ctx.state.me.as_ref().is_some_and(|me| me.is_employee()) {
        send(ctx);
    }
}

fn restore(ctx: &mut Ctx, restore: Restore) {
    if ctx.state.controller_level() < ROOM_OWNER {
        return;
    }
    match restore {
        Restore::Reload => ask(
            ctx,
            "${wiredmenu.settings.room_state.reload}",
            "${wiredmenu.settings.room_state.reload.warning}",
            ConfirmAction::WiredReload,
        ),
        Restore::RollBack => ask(
            ctx,
            "${wiredmenu.settings.room_state.roll_back}",
            "${wiredmenu.settings.room_state.roll_back.warning}",
            ConfirmAction::WiredRollback,
        ),
    }
}

fn ping(ctx: &mut Ctx) {
    let Some(index) = crate::modules::game_chat::own_unit(ctx.state) else { return };
    let text = ctx.state.net.latency_ms.map_or_else(|| "Ping: measuring...".to_owned(), |ms| format!("Ping: {ms} ms"));
    ctx.emit(Event::LocalChat(Chat { index, text, gesture: 0, style: GENERIC_STYLE }));
}

pub fn run(ctx: &mut Ctx, command: Command) {
    match command {
        Command::Express(expression) | Command::ExpressThenChat(expression) => express(ctx, expression),
        Command::Sign(sign) => {
            ctx.send("Sign", |w| {
                w.int(sign);
            });
            track(ctx, "sign", sign);
        }
        Command::Zoom(level) => ctx.emit(Event::Zoom { level }),
        Command::Mirror => ctx.emit(Event::MirrorRoom),
        Command::Shake => ctx.emit(Event::RoomEffect(SpecialRoomEffect::Shake)),
        Command::Screenshot(options) => ctx.emit(Event::TakeScreenshot(options)),
        Command::Fullscreen => ctx.state.options.display.fullscreen = !ctx.state.options.display.fullscreen,
        Command::FrameRate(fps) => ctx.state.screen.frame_rate = Some(fps),
        Command::ToggleStats => ctx.state.show_performance(!ctx.state.is_on(Switch::Performance)),
        Command::ShowStats => ctx.state.show_performance(true),
        Command::Ping => ping(ctx),
        Command::ToggleMouse => ctx.state.screen.mouse_hidden = !ctx.state.screen.mouse_hidden,
        Command::Link(link) => ctx.emit(Event::ClientLink(link)),
        Command::Language(language) => ctx.emit(Event::ChangeLanguage(language)),
        Command::WiredReset => ctx.emit(Event::WiredEditorReset),
        Command::PlayTest => ctx.emit(Event::WiredMenu(MenuLink::SwitchPlayTest)),
        Command::FloorPlanEditor if may_edit_the_floor(ctx.state) => ctx.emit(Event::OpenFloorPlanEditor),
        Command::Camera => ctx.emit(Event::ClientLink(OPEN_CAMERA_LINK.into())),
        Command::Chooser(kind) => ctx.emit(Event::OpenChooser(kind)),
        Command::Visit(name) => ctx.send("VisitUser", |w| {
            w.str(&name);
        }),
        Command::VisitRoom(room_id) if ctx.state.room.as_ref().is_none_or(|room| room.room_id != room_id) => {
            ctx.emit(Event::RoomSessionStarted { room_id });
            ctx.send("OpenFlatConnection", |w| {
                w.int(room_id).str("").int(-1);
            });
        }
        Command::ClassifyPeers(name) => classify(ctx, |ctx| ctx.post(&PeerUsersClassification(&name))),
        Command::ClassifyRoom(subject) => classify(ctx, |ctx| ctx.post(&RoomUsersClassification(&subject))),
        Command::DropItem => ctx.send("DropCarryItem", |_| {}),
        Command::Special(special) => ask_special(ctx, special),
        Command::EjectPets if is_owner(ctx) || is_staff(ctx) => command_the_server(ctx, ":ejectpets"),
        Command::ServerCommand(text) => command_the_server(ctx, &text),
        Command::WiredRestore(kind) => restore(ctx, kind),
        Command::Moderate { name, action } => moderate(ctx, &name, action),
        Command::SnowWarResync => {
            if let Some(playing) = ctx.state.snow_war.playing.as_mut() {
                playing.game.request_full_status();
            }
        }
        Command::FloorPlanEditor | Command::VisitRoom(_) | Command::EjectPets | Command::Nothing => {}
    }
}
