use crate::content::localization::Params;
use proto::messages::ReplenishRespect;

use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event};
use crate::session::wallet::DUCKETS;

const COST: &str = "respect.replenish_cost_duckets";
const DEFAULT_COST: i32 = 50;
const NOT_ENOUGH: &str = "respect.replenish.not_enough_duckets.title";
const DESCRIPTION: &str = "respect.replenish.desc";
const TITLE: &str = "${respect.replenish.title}";

fn cost(ctx: &Ctx) -> i32 {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(COST)).and_then(|v| v.trim().parse().ok()).unwrap_or(DEFAULT_COST)
}

fn with_amount(ctx: &Ctx, key: &str, amount: i32) -> String {
    let text = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_default();
    text.fill_param("amount", &amount.to_string())
}

pub fn request(ctx: &mut Ctx) {
    let cost = cost(ctx);
    let alert = if ctx.state.wallet.points(DUCKETS) < cost {
        Alert { kind: AlertKind::Alert, title: format!("${{{NOT_ENOUGH}}}"), summary: with_amount(ctx, NOT_ENOUGH, cost) }
    } else {
        Alert {
            kind: AlertKind::ConfirmThen(ConfirmAction::ReplenishRespect),
            title: TITLE.into(),
            summary: with_amount(ctx, DESCRIPTION, cost),
        }
    };
    ctx.emit(Event::Alert(alert));
}

pub fn confirmed(ctx: &mut Ctx) {
    ctx.post(&ReplenishRespect);
    if let Some(me) = ctx.state.me.as_mut() {
        me.replenish_respect();
    }
}
