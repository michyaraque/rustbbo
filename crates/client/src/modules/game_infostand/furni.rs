use assets::gamedata::{Gamedata, base_class, color_index};
use proto::messages::{StuffData, StuffValues};
use render::Quad;
use ui::window::{Context, Window};

use crate::content::localization::Params;
use crate::content::localization::fill;
use crate::engine::pick::Target;
use crate::host::{ConfirmAction, Ctx, Event, Frame, State};
use crate::imaging::furni_image::{FurniImages, FurniLook, Wrapped};
use crate::imaging::item_overlay::Mark;
use crate::imaging::mannequin_image::{MannequinImages, Sources};
use crate::modules::game_furni::teleport_relink::teleports::is_relinkable;
use crate::modules::game_furni::widget::FurniWidget;
use crate::modules::game_furni::{PhotoIcon, actions};
use crate::windows::WindowPainter;
use crate::wired::access::inspect_furni_link;

use crate::session::ownership::Ownership;
use crate::session::rent::{RentOrder, RentRequest, RentedItem};

use super::branding::{BrandingFields, is_field};
use super::furni_purchase::{
    Offers, Owner, PurchaseButtons, ask_pickup, lost_on_pickup, open_owner, pickup_confirmed, place_more,
};
use super::music::{JukeboxSong, MusicFurni};
use super::place;

const TEXT_SPACER: i32 = 5;
const OWNER_REGION: &str = "owner_region";
const OWNER_LINK: &str = "owner_link";
const OWNER_LINK_OUT: i32 = 21;
const OWNER_LINK_OVER: i32 = 22;
const BORDER_PADDING: i32 = 20;
const BORDER_COLOR: (u32, u32) = (4013373, 4281545523);
const BUILDER_CLUB_COLOR: (u32, u32) = (3349504, 4283710744);
const TEMP_COLOR: (u32, u32) = (1321796, 4281289835);
const SPACERS: [&str; 4] = ["images_spacer", "owner_spacer", "group_details_spacer", "furni_details_spacer"];
const ROOM_CONTROLLER: i32 = 1;
const GUILD_ADMIN: i32 = 3;
const MODERATOR: i32 = 5;
const POLICY_CONTROLLER: i32 = 1;
const POLICY_EVERYBODY: i32 = 2;
const IMAGE: &str = "image";
const EXTERNAL_IMAGE: &str = "external_image";
const ELEMENTS: &str = "infostand_element_list";
const IMAGE_CONTAINER: &str = "image_container";
const MAX_IMAGE_WIDTH: i32 = 140;
const MAX_IMAGE_HEIGHT: i32 = 200;
const IMAGE_DIRECTION: i32 = 180;
const IMAGE_SCALE: i32 = 64;
const INITIAL_STATE: i32 = -1;
const BLANK_IMAGE_HEIGHT: i32 = 40;
const USE_BUTTON: &str = "infostand.use.button.enabled";
const PLACE_MORE: &str = "infostand.place_more.enabled";
const PURCHASE: [&str; 5] = ["bc_place_button", "catalog_button", "rent_button", "extend_button", "buyout_button"];
const BUTTONS: [&str; 9] =
    ["move", "rotate", "pickup", "save_branding_configuration", "use", "wired_inspect", "label_settings", "recolor", "relink"];
const FURNI_CHEST: i32 = 24;
const COINS_CHEST: i32 = 25;
const RECOLORABLE_LOGIC: &str = "furniture_recolorable";
const CRACKABLE_LOGIC: &str = "furniture_crackable";
const RELINK_TEXT: &str = "teleport.relink";
const RELINK_DEFAULT: &str = "Relink";
const HITS_TEXT: &str = "infostand.crackable_furni.hits_remaining";
const HITS: &str = "hits_remaining";
const NFT_INDICATOR: &str = "nft_indicator";
const NFT_ICON: &str = "nft_icon";
const NFT_ASSET: &str = "icon_nft";
const NFT_CLASS: &str = "nft_";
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
#[derive(Default)]
pub struct FurniStand {
    window: Option<Window>,
    target: Option<Target>,
    images: FurniImages,
    mannequins: MannequinImages,
    quads: Vec<render::Quad>,
    pickup: Pickup,
    offers: Option<(Offers, Owner)>,
    kind: Option<(i32, bool)>,
    music: Option<MusicFurni>,
    jukebox: JukeboxSong,
    branding: Option<BrandingFields>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Pickup {
    #[default]
    None,
    Eject,
    Full,
}

#[derive(Debug, Clone, Copy)]
struct Rights {
    room_owner: bool,
    level: i32,
    any_controller: bool,
}

struct FurniData {
    id: i32,
    type_id: i32,
    name: String,
    wall: bool,
    stickie: bool,
    nft: bool,
    usage_policy: i32,
    owner_id: i32,
    owner_name: String,
    is_owner: bool,
    rights: Rights,
    label_settings: bool,
    offers: Offers,
    expiration: f64,
}

impl FurniData {
    fn of(ctx: &Ctx, boot: &crate::host::Boot, target: Target) -> Option<Self> {
        let furnidata = &boot.gamedata.furnidata;
        let (id, wall, class, info, usage_policy, owner_id, owner_name) = match target {
            Target::Furni(id) => {
                let f = ctx.state.furni.floor.get(&id)?;
                (
                    id,
                    false,
                    f.class.clone(),
                    furnidata.floor(f.object.type_id)?,
                    f.object.usage_policy,
                    f.object.owner_id,
                    f.object.owner_name.clone(),
                )
            }
            Target::WallItem(id) => {
                let f = ctx.state.furni.wall.get(&id)?;
                (id, true, f.class.clone(), furnidata.wall(f.type_id)?, f.usage_policy, f.owner_id, f.owner_name.clone())
            }
            Target::Unit(_) => return None,
        };
        let name = match class.strip_prefix("poster") {
            Some(n) if wall => boot.gamedata.texts.get(&format!("poster_{}_name", n.trim())).unwrap_or_default(),
            _ => info.name.to_string(),
        };
        let room = ctx.state.room.as_ref();
        let me = ctx.state.me.as_ref();
        let expiration = match target {
            Target::Furni(id) => ctx.state.furni.floor.get(&id).map_or(-1.0, |f| {
                let left = f.object.expiry as f64;
                if left < 0.0 { left } else { (left - (ctx.time() * 1000.0 - f.received_ms) / 1000.0).max(0.0) }
            }),
            _ => -1.0,
        };
        let offers = Offers {
            purchase: info.offer_id,
            rent: info.rent_offer_id,
            builders_club: info.bc_offer_id,
            buyout: info.buyout,
            rent_buyout: info.rent_buyout,
            available_for_builders_club: info.builders_club,
        };
        Some(Self {
            offers,
            expiration,
            id,
            type_id: info.id,
            name,
            wall,
            stickie: class.contains("post_it"),
            nft: info.classname.starts_with(NFT_CLASS),
            usage_policy,
            owner_id,
            owner_name,
            is_owner: me.is_some_and(|m| m.id == owner_id),
            label_settings: !wall && !ctx.state.is_play_testing() && ctx.state.furni_labels.label(id).is_some() && ctx.state.wired_write(),
            rights: Rights {
                room_owner: room.is_some_and(|r| r.rights.owner),
                level: ctx.state.controller_level(),
                any_controller: me.is_some_and(|m| m.security_level >= MODERATOR),
            },
        })
    }
}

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

fn crackable_hits(state: &State, target: Target) -> Option<(i32, i32)> {
    let Target::Furni(id) = target else { return None };
    if actions::logic_of(state, id) != Some(CRACKABLE_LOGIC) {
        return None;
    }
    Some(match state.furni.floor.get(&id)?.object.data.values {
        StuffValues::Crackable { hits, target } => (hits, target),
        _ => (0, 0),
    })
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
        let rights = data.rights;
        let controller = rights.level >= ROOM_CONTROLLER;
        let (testing, free) = (ctx.state.is_play_testing(), ctx.state.has_free_furni_movements());
        let can_move = free || (!testing && (controller || data.is_owner || rights.room_owner || rights.any_controller));
        let can_rotate = can_move && !data.wall;
        let can_use = hits.is_some() || boot.gamedata.variables.get(USE_BUTTON).is_some_and(|v| matches!(v.as_str(), "1" | "true"))
            && (free || data.usage_policy == POLICY_EVERYBODY || ((data.usage_policy == POLICY_CONTROLLER || music == Some(MusicFurni::Jukebox)) && controller));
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
        self.window = Some(window);
        self.target = Some(target);
    }

    fn fit(window: &mut Window) {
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
    }

    pub fn save_branding(&self, ctx: &mut Ctx) {
        if let Some(branding) = &self.branding {
            branding.save(ctx);
        }
    }

    fn ask_rent(&self, ctx: &mut Ctx, furni_id: i32, request: RentRequest) {
        if let Some((type_id, wall)) = self.kind {
            ctx.emit(Event::RentConfirmation(RentOrder { item: RentedItem::Placed(furni_id), type_id, wall, request }));
        }
    }

    fn act(&mut self, ctx: &mut Ctx, button: &str) {
        let Some(target) = self.target else { return };
        match (button, target) {
            ("use", t) => actions::use_object(ctx, t),
            ("rotate", Target::Furni(id)) => actions::rotate(ctx, id),
            ("move", t) => actions::start_move(ctx, t),
            ("save_branding_configuration", _) => self.save_branding(ctx),
            ("label_settings", Target::Furni(id)) => ctx.emit(Event::FurnitureLabelSettings { furni_id: id }),
            ("recolor", Target::Furni(id)) => ctx.emit(Event::FurniWidget { furni_id: id, widget: FurniWidget::Recolor }),
            ("relink", Target::Furni(id)) => ctx.emit(Event::FurniWidget { furni_id: id, widget: FurniWidget::TeleportRelink }),
            ("wired_inspect", Target::Furni(id)) => ctx.emit(Event::ClientLink(inspect_furni_link(id, false))),
            ("wired_inspect", Target::WallItem(id)) => ctx.emit(Event::ClientLink(inspect_furni_link(id, true))),
            ("catalog_button", _) => {
                if let Some((offers, _)) = self.offers {
                    ctx.emit(Event::OpenCatalogOffer { offer_id: offers.purchase });
                }
            }
            ("rent_button", _) => {
                if let Some((offers, _)) = self.offers {
                    ctx.emit(Event::OpenCatalogOffer { offer_id: offers.rent });
                }
            }
            ("extend_button", Target::Furni(id) | Target::WallItem(id)) => self.ask_rent(ctx, id, RentRequest::Extend),
            ("buyout_button", Target::Furni(id) | Target::WallItem(id)) => self.ask_rent(ctx, id, RentRequest::Buyout),
            ("bc_place_button", _) => place_more(ctx, self.offers, self.kind),
            ("pickup", t) => {
                match self.pickup {
                    Pickup::None => {}
                    Pickup::Full if lost_on_pickup(ctx, t, self.offers) => ask_pickup(ctx, t),
                    Pickup::Full | Pickup::Eject => actions::pickup(ctx, t),
                }
                self.close();
            }
            _ => {}
        }
    }
}

impl FurniStand {
    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Music(event) => {
                if self.jukebox.changes(event, self.music)
                    && let (Some(window), Some(music)) = (self.window.as_mut(), self.music)
                {
                    self.jukebox.write(ctx, window, music);
                    window.arrange();
                    Self::fit(window);
                    window.arrange();
                }
            }
            Event::RoomEntered { .. } | Event::RoomLeft => self.jukebox.forget(),
            Event::Confirmed(ConfirmAction::PickUpClubFurni(target)) => pickup_confirmed(ctx, target),
            Event::PresentOpening { furni_id } if self.target == Some(Target::Furni(furni_id)) => self.close(),
            Event::Hover { x, y } => {
                if let Some(w) = self.window.as_mut() {
                    w.hover(x as i32, y as i32, false);
                    let over = w.hit(x as i32, y as i32).is_some_and(|p| p.iter().any(|n| n == OWNER_REGION));
                    if let Some(link) = w.node_mut(OWNER_LINK) {
                        link.style = if over { OWNER_LINK_OVER } else { OWNER_LINK_OUT };
                    }
                }
            }
            Event::Click { x, y } => {
                let Some(path) = self.window.as_ref().and_then(|w| w.hit(x as i32, y as i32)) else { return };
                if path.iter().any(|p| p == OWNER_REGION) {
                    open_owner(ctx, self.offers);
                    return;
                }
                if self.branding.as_ref().is_some_and(|branding| branding.click(ctx, &path)) {
                    return;
                }
                let purchase = path.iter().rev().find(|p| PURCHASE.contains(&p.as_str()));
                match purchase.or(path.last()).map(String::as_str) {
                    Some("") if path.iter().any(|p| p == "info_border") => self.close(),
                    Some(button) => {
                        let button = button.to_string();
                        self.act(ctx, &button);
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }

    fn removed(&self, state: &State) -> bool {
        match self.target {
            Some(Target::Furni(id)) => !state.furni.floor.contains_key(&id),
            Some(Target::WallItem(id)) => !state.furni.wall.contains_key(&id),
            Some(Target::Unit(_)) | None => false,
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.removed(ctx.state) {
            self.close();
        }
        if let Some(Target::Furni(id)) = self.target {
            let code = ctx.state.furni.floor.get(&id).and_then(|f| f.visual.guild()).map(|guild| guild.badge.clone());
            if let Some(code) = code {
                crate::imaging::group_badge::ensure(ctx, &code);
            }
        }
        let state = &mut *ctx.state;
        match (self.branding.as_mut(), self.window.as_mut()) {
            (Some(branding), Some(window)) => branding.follow(state.focus.as_ref(), window),
            _ if state.focus.as_ref().is_some_and(is_field) => state.focus = None,
            _ => {}
        }
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        self.quads.clear();
        let (look, values, guild, badge) = match self.target {
            Some(Target::Furni(id)) => match state.furni.floor.get(&id) {
                Some(f) => {
                    let guild = f.visual.guild();
                    let badge = guild.and_then(|guild| {
                        crate::imaging::group_badge::image_for(&state.assets, &state.social, &guild.badge, false)
                    });
                    let badge = match f.visual.outfit() {
                        Some(outfit) => {
                            self.mannequins.retain(|other| other == id);
                            let library = state.assets.peek(base_class(&f.class)).map(|loaded| &loaded.library);
                            let direction = library.and_then(|library| room::furni::view_direction(library, IMAGE_SCALE, IMAGE_DIRECTION));
                            let mut sources = Sources {
                                avatar: &boot.content.avatar,
                                gamedata: &boot.gamedata,
                                assets: &mut state.assets,
                                compositions: &mut state.compositions,
                            };
                            Some(self.mannequins.image(&mut sources, id, outfit, direction.unwrap_or_default()))
                        }
                        None => badge,
                    };
                    (
                        Some(FurniLook { class: &f.class, state: image_state(&f.object.data), color: f.visual.look().color_id }),
                        Some(&f.object.data.values).filter(|v| **v != StuffValues::Legacy),
                        guild.cloned(),
                        badge,
                    )
                }
                None => (None, None, None, None),
            },
            Some(Target::WallItem(id)) => match state.furni.wall.get(&id) {
                Some(f) => (
                    Some(FurniLook { class: &f.class, state: INITIAL_STATE, color: color_index(&f.class) }),
                    None,
                    None,
                    None,
                ),
                None => (None, None, None, None),
            },
            _ => (None, None, None, None),
        };
        let gift = match self.target {
            Some(Target::Furni(id)) => state.furni.floor.get(&id).and_then(|f| f.visual.gift_wrapping()),
            _ => None,
        };
        let photo = look.as_ref().is_some_and(|look| look.class.contains(EXTERNAL_IMAGE));
        let icon = state.furni.photo_icon.filter(|icon| photo && self.target == Some(Target::WallItem(icon.item)));
        if let Some(PhotoIcon { tex, .. }) = icon {
            let (width, height) = (f32::from(tex.w), f32::from(tex.h));
            self.quads.push(Quad::sprite(tex, -(width / 2.0).floor(), -(height / 2.0).floor(), false));
            if fit_image(window, i32::from(tex.h)) {
                window.arrange();
                Self::fit(window);
                window.arrange();
            }
        } else if let Some(look) = look {
            match gift {
                Some(frames) => {
                    let wrapped = Wrapped { direction: IMAGE_DIRECTION, frames, center: [0.0, 0.0] };
                    self.images.wrapped(&mut state.assets, &boot.gamedata, look, wrapped, &mut self.quads);
                }
                None => self.images.oriented_guild(
                    &mut state.assets,
                    &boot.gamedata,
                    look,
                    IMAGE_DIRECTION,
                    values,
                    badge,
                    [0.0, 0.0],
                    &mut self.quads,
                ),
            }
            let oversized = self.images.preview_size().is_some_and(|(w, h)| w > MAX_IMAGE_WIDTH || h > MAX_IMAGE_HEIGHT);
            if self.quads.is_empty() || oversized || photo {
                self.quads.clear();
                self.images.icon_with(
                    &mut state.assets,
                    &boot.gamedata,
                    look.class,
                    look.color,
                    guild.as_ref(),
                    [0.0, 0.0],
                    &mut self.quads,
                );
            }
            let height = if self.quads.is_empty() { BLANK_IMAGE_HEIGHT } else { self.images.preview_size().map_or(BLANK_IMAGE_HEIGHT, |s| s.1) };
            if fit_image(window, height) {
                window.arrange();
                Self::fit(window);
                window.arrange();
            }
        }
        place(window, &state.screen);
        if let Some(image) = window.rect_of(IMAGE).filter(|_| !self.quads.is_empty()) {
            let (dx, dy) = ((image.x + image.w / 2) as f32, (image.y + image.h / 2) as f32);
            let clip = render::Clip::Rect { x: image.x as f32, y: image.y as f32, w: image.w as f32, h: image.h as f32 };
            for q in &mut self.quads {
                q.origin[0] += dx;
                q.origin[1] += dy;
                q.clip = clip;
            }
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_content(&self.quads)
            .window(window, &mut state.ui);
    }
}

fn image_state(data: &StuffData) -> i32 {
    if data.values == StuffValues::Legacy { INITIAL_STATE } else { data.state_number() }
}

fn fit_image(window: &mut Window, height: i32) -> bool {
    let holder = if window.root.find(IMAGE_CONTAINER).is_some() { IMAGE_CONTAINER } else { ELEMENTS };
    let Some(container) = window.node_mut(holder) else { return false };
    let Some(at) = container.children.iter().position(|c| &*c.name == IMAGE) else { return false };
    let image = &mut container.children[at];
    let wanted = height.min(MAX_IMAGE_HEIGHT).max(image.height_limits.0);
    let delta = wanted - image.rect.h;
    if delta == 0 {
        return false;
    }
    let width = image.rect.w;
    image.resize(width, wanted);
    if image.params & ui::param::REFLECT_V != 0 {
        container.rect.h += delta;
        let size = (container.rect.w, container.rect.h);
        for (i, sibling) in container.children.iter_mut().enumerate() {
            if i != at {
                sibling.follow_parent(0, delta, size);
            }
        }
    }
    true
}
