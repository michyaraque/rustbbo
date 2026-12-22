use proto::messages::{Badge, write_activated_badges};
use ui::layout::localize;

use super::badge_filter::{BadgeKind, RarityFilter};
use super::badges::OwnedBadge;
use super::badges_view::{BadgeDetails, BadgeThumb};
use super::pages::PageClick;
use super::view::{Category, Menu};
use super::{Inventory, NAME};
use crate::content::localization::Params;
use crate::host::Ctx;
use crate::session::badges::{
    OWNER_COUNT, RARITY_BADGE, UNCOMMON_ENABLED, badge_description, badge_name, localization_key, rarity_label_key, rarity_tag_color,
    shows_owner_count,
};
use crate::session::unseen::UnseenCategory;

pub const FILTER_FIELD: &str = "badge_filter";
pub const GRID: &str = "inactive_items";
const WEAR: &str = "${inventory.badges.wearbadge}";
const CLEAR: &str = "${inventory.badges.clearbadge}";
const EVERY_RARITY: &str = "inventory.badges.filter.rarity.all";
const COMMON_RARITY: &str = "inventory.badges.filter.rarity.common";

fn rarity_label(rarity: RarityFilter, uncommon: bool) -> &'static str {
    match rarity {
        RarityFilter::All => EVERY_RARITY,
        RarityFilter::Common => COMMON_RARITY,
        RarityFilter::Tier(tier) => localization_key(tier, uncommon),
    }
}

fn thumb<'a>(owned: &'a OwnedBadge, selected: Option<&str>) -> BadgeThumb<'a> {
    BadgeThumb { code: &owned.badge.code, selected: Some(owned.badge.code.as_str()) == selected, unseen: owned.unseen }
}

impl Inventory {
    pub(super) fn receive_badge(&mut self, ctx: &Ctx, badge: Badge) {
        let unseen = ctx.state.unseen.is_unseen(UnseenCategory::Badge, badge.id);
        self.badges.update(badge, false, unseen);
    }

    pub(super) fn toggle_badge(&mut self, ctx: &mut Ctx) {
        let Some(code) = self.badges.selected.clone() else { return };
        let Some(worn) = self.badges.toggle(&code) else { return };
        let codes: Vec<&str> = worn.iter().map(String::as_str).collect();
        ctx.send("SetActivatedBadges", |w| write_activated_badges(w, &codes));
        self.refresh_badges(ctx);
    }

    pub(super) fn populate_badge_filters(&mut self, ctx: &Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let labels = BadgeKind::ALL.iter().map(|kind| boot.gamedata.texts.get(kind.label()).unwrap_or_default()).collect();
        view.populate(Menu::BadgeKind, labels, 0);
    }

    pub(super) fn badge_menu_selected(&mut self, ctx: &Ctx) {
        let Some(view) = self.view.as_ref() else { return };
        let picked = |menu| view.menu(menu).and_then(ui::dropmenu::selection).unwrap_or(0);
        let kind = BadgeKind::ALL.get(picked(Menu::BadgeKind)).copied().unwrap_or_default();
        let filter = &mut self.badges.filter;
        let rarity = filter.rarities().get(picked(Menu::BadgeRarity)).copied().unwrap_or_default();
        if (filter.kind, filter.rarity) != (kind, rarity) {
            (filter.kind, filter.rarity) = (kind, rarity);
            self.refresh_badges(ctx);
        }
    }

    pub(super) fn sync_badge_filter(&mut self, ctx: &Ctx) {
        if self.current() != Category::Badges {
            return;
        }
        let typing = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, FILTER_FIELD));
        let text = &mut self.badges.filter.text;
        if let Some(focus) = typing.filter(|focus| focus.text != *text) {
            text.clone_from(&focus.text);
        }
        if let Some(view) = self.view.as_mut() {
            view.set_filter_text(Category::Badges, text, typing.is_some());
        }
    }

    pub(super) fn show_badge_page(&mut self, ctx: &Ctx, page: PageClick) {
        if self.badges.filter.pages.turn(page) {
            if let Some(view) = self.view.as_mut() {
                view.scroll_to_top(Category::Badges, GRID);
            }
            self.refresh_badges(ctx);
        }
    }

    pub(super) fn refresh_badges(&mut self, ctx: &Ctx) {
        if self.current() != Category::Badges {
            return;
        }
        let phase = self.phase();
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        view.set_phase(phase);
        let texts = |key: &str| boot.gamedata.texts.get(key);
        let uncommon = boot.gamedata.variables.boolean(UNCOMMON_ENABLED);
        let (badges, hovered) = (&mut self.badges, self.hovered_page);
        if badges.offer_rarities(uncommon) {
            let labels = badges.filter.rarities().iter().map(|rarity| texts(rarity_label(*rarity, uncommon)).unwrap_or_default()).collect();
            view.populate(Menu::BadgeRarity, labels, badges.filter.chosen());
            view.enable_menu(Menu::BadgeRarity, badges.filter.is_choosable());
        }
        if badges.refilter(uncommon, |code| [badge_name(texts, code), badge_description(texts, &ctx.state.badge_limits, code)]) {
            view.scroll_to_top(Category::Badges, GRID);
        }
        view.set_pages(Category::Badges, badges.filter.pages, hovered);
        let selected = badges.selected.as_deref();
        let inactive: Vec<BadgeThumb> = badges.page().map(|owned| thumb(owned, selected)).collect();
        let worn: Vec<BadgeThumb> = badges.worn().map(|owned| thumb(owned, selected)).collect();
        view.set_badges(&inactive, &worn);
        let local = |text: &str| localize(text, texts);
        let details = selected.and_then(|code| badges.get(code)).map(|owned| {
            let Badge { code, owner_count, rarity, .. } = &owned.badge;
            let label = texts(rarity_label_key(*rarity, uncommon)).unwrap_or_default();
            BadgeDetails {
                code: code.clone(),
                name: badge_name(texts, code),
                description: badge_description(texts, &ctx.state.badge_limits, code),
                rarity: texts(RARITY_BADGE).unwrap_or_default().fill_param("rarity", &label),
                rarity_color: rarity_tag_color(*rarity, uncommon),
                owners: shows_owner_count(*owner_count)
                    .then(|| texts(OWNER_COUNT).unwrap_or_default().fill_param("count", &owner_count.to_string())),
                button: local(if badges.is_worn(code) { CLEAR } else { WEAR }),
                enabled: badges.can_toggle(code),
            }
        });
        view.set_badge_details(details.as_ref(), &local(WEAR));
    }
}
