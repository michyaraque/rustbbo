use ui::window::{Context, Window};

use crate::engine::pick::Target;
use crate::furni_image::{FurniImages, FurniLook};
use crate::builders_club::{BuilderInsert, InsertSource};
use crate::host::{Ctx, Event, Frame, Placement};
use crate::modules::game_furni::actions;
use crate::windows::WindowPainter;

use super::place;

const TEXT_SPACER: i32 = 5;
const PLACEMENT_PAGE_ID: i32 = -1;
const OWNER_REGION: &str = "owner_region";
const OWNER_LINK: &str = "owner_link";
const OWNER_LINK_OUT: i32 = 21;
const OWNER_LINK_OVER: i32 = 22;
const BORDER_PADDING: i32 = 20;
const BORDER_COLOR: (u32, u32) = (4013373, 4281545523);
const BUILDER_CLUB_COLOR: (u32, u32) = (3349504, 4283710744);
const TEMP_COLOR: (u32, u32) = (1321796, 4281289835);
const SPACERS: [&str; 4] = ["images_spacer", "owner_spacer", "group_details_spacer", "furni_details_spacer"];
const MAX_CLUB_FURNI_ID: i32 = i32::MAX;
const MIN_CLUB_FURNI_ID: i32 = MAX_CLUB_FURNI_ID - 65535;
const MAX_TEMP_FURNI_ID: i32 = MIN_CLUB_FURNI_ID - 1;
const MIN_TEMP_FURNI_ID: i32 = MAX_TEMP_FURNI_ID - 16383;
const ROOM_CONTROLLER: i32 = 1;
const GUILD_ADMIN: i32 = 3;
const MODERATOR: i32 = 5;
const POLICY_CONTROLLER: i32 = 1;
const POLICY_EVERYBODY: i32 = 2;
const IMAGE: &str = "image";
const IMAGE_CONTAINER: &str = "image_container";
const MAX_IMAGE_HEIGHT: i32 = 200;
const BLANK_IMAGE_HEIGHT: i32 = 40;
const USE_BUTTON: &str = "infostand.use.button.enabled";
const PLACE_MORE: &str = "infostand.place_more.enabled";
const PURCHASE: [&str; 5] = ["bc_place_button", "catalog_button", "rent_button", "extend_button", "buyout_button"];
const BUTTONS: [&str; 9] =
    ["move", "rotate", "pickup", "save_branding_configuration", "use", "wired_inspect", "label_settings", "recolor", "relink"];
const HIDDEN: [&str; 14] = [
    "wired_chest_elements",
    "nft_indicator",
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
    quads: Vec<render::Quad>,
    pickup: Pickup,
    offers: Option<(Offers, Owner)>,
    kind: Option<(i32, bool)>,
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
    usage_policy: i32,
    owner_id: i32,
    owner_name: String,
    is_owner: bool,
    rights: Rights,
    label_settings: bool,
    offers: Offers,
    expiration: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Offers {
    purchase: i32,
    rent: i32,
    builders_club: i32,
    buyout: bool,
    rent_buyout: bool,
    available_for_builders_club: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct PurchaseButtons {
    place_more: bool,
    catalog: bool,
    rent: bool,
    extend: bool,
    buyout: bool,
}

impl PurchaseButtons {
    fn of(is_owner: bool, rented: bool, offers: Offers, can_place_with_bc: bool, place_more_enabled: bool) -> Self {
        let renting = is_owner && rented;
        Self {
            place_more: offers.builders_club >= 0 && offers.available_for_builders_club && can_place_with_bc && place_more_enabled,
            catalog: !renting && offers.purchase >= 0,
            rent: !renting && offers.rent >= 0,
            extend: renting && offers.rent_buyout,
            buyout: renting && offers.buyout,
        }
    }

    fn visible(self) -> [bool; 5] {
        [self.place_more, self.catalog, self.rent, self.extend, self.buyout]
    }

    fn any(self) -> bool {
        self.visible().contains(&true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    None,
    BuildersClub,
    Temporary,
    User(i32),
}

impl Owner {
    fn of(furni_id: i32, owner_id: i32) -> Self {
        match furni_id {
            MIN_CLUB_FURNI_ID..=MAX_CLUB_FURNI_ID => Self::BuildersClub,
            MIN_TEMP_FURNI_ID..=MAX_TEMP_FURNI_ID => Self::Temporary,
            _ if owner_id == 0 => Self::None,
            _ => Self::User(owner_id),
        }
    }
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
            usage_policy,
            owner_id,
            owner_name,
            is_owner: me.is_some_and(|m| m.id == owner_id),
            label_settings: !wall && ctx.state.furni_labels.label(id).is_some() && ctx.state.wired_write(),
            rights: Rights {
                room_owner: room.is_some_and(|r| r.rights.owner),
                level: room.map_or(0, |r| r.rights.controller),
                any_controller: me.is_some_and(|m| m.security_level >= MODERATOR),
            },
        })
    }
}

impl FurniStand {
    pub fn open(&mut self, ctx: &mut Ctx, target: Target) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(data) = FurniData::of(ctx, &boot, target) else {
            self.close();
            return;
        };
        let mut window = Window::new(boot.content.ui.furni_view.root.clone()).in_context(Context::Widgets);
        for name in HIDDEN {
            window.show(name, false);
        }
        window.show("name_extra_text", false);
        let (border_color, spacer_color) = match data.id {
            MIN_CLUB_FURNI_ID..=MAX_CLUB_FURNI_ID => BUILDER_CLUB_COLOR,
            MIN_TEMP_FURNI_ID..=MAX_TEMP_FURNI_ID => TEMP_COLOR,
            _ => BORDER_COLOR,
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
        let my_id = ctx.state.me.as_ref().map_or(-1, |m| m.id);
        let rented = data.expiration >= 0.0;
        if rented && owner == Owner::User(my_id) {
            let time = crate::modules::game_messenger::time::friendly_text(|k| boot.gamedata.texts.get(k), data.expiration, "", 3.0);
            window.caption("expiration_text", text("infostand.rent.expiration").replace("%time%", &time));
            window.show("expiration_text", true);
        }
        let flag = |key: &str| boot.gamedata.variables.get(key).is_some_and(|v| matches!(v.as_str(), "1" | "true"));
        let can_place = ctx.state.builders_club.can_place(crate::builders_club::room_facts(ctx.state), ctx.time());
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
        let rights = data.rights;
        let controller = rights.level >= ROOM_CONTROLLER;
        let can_move = controller || data.is_owner || rights.room_owner || rights.any_controller;
        let can_rotate = can_move && !data.wall;
        let can_use = boot.gamedata.variables.get(USE_BUTTON).is_some_and(|v| matches!(v.as_str(), "1" | "true"))
            && (data.usage_policy == POLICY_EVERYBODY || (data.usage_policy == POLICY_CONTROLLER && controller));
        let pickup = if data.stickie {
            Pickup::None
        } else if data.is_owner || rights.any_controller {
            Pickup::Full
        } else if rights.room_owner || rights.level >= GUILD_ADMIN {
            Pickup::Eject
        } else {
            Pickup::None
        };
        for button in BUTTONS {
            let visible = match button {
                "move" => can_move,
                "rotate" => can_rotate,
                "use" => can_use,
                "pickup" => pickup != Pickup::None,
                "label_settings" => data.label_settings,
                _ => false,
            };
            window.show(button, visible);
        }
        let key = if pickup == Pickup::Eject { "infostand.button.eject" } else { "infostand.button.pickup" };
        if let Some(text) = boot.gamedata.texts.get(key) {
            window.caption("pickup", text);
        }
        window.show("button_list", can_move || can_rotate || pickup != Pickup::None || can_use || data.label_settings);
        crate::windows::autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        window.arrange();
        Self::fit(&mut window);
        window.arrange();
        self.pickup = pickup;
        self.offers = Some((data.offers, owner));
        self.kind = Some((data.type_id, data.wall));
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
    }

    fn place_more(&self, ctx: &mut Ctx) {
        let (Some((offers, _)), Some((type_id, wall))) = (self.offers, self.kind) else { return };
        if ctx.state.room.is_none() {
            return;
        }
        let offer_id = offers.builders_club;
        let insert = BuilderInsert { source: InsertSource::Infostand, page_id: PLACEMENT_PAGE_ID, offer_id, extra: String::new(), keep: true };
        ctx.state.builders_club.insert = Some(insert);
        ctx.state.placing = Some(Placement::Builder { offer_id, type_id, wall });
    }

    fn open_owner(&self, ctx: &mut Ctx) {
        match self.offers {
            Some((_, Owner::User(user_id))) => ctx.post(&proto::messages::GetExtendedProfile { user_id, open: true }),
            Some((offers, Owner::BuildersClub)) if offers.available_for_builders_club && offers.purchase >= 0 => {
                ctx.emit(Event::OpenBuilderCatalogOffer { offer_id: offers.purchase })
            }
            Some((_, Owner::BuildersClub)) => ctx.emit(Event::ToggleBuilderCatalog),
            _ => {}
        }
    }

    fn act(&mut self, ctx: &mut Ctx, button: &str) {
        let Some(target) = self.target else { return };
        match (button, target) {
            ("use", t) => actions::use_object(ctx, t),
            ("rotate", Target::Furni(id)) => actions::rotate(ctx, id),
            ("move", t) => actions::start_move(ctx, t),
            ("label_settings", Target::Furni(id)) => ctx.emit(Event::FurnitureLabelSettings { furni_id: id }),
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
            ("extend_button", Target::Furni(id) | Target::WallItem(id)) => ctx.emit(Event::RentConfirmation { furni_id: id, buyout: false }),
            ("buyout_button", Target::Furni(id) | Target::WallItem(id)) => ctx.emit(Event::RentConfirmation { furni_id: id, buyout: true }),
            ("bc_place_button", _) => self.place_more(ctx),
            ("pickup", t) => {
                if self.pickup != Pickup::None {
                    actions::pickup(ctx, t);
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
                    self.open_owner(ctx);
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

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        self.quads.clear();
        if let Some(Target::Furni(id)) = self.target
            && let Some(f) = state.furni.floor.get(&id)
        {
            let look = FurniLook { class: &f.class, state: f.visual.look().state, color: f.visual.look().color_id };
            self.images.preview(&mut state.assets, &boot.gamedata, look, [0.0, 0.0], &mut self.quads);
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

fn fit_image(window: &mut Window, height: i32) -> bool {
    let Some(container) = window.node_mut(IMAGE_CONTAINER) else { return false };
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
        for (i, sibling) in container.children.iter_mut().enumerate() {
            if i != at {
                sibling.follow_parent(0, delta);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFERS: Offers = Offers { purchase: 10, rent: 11, builders_club: 12, buyout: true, rent_buyout: true, available_for_builders_club: true };

    #[test]
    fn purchase_buttons_follow_the_rent_state() {
        let bought = PurchaseButtons::of(false, false, OFFERS, false, true);
        assert_eq!(bought, PurchaseButtons { place_more: false, catalog: true, rent: true, extend: false, buyout: false });
        let renting = PurchaseButtons::of(true, true, OFFERS, false, true);
        assert_eq!(renting, PurchaseButtons { place_more: false, catalog: false, rent: false, extend: true, buyout: true });
        let none = Offers { purchase: -1, rent: -1, builders_club: -1, buyout: false, rent_buyout: false, available_for_builders_club: false };
        assert!(!PurchaseButtons::of(false, false, none, true, true).any());
        assert!(PurchaseButtons::of(false, false, OFFERS, true, true).place_more);
        assert!(!PurchaseButtons::of(false, false, OFFERS, true, false).place_more);
    }

    #[test]
    fn builders_club_and_temporary_ids_have_their_own_owner() {
        assert_eq!(Owner::of(MAX_CLUB_FURNI_ID, 7), Owner::BuildersClub);
        assert_eq!(Owner::of(MIN_TEMP_FURNI_ID, 7), Owner::Temporary);
        assert_eq!(Owner::of(40, 0), Owner::None);
        assert_eq!(Owner::of(40, 7), Owner::User(7));
    }
}
