use super::super::model::{Entry, PopupMode};
use super::HubView;
use super::targets::TileRef;
use crate::host::Boot;
use crate::session::activity_points::CurrencyIcons;

const POPUP_MARGIN: i32 = 4;
const POPUP_OFFSET: i32 = 2;
const CLAIM_COLOR: u32 = 106753;
const UNFAVORITE_COLOR: u32 = 7995440;

pub(super) struct Popup {
    pub(super) tile: Option<TileRef>,
    pub(super) ignore_until: f64,
}

impl HubView {
    pub(super) fn hide_popup(&mut self) {
        self.window.show("habbicon_item_popup", false);
        self.popup.tile = None;
        self.active = None;
    }

    pub(super) fn configure_popup(&mut self, entry: &Entry, boot: &Boot, texts: &impl Fn(&str) -> Option<String>) {
        let mode = PopupMode::resolve(entry);
        let localized = |key: &str, fallback: &str| texts(key).filter(|t| !t.is_empty()).unwrap_or_else(|| fallback.to_string());
        let described = matches!(mode, PopupMode::Purchase | PopupMode::Info);
        let purchase = mode == PopupMode::Purchase;
        let action = !purchase && mode != PopupMode::Info;
        let description = if purchase {
            localized("habbicon.popup.desc.not_owned", "Not owned")
        } else if mode == PopupMode::Info && entry.is_reward {
            if entry.owned || entry.favorite {
                localized("generic.owned", "Owned")
            } else if entry.claimable {
                localized("habbicon_reward.claim", "Claim")
            } else {
                localized("habbicon.popup.desc.locked", "Locked")
            }
        } else if entry.owned || entry.favorite {
            localized("generic.owned", "Owned")
        } else {
            localized("habbicon.popup.desc.not_owned", "Not owned")
        };
        let root = &mut self.window.root;
        if let Some(n) = root.find_mut("habbicon_popup_title") {
            n.caption = if entry.name.is_empty() { "Habbicon".into() } else { entry.name.clone() };
        }
        if let Some(n) = root.find_mut("habbicon_popup_description") {
            n.visible = described;
            if described {
                n.caption = description;
            }
        }
        if let Some(n) = root.find_mut("habbicon_popup_bottom_bar") {
            n.visible = purchase;
        }
        if let Some(n) = root.find_mut("habbicon_popup_action_row") {
            n.visible = action;
        }
        let button = match mode {
            PopupMode::Claim => Some((localized("habbicon_reward.claim", "Claim"), CLAIM_COLOR)),
            PopupMode::RemoveFavorite => Some((localized("habbicon.favourite.remove", "Remove from favourites"), UNFAVORITE_COLOR)),
            PopupMode::AddFavorite => Some((localized("habbicon.favourite.add", "Add to favourites"), CLAIM_COLOR)),
            _ => None,
        };
        if let Some(n) = root.find_mut("habbicon_popup_action_button")
            && let Some((caption, color)) = button
        {
            n.color = Some(color);
            if action {
                n.caption = caption;
            }
        }
        if purchase {
            let icons = CurrencyIcons::new(boot.gamedata.clone());
            let credits = entry.price_credits > 0 || entry.price_activity_points <= 0;
            if let Some(n) = root.find_mut("habbicon_popup_credits_row") {
                n.visible = credits;
            }
            if let Some(n) = root.find_mut("habbicon_popup_price") {
                n.caption = entry.price_credits.max(0).to_string();
            }
            if let Some(n) = root.find_mut("habbicon_popup_activity_points_row") {
                n.visible = entry.price_activity_points > 0;
            }
            if let Some(n) = root.find_mut("habbicon_popup_activity_points") {
                n.caption = entry.price_activity_points.max(0).to_string();
            }
            if let Some(n) = root.find_mut("habbicon_popup_activity_points_icon") {
                n.style = icons.style(entry.activity_point_type, false);
            }
        }
    }

    fn align_popup_prices(&mut self) {
        let root = &self.window.root;
        let width =
            |row: &str, text: &str| -> i32 { root.find(row).filter(|r| r.visible).and_then(|r| r.find(text)).map_or(0, |t| t.rect.w) };
        let d = width("habbicon_popup_credits_row", "habbicon_popup_price")
            .max(width("habbicon_popup_activity_points_row", "habbicon_popup_activity_points"));
        for (row, icon) in [
            ("habbicon_popup_credits_row", "habbicon_popup_currency_icon"),
            ("habbicon_popup_activity_points_row", "habbicon_popup_activity_points_icon"),
        ] {
            if let Some(holder) = self.window.root.find_mut(row).and_then(|r| r.children.iter_mut().find(|c| c.find(icon).is_some())) {
                holder.rect.x = d + 4;
            }
        }
    }

    pub(super) fn position_popup(&mut self, tile: TileRef) {
        self.align_popup_prices();
        self.window.arrange();
        let (Some(t), Some(layer), Some(popup)) =
            (self.window.rect_of(&tile.name()), self.window.rect_of("habbicon_popup_layer"), self.window.rect_of("habbicon_item_popup"))
        else {
            return;
        };
        let max_x = POPUP_MARGIN.max(layer.w - popup.w - POPUP_MARGIN);
        let x = (t.x - layer.x + ((t.w - popup.w) as f64 * 0.5) as i32).clamp(POPUP_MARGIN, max_x);
        let max_y = (layer.h - popup.h).max(0);
        let y = (t.y - layer.y - popup.h + POPUP_OFFSET).clamp(0, max_y);
        if let Some(n) = self.window.root.find_mut("habbicon_item_popup") {
            n.rect.x = x;
            n.rect.y = y;
        }
    }
}
