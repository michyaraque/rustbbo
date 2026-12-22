mod center;
mod views;

use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::OfferReward;
use proto::wire::Reader;

use self::center::Center;
use crate::engine::extensions::Extension;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::extension_panel::ExtensionPanel;
use crate::windows::view_panel::has;

const VIEW: &str = "offer_extension";
const SLOT: usize = 8;
const CHECK: &str = "check_rewards";
const ENABLED: &str = "offers.enabled";
const IN_CLUB_CENTER: &str = "offers.habboclub.enabled";
const HIDDEN_FOR_NEWCOMERS: &str = "new.identity.hide.ui";

#[derive(Default)]
pub struct OfferRewards {
    rewards: Vec<OfferReward>,
    bar: Option<ExtensionPanel>,
    center: Option<Center>,
}

impl ModuleDef<Client> for OfferRewards {
    const MANIFEST: Manifest = Manifest::new("game_offers_rewards")
        .views(views::VIEWS)
        .describe("Rewards delivered by the offers: the notice under the purse and the window that lists them")
        .deps(&["game_offers"])
        .autoload(43)
        .packets(&["OfferRewardDelivered"])
        .layer(112);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Identity {
    New,
    Known,
}

fn available(variables: &Variables, identity: Identity) -> bool {
    let hidden = identity == Identity::New && variables.boolean(HIDDEN_FOR_NEWCOMERS);
    variables.boolean(ENABLED) && !variables.boolean(IN_CLUB_CENTER) && !hidden
}

fn announces(state: &State) -> bool {
    state.boot.as_ref().is_some_and(|boot| {
        let variables = &boot.gamedata.variables;
        available(variables, if state.hotel.is_new_identity(variables) { Identity::New } else { Identity::Known })
    })
}

impl OfferRewards {
    fn announce(&mut self, ctx: &mut Ctx) {
        if self.bar.is_none() && announces(ctx.state) {
            self.bar = ExtensionPanel::open(ctx, VIEW, Extension::Offers).map(|bar| bar.in_slot(SLOT));
        }
        if let Some(bar) = self.bar.as_mut() {
            bar.panel.show(CHECK, true);
        }
    }
}

impl Module<Client> for OfferRewards {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let reward = match OfferReward::parse(r) {
            Ok(reward) => reward,
            Err(e) => return log::warn!("{name}: {e}"),
        };
        match (self.center.as_mut(), ctx.state.boot.as_ref()) {
            (Some(center), Some(boot)) => center.add(&reward, boot),
            _ => self.announce(ctx),
        }
        self.rewards.push(reward);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if self.center.as_mut().is_some_and(|center| center.closes(ctx.state, event)) {
            self.center = None;
        }
        let Some(path) = self.bar.as_mut().and_then(|bar| bar.panel.clicked(&ctx.state.ui, event)) else { return };
        if has(&path, CHECK) {
            self.center = Center::open(ctx, &self.rewards);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(bar) = self.bar.as_mut() {
            bar.draw(ctx, frame);
        }
        if let Some(center) = self.center.as_mut() {
            center.draw(ctx, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_needs_the_offers_outside_the_club_center() {
        let shown = |vars: &str, identity| available(&Variables::parse(vars), identity);
        assert!(!shown("", Identity::Known));
        assert!(shown("offers.enabled=true", Identity::Known));
        assert!(!shown("offers.enabled=true\noffers.habboclub.enabled=true", Identity::Known));
        assert!(!shown("offers.enabled=true\nnew.identity.hide.ui=true", Identity::New));
        assert!(shown("offers.enabled=true\nnew.identity.hide.ui=true", Identity::Known));
    }
}
