mod details;
mod image;
mod opening;

use assets::gamedata::{base_class, color_index};
use proto::messages::StuffValues;
use render::Quad;
use ui::window::Window;

use self::details::Pickup;
use self::image::{
    BLANK_IMAGE_HEIGHT, EXTERNAL_IMAGE, IMAGE, IMAGE_DIRECTION, IMAGE_SCALE, INITIAL_STATE, MAX_IMAGE_HEIGHT, MAX_IMAGE_WIDTH, fit_image,
    image_state,
};
use super::branding::{self, BrandingFields};
use super::custom_variables::{self, CustomVariables};
use super::furni_purchase::{Offers, Owner, ask_pickup, lost_on_pickup, open_owner, pickup_confirmed, place_more};
use super::music::{JukeboxSong, MusicFurni};
use super::place;
use crate::engine::pick::Target;
use crate::host::{ConfirmAction, Ctx, Event, Frame, State};
use crate::imaging::badge_display::shown_badge;
use crate::imaging::furni_image::{FurniImages, FurniLook, IconLook, Posed, Wrapped};
use crate::imaging::mannequin_image::{MannequinImages, Sources};
use crate::modules::game_furni::widget::FurniWidget;
use crate::modules::game_furni::{PhotoIcon, actions};
use crate::session::rent::{RentOrder, RentRequest, RentedItem};
use crate::windows::WindowPainter;
use crate::wired::access::inspect_furni_link;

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
const ELEMENTS: &str = "infostand_element_list";
const IMAGE_CONTAINER: &str = "image_container";
const USE_BUTTON: &str = "infostand.use.button.enabled";
const PLACE_MORE: &str = "infostand.place_more.enabled";
const PURCHASE: [&str; 5] = ["bc_place_button", "catalog_button", "rent_button", "extend_button", "buyout_button"];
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
    variables: Option<CustomVariables>,
}

impl FurniStand {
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
            ("use", target) => ctx.emit(Event::UseObject { target, from: actions::UseFrom::Menu }),
            ("rotate", Target::Furni(id)) => actions::rotate(ctx, id),
            ("move", t) => actions::start_move(ctx, t),
            ("save_branding_configuration", _) => self.save_branding(ctx),
            ("set_values", _) => {
                if let Some(variables) = &self.variables {
                    variables.save(ctx);
                }
            }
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
                let Some(window) = &self.window else { return };
                if window.lets_clicks_through && !ctx.state.over_ui(x, y) {
                    return;
                }
                let Some(path) = window.hit(x as i32, y as i32) else { return };
                if path.iter().any(|p| p == OWNER_REGION) {
                    open_owner(ctx, self.offers, self.kind);
                    return;
                }
                if self.branding.as_ref().is_some_and(|branding| branding.click(ctx, &path))
                    || self.variables.as_ref().is_some_and(|variables| variables.click(ctx, &path))
                {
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
            _ if state.focus.as_ref().is_some_and(branding::is_field) => state.focus = None,
            _ => {}
        }
        match (self.variables.as_mut(), self.window.as_mut()) {
            (Some(variables), Some(window)) => variables.follow(state.focus.as_ref(), window),
            _ if state.focus.as_ref().is_some_and(custom_variables::is_field) => state.focus = None,
            _ => {}
        }
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        self.quads.clear();
        let (look, values, guild, badge) = match self.target {
            Some(Target::Furni(id)) => match state.furni.floor.get(&id) {
                Some(f) => {
                    let guild = f.visual.guild();
                    let badge =
                        guild.and_then(|guild| crate::imaging::group_badge::image_for(&state.assets, &state.social, &guild.badge, false));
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
                        None => badge.or_else(|| shown_badge(&mut state.assets, &boot.content.ui, &f.class, &f.object.data.values)),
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
                Some(f) => (Some(FurniLook { class: &f.class, state: INITIAL_STATE, color: color_index(&f.class) }), None, None, None),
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
                None => {
                    let furni = Posed { look, direction: IMAGE_DIRECTION, values, badge };
                    self.images.posed(&mut state.assets, &boot.gamedata, furni, [0.0, 0.0], &mut self.quads);
                }
            }
            let oversized = self.images.preview_size().is_some_and(|(w, h)| w > MAX_IMAGE_WIDTH || h > MAX_IMAGE_HEIGHT);
            if self.quads.is_empty() || oversized || photo {
                self.quads.clear();
                let furni = IconLook { class: look.class, color: look.color, guild: guild.as_ref(), wrapping: gift };
                self.images.icon_of(&mut state.assets, &boot.gamedata, furni, [0.0, 0.0], &mut self.quads);
            }
            let height =
                if self.quads.is_empty() { BLANK_IMAGE_HEIGHT } else { self.images.preview_size().map_or(BLANK_IMAGE_HEIGHT, |s| s.1) };
            if fit_image(window, height) {
                window.arrange();
                Self::fit(window);
                window.arrange();
            }
        }
        state.hud.infostand = Some(place(window, &state.screen));
        window.lets_clicks_through = state.placing.is_some();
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
