use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};

use crate::host::{Alert, AlertKind, Client, Ctx, Event};
use crate::content::localization::fill;

const DISCONNECTED: i32 = -3;
const MAINTENANCE_BREAK: i32 = -2;
const SUMMARY: &str = "connection.login.logged_out";

#[derive(Default)]
pub struct Disconnect {
    logging_out: bool,
}

impl ModuleDef<Client> for Disconnect {
    const MANIFEST: Manifest =
        Manifest::new("client_disconnect").describe("Disconnection alert with the server's reason").deps(&["client_alert"]).autoload(16);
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

impl Module<Client> for Disconnect {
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
