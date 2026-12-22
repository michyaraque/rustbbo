use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::ErrorReport;
use proto::wire::Reader;

use crate::host::{Alert, AlertKind, Client, Ctx, Event, NetCommand};
use crate::content::localization::fill;

const DISCONNECTED: i32 = -3;
const MAINTENANCE_BREAK: i32 = -2;
const SUMMARY: &str = "connection.login.logged_out";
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

pub fn title_key(reason: i32) -> &'static str {
    match reason {
        MAINTENANCE_BREAK => "${disconnected.maintenance}",
        0 => "${disconnected.logged_out}",
        1 => "${disconnected.just_banned}",
        10 => "${disconnected.still_banned}",
        2 | 11 | 13 | 18 => "${disconnected.concurrent_login}",
        12 | 19 => "${disconnected.hotel_closed}",
        20 => "${disconnected.incorrect_password}",
        112 => "${disconnected.idle}",
        122 => "${disconnected.incompatible_client_version}",
        _ => "${disconnected.generic}",
    }
}

pub fn summary(texts: &Variables, reason: i32) -> String {
    let name = texts.expand(title_key(reason));
    let raw = texts.get(SUMMARY).unwrap_or_default();
    fill(&fill(&raw, "reason", &reason.to_string()), "reasonName", &name)
}

fn show(ctx: &mut Ctx, reason: i32) {
    let Some(texts) = ctx.state.boot.as_ref().map(|b| &b.gamedata.texts) else { return };
    let summary = summary(texts, reason);
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title_key(reason).to_string(), summary }));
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
            Event::Disconnected { .. } if !self.logging_out => show(ctx, DISCONNECTED),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_follow_the_reason_groups() {
        assert_eq!(title_key(13), "${disconnected.concurrent_login}");
        assert_eq!(title_key(DISCONNECTED), "${disconnected.generic}");
        assert_eq!(title_key(-2), "${disconnected.maintenance}");
    }

    #[test]
    fn summary_always_names_the_localized_reason() {
        let mut texts = Variables::default();
        texts.set(SUMMARY, "Logged out ( %reasonName% / %reason% )");
        texts.set("disconnected.generic", "Disconnected");
        texts.set("disconnected.idle", "Idle too long");
        texts.set("disconnected.concurrent_login", "Logged in elsewhere");
        assert_eq!(summary(&texts, 2), "Logged out ( Logged in elsewhere / 2 )");
        assert_eq!(summary(&texts, DISCONNECTED), "Logged out ( Disconnected / -3 )");
        assert_eq!(summary(&texts, 112), "Logged out ( Idle too long / 112 )");
    }
}
