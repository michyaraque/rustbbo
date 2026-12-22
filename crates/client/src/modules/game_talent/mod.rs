pub mod citizenship;
pub mod level_up;
pub mod promo;
pub mod track;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{TALENT_CITIZENSHIP, TALENT_HELPER};

use crate::host::{Client, Ctx, Event};
use crate::session::talents;

const OPEN_LINK: &str = "talent/open/";

#[derive(Default)]
pub struct Talents;

impl ModuleDef<Client> for Talents {
    const MANIFEST: Manifest = Manifest::new("game_talent").describe("Links to the talent tracks").autoload(40);
}

fn linked_track(link: &str) -> Option<(&'static str, &'static str)> {
    match link.strip_prefix(OPEN_LINK)?.split('/').next()? {
        TALENT_CITIZENSHIP => Some((TALENT_CITIZENSHIP, "citizenshiplink")),
        TALENT_HELPER => Some((TALENT_HELPER, "helperlink")),
        _ => None,
    }
}

impl Module<Client> for Talents {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::ClientLink(link) = event
            && let Some((track, source)) = linked_track(link)
            && talents::enabled(ctx.state)
        {
            talents::open_track(ctx, track, source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_the_known_tracks() {
        assert_eq!(linked_track("talent/open/helper"), Some((TALENT_HELPER, "helperlink")));
        assert_eq!(linked_track("talent/open/citizenship/now"), Some((TALENT_CITIZENSHIP, "citizenshiplink")));
        assert_eq!(linked_track("talent/open/other"), None);
        assert_eq!(linked_track("talent/open"), None);
    }
}
