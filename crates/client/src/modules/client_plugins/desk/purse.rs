use plugins::api::PurseHost;
use plugins::belongings::Currency;

use super::Desk;
use crate::modules::client_plugins::records::purse;
use crate::session::activity_points;

impl PurseHost for Desk<'_, '_> {
    fn amount(&mut self, currency: Currency) -> i32 {
        self.kept.records.borrow().purse.as_ref().map_or(0, |purse| purse.amount(self.ctx.state, currency))
    }

    fn credits(&mut self) -> i32 {
        self.ctx.state.wallet.credits
    }

    fn name_of(&mut self, currency: Currency) -> String {
        let Some(boot) = self.ctx.state.boot.as_ref() else { return currency.name().to_owned() };
        match currency {
            Currency::Credits => boot.gamedata.texts.get("purse.credits"),
            other => Some(activity_points::name(purse::number(other), &boot.gamedata)),
        }
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| currency.name().to_owned())
    }
}
