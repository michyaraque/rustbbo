use proto::messages::{CatalogOffer, CatalogPage};
use ui::layout::Node;

use super::attach;
use crate::content::localization::Params;
use crate::host::{Ctx, State};
use crate::modules::game_catalog::Catalog;
use crate::modules::game_catalog::product::catalogue_url;
use crate::modules::game_catalog::view::localize_page;
use crate::session::activity_points::{self, icon_style};

const SPECIAL: &str = "specialInfoWidget";
const SPECIAL_VIEW: &str = "special_info_widget";
const SPECIAL_TEXT: &str = "ctlg_special_txt";
const POINTS: &str = "activityPointDisplayWidget";
const POINTS_VIEW: &str = "activity_point_display_widget";
const POINTS_ICON: &str = "activity_point_icon";
const POINTS_TEXT: &str = "activity_points_txt";
const POINTS_LABEL: &str = "catalog.purchase.youractivitypoints";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Balance {
    kind: i32,
    amount: i32,
}

fn currency(offers: &[CatalogOffer]) -> Option<i32> {
    offers.iter().map(|offer| offer.points_type).find(|kind| *kind > 0)
}

pub fn open(ctx: &mut Ctx, root: &mut Node, page: &CatalogPage) -> Option<Balance> {
    if attach(ctx, root, SPECIAL, SPECIAL_VIEW)
        && let (Some(boot), Some(widget)) = (ctx.state.boot.as_ref(), root.find_mut(SPECIAL))
    {
        widget.visible = true;
        if let Some(text) = widget.find_mut(SPECIAL_TEXT) {
            text.caption.clear();
        }
        let base = catalogue_url(&boot.gamedata);
        localize_page(widget, &page.layout, &page.texts, &page.images, |name| format!("{base}{name}.gif"));
    }
    let kind = currency(&page.offers)?;
    let told = ctx.state.boot.as_ref()?.gamedata.texts.get(POINTS_LABEL).is_some_and(|text| text != POINTS_LABEL);
    if !told || !attach(ctx, root, POINTS, POINTS_VIEW) {
        return None;
    }
    let boot = ctx.state.boot.as_ref()?;
    let widget = root.find_mut(POINTS)?;
    widget.visible = true;
    if let Some(icon) = widget.find_mut(POINTS_ICON) {
        icon.style = icon_style(kind, true, &boot.gamedata.variables);
    }
    let balance = Balance { kind, amount: ctx.state.wallet.points(kind) };
    tell(ctx.state, root, balance);
    Some(balance)
}

fn tell(state: &State, root: &mut Node, balance: Balance) {
    let (Some(boot), Some(label)) = (state.boot.as_ref(), root.find_mut(POINTS_TEXT)) else { return };
    let text = boot.gamedata.texts.get(POINTS_LABEL).unwrap_or_default();
    label.caption = text
        .fill_param("activitypoints", &balance.amount.to_string())
        .fill_param("currencyname", &activity_points::name(balance.kind, &boot.gamedata));
}

impl Catalog {
    pub(super) fn hide_special_info(&mut self) {
        if let Some(view) = self.view.as_mut().filter(|_| self.selected.is_some()) {
            view.window.show(SPECIAL, false);
        }
    }

    pub(super) fn follow_balance(&mut self, ctx: &Ctx) {
        let Some(balance) = self.widgets.balance.as_mut() else { return };
        let amount = ctx.state.wallet.points(balance.kind);
        if std::mem::replace(&mut balance.amount, amount) != amount
            && let Some(view) = self.view.as_mut()
        {
            tell(ctx.state, &mut view.window.root, *balance);
            view.window.arrange();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_points_currency_of_the_page_is_told() {
        let offers = |kinds: &[i32]| -> Vec<CatalogOffer> {
            kinds.iter().map(|kind| CatalogOffer { points_type: *kind, ..CatalogOffer::default() }).collect()
        };
        assert_eq!(currency(&offers(&[0, 2, 5])), Some(2));
        assert_eq!(currency(&offers(&[5, 2])), Some(5));
        assert_eq!(currency(&[]), None);
    }
}
