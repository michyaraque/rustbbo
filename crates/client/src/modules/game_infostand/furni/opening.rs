use assets::gamedata::Gamedata;
use proto::messages::{StuffData, StuffValues};
use ui::window::{Context, Window};

use super::super::branding::BrandingFields;
use super::super::custom_variables::CustomVariables;
use super::super::furni_purchase::{Owner, PurchaseButtons};
use super::super::music::MusicFurni;
use super::details::{
    COINS_CHEST, FURNI_CHEST, FurniData, GUILD_ADMIN, POLICY_CONTROLLER, POLICY_EVERYBODY, Pickup, RECOLORABLE_LOGIC, ROOM_CONTROLLER,
    crackable_hits,
};
use super::{
    BORDER_COLOR, BORDER_PADDING, BUILDER_CLUB_COLOR, FurniStand, PLACE_MORE, PURCHASE, SPACERS, TEMP_COLOR, TEXT_SPACER, USE_BUTTON,
};
use crate::content::localization::Params;
use crate::content::localization::fill;
use crate::engine::pick::Target;
use crate::host::Ctx;
use crate::imaging::item_overlay::Mark;
use crate::modules::game_furni::actions;
use crate::modules::game_furni::teleport_relink::teleports::is_relinkable;
use crate::session::ownership::Ownership;

const BUTTONS: [&str; 9] =
    ["move", "rotate", "pickup", "save_branding_configuration", "use", "wired_inspect", "label_settings", "recolor", "relink"];

const RELINK_TEXT: &str = "teleport.relink";
const RELINK_DEFAULT: &str = "Relink";
const HITS_TEXT: &str = "infostand.crackable_furni.hits_remaining";
const HITS: &str = "hits_remaining";
const NFT_INDICATOR: &str = "nft_indicator";
const NFT_ICON: &str = "nft_icon";
const NFT_ASSET: &str = "icon_nft";
pub(super) const NFT_CLASS: &str = "nft_";
const NFT_HEIGHT: i32 = 22;

const HIDDEN: [&str; 14] = [
    "wired_chest_elements",
    NFT_INDICATOR,
    "group_details_spacer",
    "group_details_container",
    "expiration_text",
    "purchase_buttons",
    "furni_details_spacer",
    "chest_item_count",
    "furni_details_text",
    "custom_variables",
    "save_branding_configuration",
    "wired_inspect",
    "label_settings",
    "bcw_icon",
];

fn show_nft(window: &mut Window) {
    if let Some(icon) = window.node_mut(NFT_ICON) {
        icon.kind = "static_bitmap".into();
        icon.vars.insert("asset_uri".into(), NFT_ASSET.into());
    }
    if let Some(indicator) = window.node_mut(NFT_INDICATOR) {
        indicator.visible = true;
        indicator.rect.h = NFT_HEIGHT;
    }
}

fn show_chest(window: &mut Window, gamedata: &Gamedata, type_id: i32, data: &StuffData) {
    let kind = match gamedata.furnidata.floor(type_id).map(|f| f.special_type) {
        Some(FURNI_CHEST) => "furni",
        Some(COINS_CHEST) => "coin",
        _ => return,
    };
    let StuffValues::Map(_) = data.values else { return };
    let on = |key: &str| data.values.get(key) == Some("1");
    window.show("wired_chest_elements", on("is_wired_enabled"));
    window.show("locked_icon", on("locked"));
    window.show("name_extra_text", !data.chest_name.is_empty());
    if !data.chest_name.is_empty() {
        window.caption("name_extra_text", data.chest_name.clone());
    }
    let text = gamedata.texts.get(&format!("infostand.chest_contents.{kind}")).unwrap_or_default();
    window.show("chest_item_count", true);
    window.caption("chest_item_count", fill(&text, "amount", data.values.get("contents_count").unwrap_or("0")));
}

impl FurniStand {
    pub fn open(&mut self, ctx: &mut Ctx, target: Target) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(data) = FurniData::of(ctx, &boot, target) else {
            self.close();
            return;
        };
        let hits = crackable_hits(ctx.state, target);
        let music = MusicFurni::of(ctx.state, target);
        let layout = if hits.is_some() { &boot.content.ui.crackable_view } else { &boot.content.ui.furni_view };
        let root = music.and_then(|music| music.view(ctx.state)).unwrap_or_else(|| layout.root.clone());
        let mut window = Window::new(root).in_context(Context::Widgets);
        for name in HIDDEN {
            window.show(name, false);
        }
        window.show("name_extra_text", false);
        if data.nft {
            show_nft(&mut window);
        }
        let (border_color, spacer_color) = match Ownership::of(data.id) {
            Ownership::BuildersClub => BUILDER_CLUB_COLOR,
            Ownership::Temporary => TEMP_COLOR,
            Ownership::Player => BORDER_COLOR,
        };
        if let Some(border) = window.node_mut("info_border") {
            border.color = Some(border_color & 0xFF_FFFF);
        }
        for spacer in SPACERS {
            if let Some(n) = window.node_mut(spacer) {
                n.color = Some(spacer_color & 0xFF_FFFF);
            }
        }
        window.caption("name_text", data.name.clone());
        if let Some(name) = window.node_mut("name_text") {
            name.visible = true;
            name.rect.h = crate::windows::text_height(&boot.content.ui, &mut ctx.state.text, name) + TEXT_SPACER;
        }
        let owner = Owner::of(data.id, data.owner_id);
        window.show("owner_region", owner != Owner::None);
        window.show("owner_spacer", owner != Owner::None);
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        match owner {
            Owner::None => {}
            Owner::BuildersClub => {
                window.caption("owner_name", text("builder.catalog.title"));
                window.show("owner_link", false);
                window.show("bcw_icon", true);
                window.show("temp_icon", false);
            }
            Owner::Temporary => {
                window.caption("owner_name", text("temp.catalog.title"));
                window.show("owner_link", false);
                window.show("temp_icon", true);
                window.show("bcw_icon", false);
            }
            Owner::User(_) => {
                window.caption("owner_name", data.owner_name.clone());
                window.show("owner_link", true);
                window.show("bcw_icon", false);
                window.show("temp_icon", false);
            }
        }
        if let Some((hits, target)) = hits {
            window.caption(HITS, fill(&fill(&text(HITS_TEXT), "hits", &hits.to_string()), "target", &target.to_string()));
        }
        let mut marks = None;
        if let Target::Furni(id) = target
            && let Some(furni) = ctx.state.furni.floor.get(&id)
        {
            show_chest(&mut window, &boot.gamedata, furni.object.type_id, &furni.object.data);
            marks = Some((Mark::limited(&furni.object.data), Mark::rarity(&furni.object.data)));
        }
        if let (Some((limited, rarity)), Some(overlays)) = (marks, ctx.state.overlays()) {
            window.show("unique_item_background_container", limited.is_some());
            window.show("unique_item_overlay_container", limited.is_some());
            window.show("rarity_item_overlay_container", rarity.is_some());
            overlays.mark_named(&mut window.root, "unique_item_plaque_widget", limited);
            overlays.mark_named(&mut window.root, "rarity_item_overlay_widget", rarity);
        }
        let my_id = ctx.state.me.as_ref().map_or(-1, |m| m.id);
        let rented = data.expiration >= 0.0;
        if rented && owner == Owner::User(my_id) {
            let time = crate::modules::game_messenger::time::friendly_text(|k| boot.gamedata.texts.get(k), data.expiration, "", 3.0);
            window.caption("expiration_text", text("infostand.rent.expiration").fill_param("time", &time));
            window.show("expiration_text", true);
        }
        let flag = |key: &str| boot.gamedata.variables.get(key).is_some_and(|v| matches!(v.as_str(), "1" | "true"));
        let can_place = ctx.state.builders_club.can_place(crate::session::builders_club::room_facts(ctx.state), ctx.time());
        let purchase = PurchaseButtons::of(data.is_owner, rented, data.offers, can_place, flag(PLACE_MORE));
        for (name, visible) in PURCHASE.into_iter().zip(purchase.visible()) {
            window.show(name, visible);
        }
        window.show("purchase_buttons", purchase.any());
        if data.rights.any_controller {
            window.show("furni_details_spacer", true);
            window.show("furni_details_text", true);
            window.caption("furni_details_text", format!("id: {}", data.id));
        }
        let branding = BrandingFields::of(ctx.state, target).filter(|_| data.rights.any_controller);
        if let Some(branding) = &branding {
            branding.add_to(ctx.state, &mut window);
        }
        let variables = CustomVariables::of(ctx.state, target).filter(|_| data.rights.any_controller);
        if let Some(variables) = &variables {
            variables.add_to(&mut window);
        }
        let rights = data.rights;
        let controller = rights.level >= ROOM_CONTROLLER;
        let (testing, free) = (ctx.state.is_play_testing(), ctx.state.has_free_furni_movements());
        let can_move = free || (!testing && (controller || data.is_owner || rights.room_owner || rights.any_controller));
        let can_rotate = can_move && !data.wall;
        let can_use = hits.is_some()
            || boot.gamedata.variables.get(USE_BUTTON).is_some_and(|v| matches!(v.as_str(), "1" | "true"))
                && (free
                    || data.usage_policy == POLICY_EVERYBODY
                    || ((data.usage_policy == POLICY_CONTROLLER || music == Some(MusicFurni::Jukebox)) && controller));
        let pickup = if testing || data.stickie {
            Pickup::None
        } else if data.is_owner || rights.any_controller {
            Pickup::Full
        } else if rights.room_owner || rights.level >= GUILD_ADMIN {
            Pickup::Eject
        } else {
            Pickup::None
        };
        let recolorable = matches!(target, Target::Furni(id) if actions::logic_of(ctx.state, id) == Some(RECOLORABLE_LOGIC));
        let can_recolor = recolorable && !testing && (controller || rights.room_owner || rights.any_controller);
        let can_relink = !testing && matches!(target, Target::Furni(id) if is_relinkable(ctx.state, id));
        if let Some(button) = window.node_mut("relink").filter(|_| can_relink) {
            button.set_caption(boot.gamedata.texts.get(RELINK_TEXT).as_deref().unwrap_or(RELINK_DEFAULT));
        }
        let wired_inspect = !testing && ctx.state.wired_inspect_button();
        for button in BUTTONS {
            let visible = match button {
                "move" => can_move,
                "rotate" => can_rotate,
                "use" => can_use,
                "pickup" => pickup != Pickup::None,
                "label_settings" => data.label_settings,
                "recolor" => can_recolor,
                "relink" => can_relink,
                "wired_inspect" => wired_inspect,
                "save_branding_configuration" => branding.is_some(),
                _ => false,
            };
            window.show(button, visible);
        }
        let key = if pickup == Pickup::Eject { "infostand.button.eject" } else { "infostand.button.pickup" };
        if let Some(text) = boot.gamedata.texts.get(key) {
            window.caption("pickup", text);
        }
        window.show("button_list", branding.is_some() || can_move || can_rotate || pickup != Pickup::None || can_use || data.label_settings || can_recolor);
        if let Some(music) = music {
            if music == MusicFurni::Jukebox {
                self.jukebox.follow(ctx.state);
            }
            self.jukebox.write(ctx, &mut window, music);
        }
        crate::windows::autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        window.arrange();
        Self::fit(&mut window);
        window.arrange();
        self.pickup = pickup;
        self.offers = Some((data.offers, owner));
        self.kind = Some((data.type_id, data.wall));
        self.music = music;
        self.branding = branding;
        self.variables = variables;
        self.window = Some(window);
        self.target = Some(target);
    }

    pub(super) fn fit(window: &mut Window) {
        let Some(list) = window.node_mut("infostand_element_list") else { return };
        list.rect.h = list.extent;
        let list_h = list.rect.h;
        let buttons_w = window
            .node_mut("button_list")
            .filter(|b| b.visible)
            .map(|b| {
                let w = b.children.iter().filter(|c| c.visible).map(|c| c.rect.x + c.rect.w).max().unwrap_or(0);
                b.rect.w = w;
                w
            })
            .unwrap_or(0);
        let Some(border) = window.node_mut("info_border") else { return };
        border.rect.h = list_h + BORDER_PADDING;
        let border_w = border.rect.w;
        let width = border_w.max(buttons_w);
        window.root.rect.w = width;
        for child in &mut window.root.children {
            child.rect.x = width - child.rect.w;
        }
    }

    pub fn close(&mut self) {
        self.window = None;
        self.target = None;
        self.offers = None;
        self.kind = None;
        self.music = None;
        self.branding = None;
        self.variables = None;
    }
}
