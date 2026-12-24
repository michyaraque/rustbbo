use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::ErrorReport;
use proto::session::disconnect_reason;
use proto::wire::Reader;

use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Exit, NetCommand};
use crate::content::localization::fill;

const DISCONNECTED: i32 = -3;
const MAINTENANCE_BREAK: i32 = -2;
const JUST_BANNED: i32 = 1;
const STILL_BANNED: i32 = 10;
const INCOMPATIBLE_CLIENT_VERSION: i32 = 122;
const TITLE: &str = "${disconnected.logged_out}";
const RECONNECT: &str = "${generic.reconnect}";
const SERVER_ERROR: &str = "connection.server.error.desc";
const SESSION_ERRORS: std::ops::RangeInclusive<i32> = 1001..=1019;
const ROOM_MAINTENANCE: i32 = 4013;
const SESSION_CLOSED: &str = "closed after a server error";

#[derive(Default)]
pub struct Disconnect {
    logging_out: bool,
}

impl ModuleDef<Client> for Disconnect {
    const MANIFEST: Manifest =
        Manifest::new("client_disconnect").describe("Disconnection alert with the server's reason").deps(&["client_alert"]).autoload(16).packets(&["ErrorReport"]);
}

fn message_key(reason: i32) -> &'static str {
    match reason {
        MAINTENANCE_BREAK => "${disconnected.maintenance}",
        0 => TITLE,
        JUST_BANNED => "${disconnected.just_banned}",
        STILL_BANNED => "${disconnected.still_banned}",
        2 | 11 | 13 | 18 => "${disconnected.concurrent_login}",
        12 | 19 => "${disconnected.hotel_closed}",
        20 => "${disconnected.incorrect_password}",
        112 => "${disconnected.idle}",
        INCOMPATIBLE_CLIENT_VERSION => "${disconnected.incompatible_client_version}",
        _ => "${disconnected.generic}",
    }
}

fn summary(texts: &Variables, reason: i32) -> String {
    let cause = match disconnect_reason(reason) {
        Some(name) => format!("{name} ({reason})"),
        None => reason.to_string(),
    };
    match message_key(reason) {
        TITLE => cause,
        message => format!("{}\n\n{cause}", texts.expand(message)),
    }
}

fn kind(reason: i32) -> AlertKind {
    match reason {
        JUST_BANNED | STILL_BANNED | INCOMPATIBLE_CLIENT_VERSION => AlertKind::Alert,
        _ => AlertKind::AlertLabelled { action: ConfirmAction::Reconnect, ok: RECONNECT.into() },
    }
}

fn show(ctx: &mut Ctx, reason: i32) {
    let Some(texts) = ctx.state.boot.as_ref().map(|b| &b.gamedata.texts) else { return };
    let summary = summary(texts, reason);
    ctx.emit(Event::Alert(Alert { kind: kind(reason), title: TITLE.into(), summary }));
}

fn report_error(ctx: &mut Ctx, code: i32) {
    if SESSION_ERRORS.contains(&code) {
        ctx.state.net.commands.push(NetCommand::Disconnect);
        ctx.emit(Event::Disconnected { reason: SESSION_CLOSED.into() });
        return;
    }
    let (title, summary) = if code == ROOM_MAINTENANCE {
        ("${connection.room.maintenance.title}", "${connection.room.maintenance.desc}".to_string())
    } else {
        let text = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(SERVER_ERROR)).unwrap_or_default();
        ("${connection.server.error.title}", fill(&text, "errorCode", &code.to_string()))
    };
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary }));
}

impl Module<Client> for Disconnect {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match ErrorReport::parse(r) {
            Ok(report) => report_error(ctx, report.error_code),
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Connected => self.logging_out = false,
            Event::ServerDisconnect { reason } => {
                self.logging_out = true;
                show(ctx, reason);
            }
            Event::Confirmed(ConfirmAction::Reconnect) => ctx.state.exit = Some(Exit::Login),
            Event::Disconnected { .. } if !self.logging_out => show(ctx, DISCONNECTED),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_follow_the_reason_groups() {
        assert_eq!(message_key(13), "${disconnected.concurrent_login}");
        assert_eq!(message_key(DISCONNECTED), "${disconnected.generic}");
        assert_eq!(message_key(-2), "${disconnected.maintenance}");
    }

    #[test]
    fn the_summary_says_what_happened_and_why() {
        let mut texts = Variables::default();
        texts.set("disconnected.generic", "Disconnected");
        texts.set("disconnected.logged_out", "Logged out");
        assert_eq!(summary(&texts, 113), "Disconnected\n\nPONG_TIMEOUT (113)");
        assert_eq!(summary(&texts, 9999), "Disconnected\n\n9999");
        assert_eq!(summary(&texts, 0), "LOGOUT (0)", "the title already says it");
    }

    #[test]
    fn it_offers_to_reconnect_only_when_that_can_help() {
        let reconnects = |reason| matches!(kind(reason), AlertKind::AlertLabelled { action: ConfirmAction::Reconnect, .. });
        assert!([DISCONNECTED, MAINTENANCE_BREAK, 2, 112].into_iter().all(reconnects));
        assert!(![JUST_BANNED, STILL_BANNED, INCOMPATIBLE_CLIENT_VERSION].into_iter().any(reconnects));
    }
}
