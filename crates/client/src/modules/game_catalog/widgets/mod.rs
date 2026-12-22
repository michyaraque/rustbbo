mod badges;
mod guild;
mod limited;
mod notes;
pub mod pets;

use proto::messages::{BadgesFragment, GroupEntry, PetNameApproval, SellablePetPalettes, StuffValues};
use proto::wire::{Reader, WireResult};
use render::TexRect;
use ui::layout::Node;
use ui::skin::State as Look;

use self::badges::{BadgeSelector, OwnedBadges};
use self::guild::GuildSelector;
use self::limited::SupplyRefresh;
use self::notes::Balance;
use self::pets::PetShop;
use super::avatar_preview::AvatarPreview;
use super::product::{BADGE, HABBICON, main_product};
use super::{Catalog, NAME};
use crate::host::{Ctx, Frame, State};
use crate::imaging::group_badge;
use crate::imaging::item_overlay::Shine;
use crate::modules::game_inventory::badges_view::badge_url;

pub const PACKETS: [&str; 5] = ["GuildMemberships", "Badges", "BadgeReceived", "SellablePetPalettes", "ApproveName"];
pub const BADGE_SEARCH_FIELD: &str = "shop_badge_search";
const LAYOUTS: [(&str, &str); 5] = [
    ("guild_custom_furni", "layout_guild_custom_furni"),
    ("guild_forum", "layout_guild_forum"),
    ("badge_display", "layout_badge_display"),
    ("petcustomization", "layout_petcustomization"),
    ("pets", "layout_pets"),
];
const ADDON_BADGE: &str = "addOnBadgeViewWidget";
const ADDON_BADGE_VIEW: &str = "add_on_badge_view_widget";
const ADDON_BADGE_IMAGE: &str = "badge";
const FIRST_PRODUCT: &str = "firstProductAutoSelectorWidget";
const PURCHASE: &str = "purchaseWidget";
const BUY: &str = "buy_button";
const GIFT: &str = "gift_button";
const LABEL: &str = "purchase_label";
const NO_GIFT: &str = "NO_GIFT_OPTION";
const DISABLED_BLEND: f32 = 0.5;

pub fn layout(code: &str) -> Option<(&'static str, &'static str)> {
    LAYOUTS.into_iter().find(|(known, _)| *known == code)
}

fn attach(ctx: &mut Ctx, page: &mut Node, holder: &str, view: &str) -> bool {
    let Some(node) = page.find_mut(holder) else { return false };
    let Some(mut content) = ctx.state.instantiate(view) else { return false };
    (content.rect.x, content.rect.y) = (0, 0);
    node.children = vec![content];
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Extra {
    #[default]
    Optional,
    Required,
}

#[derive(Default)]
pub struct PageWidgets {
    guild: Option<GuildSelector>,
    badges: Option<BadgeSelector>,
    owned: OwnedBadges,
    pets: Option<PetShop>,
    supply: Option<SupplyRefresh>,
    balance: Option<Balance>,
    extra: Extra,
    withheld: bool,
    values: Option<StuffValues>,
    pub avatar: AvatarPreview,
    chosen: String,
    shine: Shine,
}

impl PageWidgets {
    pub fn values(&self) -> Option<&StuffValues> {
        self.values.as_ref()
    }

    pub fn badge(&self, state: &State) -> Option<TexRect> {
        match (&self.guild, &self.badges) {
            (Some(guild), _) => group_badge::image_for(&state.assets, &state.social, guild.badge()?, false),
            (None, Some(badges)) => state.assets.peek_image(&badge_url(badges.selected()?)),
            (None, None) => None,
        }
    }
}

fn habbicon_owned(ctx: &Ctx, offer: &proto::messages::CatalogOffer) -> bool {
    let id = main_product(offer).filter(|product| product.kind == HABBICON).and_then(|product| product.extra.trim().parse().ok());
    id.is_some_and(|id| ctx.state.habbicons.store.owned_habbicon(id).is_some_and(|habbicon| habbicon.state.is_owned()))
}

impl Catalog {
    pub(super) fn open_widgets(&mut self, ctx: &mut Ctx) {
        let (Some(view), Some(page)) = (self.view.as_mut(), self.page.as_ref()) else { return };
        let owned = std::mem::take(&mut self.widgets.owned);
        self.widgets = PageWidgets { owned, ..PageWidgets::default() };
        let Some(root) = view.window.node_mut("layoutContainer") else { return };
        limited::prepare(ctx, root);
        self.widgets.balance = notes::open(ctx, root, page);
        attach(ctx, root, ADDON_BADGE, ADDON_BADGE_VIEW);
        self.widgets.guild = GuildSelector::open(ctx, root);
        self.widgets.badges = BadgeSelector::open(ctx, root, &mut self.widgets.owned);
        self.widgets.pets = PetShop::open(ctx, root, &page.offers);
        if self.widgets.guild.is_some() || self.widgets.badges.is_some() {
            self.widgets.extra = Extra::Required;
        }
        let first = root.find(FIRST_PRODUCT).is_some() || self.widgets.badges.is_some() || self.widgets.pets.is_some();
        view.window.arrange();
        if first && !page.offers.is_empty() {
            self.select(ctx, Some(0));
        } else {
            self.show_pet_offer(ctx);
        }
    }

    pub(super) fn widgets_selected(&mut self, ctx: &Ctx) {
        if self.widgets.extra == Extra::Required {
            self.extra.clone_from(&self.widgets.chosen);
        }
        self.hide_special_info();
        self.show_supply(ctx);
        self.show_pet_offer(ctx);
        self.show_addon_badge();
        self.gate_purchase(ctx);
    }

    fn show_addon_badge(&mut self) {
        let offer = self.selected.and_then(|index| self.page.as_ref()?.offers.get(index));
        let code = offer.and_then(|offer| offer.products.iter().find(|product| product.kind == BADGE)).map(|product| &product.extra);
        let Some(code) = code.filter(|code| !code.is_empty()) else { return };
        let holder = self.view.as_mut().and_then(|view| view.window.node_mut(ADDON_BADGE));
        if let Some(badge) = holder.and_then(|holder| holder.find_mut(ADDON_BADGE_IMAGE)) {
            badge.kind = "static_bitmap".into();
            badge.vars.insert("asset_uri".into(), badge_url(code).into());
        }
    }

    pub(super) fn gate_purchase(&mut self, ctx: &Ctx) {
        let offer = self.selected.and_then(|index| self.page.as_ref()?.offers.get(index));
        let Some(view) = self.view.as_mut().filter(|_| !matches!(self.mode, super::mode::CatalogType::Builder)) else { return };
        view.window.show(PURCHASE, !self.widgets.withheld);
        let Some(offer) = offer else { return };
        let owned = habbicon_owned(ctx, offer);
        let locked = ctx.state.me.as_ref().is_some_and(|me| me.account_safety_locked);
        let ready = !(self.widgets.extra == Extra::Required && self.extra.is_empty());
        let sellable = ready && !owned && !locked && !limited::sold_out(offer);
        let single = !self.bundle || self.quantity.value == 1;
        let no_gifts = view.window.root.find(PURCHASE).is_some_and(|purchase| purchase.has_tag(NO_GIFT));
        view.window.show(GIFT, !offer.rent && !no_gifts);
        for (name, enabled) in [(BUY, sellable), (GIFT, sellable && offer.giftable && single)] {
            if let Some(button) = view.window.node_mut(name) {
                match (enabled, button.state) {
                    (false, _) => button.state = Look::Disabled,
                    (true, Look::Disabled) => button.state = Look::Default,
                    (true, _) => {}
                }
                button.blend = if enabled { 1.0 } else { DISABLED_BLEND };
            }
        }
        let caption = match (owned, offer.rent) {
            (true, _) => "generic.owned",
            (false, true) => "catalog.purchase_confirmation.rent",
            (false, false) => "catalog.purchase_confirmation.buy",
        };
        let texts = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.texts);
        view.window.caption(LABEL, texts.and_then(|texts| texts.get(caption)).unwrap_or_default());
    }

    pub(super) fn can_buy(&self) -> bool {
        self.view.as_ref().and_then(|view| view.window.root.find(BUY)).is_some_and(|button| button.state != Look::Disabled)
    }

    fn choose(&mut self, ctx: &Ctx, extra: String, values: Option<StuffValues>) {
        self.widgets.chosen.clone_from(&extra);
        self.extra = extra;
        self.widgets.values = values;
        self.gate_purchase(ctx);
        self.dirty = true;
    }

    pub(super) fn widgets_packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "GuildMemberships" => {
                let groups: Vec<GroupEntry> = proto::messages::parse_guild_memberships(r)?;
                self.show_groups(ctx, groups);
            }
            "Badges" => {
                let fragment: BadgesFragment = proto::messages::parse_badges(r)?;
                if self.widgets.owned.receive(fragment) {
                    self.show_owned_badges(ctx);
                }
            }
            "SellablePetPalettes" => {
                let answer = SellablePetPalettes::parse(r)?;
                self.palettes_received(ctx, answer);
            }
            "ApproveName" => {
                let approval = PetNameApproval::parse(r)?;
                self.name_answered(ctx, &approval);
            }
            _ => {
                let badge = proto::messages::Badge::parse(r)?;
                self.widgets.owned.add(badge.code);
            }
        }
        Ok(())
    }

    pub(super) fn click_widgets(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return false };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        let Some(path) = view.window.hit(x, y) else { return false };
        self.click_guild(ctx, &path) || self.click_badges(ctx, &path) || self.click_pets(ctx, &path)
    }

    pub(super) fn update_widgets(&mut self, ctx: &mut Ctx) {
        self.refresh_supply(ctx);
        self.follow_balance(ctx);
        self.observe_badge_search(ctx);
        self.observe_pet_name(ctx);
    }

    pub(super) fn prepare_widgets(&mut self, ctx: &mut Ctx) {
        self.prepare_guild(ctx);
        self.prepare_pets(ctx);
        let Some(view) = self.view.as_mut() else { return };
        self.widgets.shine.animate(ctx.time() * 1000.0, Some(&mut view.window.root));
        if let Some(badges) = self.widgets.badges.as_mut() {
            badges.refresh(&mut view.window);
        }
    }

    pub(super) fn draw_widgets(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(guild) = self.widgets.guild.as_mut() {
            guild.draw_popup(ctx.state, frame);
        }
        self.draw_breed_popup(ctx, frame);
    }
}

fn field(ctx: &Ctx, name: &str) -> Option<String> {
    ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, name)).map(|focus| focus.text.clone())
}
