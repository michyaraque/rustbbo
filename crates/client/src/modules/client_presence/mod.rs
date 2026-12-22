use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ClientFocusGained, ClientFocusLost, GetInterstitial};

use crate::host::{Client, Ctx, Event};

const INTERSTITIALS_ENABLED: &str = "interstitials.2016.enabled";
const TELLS_FOCUS: &str = "client.tells.focus";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Gained,
    Lost,
}

#[derive(Default)]
pub struct Presence {
    away: bool,
    online: bool,
}

impl ModuleDef<Client> for Presence {
    const MANIFEST: Manifest =
        Manifest::new("client_presence").describe("Tells the server when the window gains or loses the focus, only if asked to").autoload(17);
}

fn enabled(ctx: &Ctx, variable: &str) -> bool {
    ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(variable))
}

impl Presence {
    fn follow(&mut self, focused: bool) -> Option<Change> {
        let away = !focused;
        (std::mem::replace(&mut self.away, away) != away).then_some(if away { Change::Lost } else { Change::Gained })
    }
}

impl Module<Client> for Presence {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => {
                self.online = true;
                if self.away && enabled(ctx, TELLS_FOCUS) {
                    ctx.post(&ClientFocusLost);
                }
            }
            Event::Disconnected { .. } => self.online = false,
            Event::RoomEntered { .. } if enabled(ctx, INTERSTITIALS_ENABLED) => ctx.post(&GetInterstitial),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(change) = self.follow(ctx.state.screen.focused).filter(|_| self.online && enabled(ctx, TELLS_FOCUS)) else { return };
        match change {
            Change::Gained => ctx.post(&ClientFocusGained),
            Change::Lost => ctx.post(&ClientFocusLost),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_of_the_focus_are_told() {
        let mut presence = Presence::default();
        assert_eq!(presence.follow(true), None);
        assert_eq!(presence.follow(false), Some(Change::Lost));
        assert_eq!(presence.follow(false), None);
        assert_eq!(presence.follow(true), Some(Change::Gained));
    }
}
