pub mod benefits;
pub mod center;
pub mod extension;
pub mod gift_notification;
pub mod promotions;
pub mod required;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ScrGetUserInfo, SubscriptionInfo};
use proto::wire::Reader;

use crate::host::{Client, Ctx, Event};
use crate::session::club::PRODUCT;

#[derive(Default)]
pub struct Club;

impl ModuleDef<Client> for Club {
    const MANIFEST: Manifest = Manifest::new("game_club")
        .describe("Club subscription of the user, shared with every feature")
        .autoload(33)
        .packets(&["ScrSendUserInfo"]);
}

impl Module<Client> for Club {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        let Ok(info) = SubscriptionInfo::parse(r) else { return };
        let now = ctx.time();
        if ctx.state.club.update(&info, now) {
            ctx.emit(Event::ClubChanged);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event {
            ctx.post(&ScrGetUserInfo { product: PRODUCT.into() });
        }
    }
}
