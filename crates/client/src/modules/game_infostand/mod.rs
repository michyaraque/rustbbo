pub mod badge_glow;
mod badge_glows;
mod bot_view;
mod branding;
mod custom_variables;
mod furni;
mod furni_purchase;
mod music;
mod object_fields;
mod pet;
mod pet_request;
mod pet_view;
mod training;
mod user;
mod user_view;
mod worn_collectibles;
pub use self::user::is_blocked;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{PetCommands, PetInfo, RelationshipStatusInfo, parse_user_badges};
use proto::wire::Reader;
use ui::skin::Rect;
use ui::window::Window;

use self::furni::FurniStand;
use self::user::UserStand;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, Screen};
use crate::modules::game_pet::PetRequest;

const DESKTOP: (i32, i32) = (1348, 641);
const CONTAINER: (i32, i32, i32, i32) = (1143, 331, 200, 300);
const BOTTOM_MARGIN: i32 = 47;
const RIGHT_GAP: i32 = DESKTOP.0 - (CONTAINER.0 + CONTAINER.2);
const BOTTOM_GAP: i32 = DESKTOP.1 - (CONTAINER.1 + CONTAINER.3) + BOTTOM_MARGIN;

fn place(window: &mut Window, screen: &Screen) -> Rect {
    let b = window.root.rect;
    window.origin = (screen.width as i32 - RIGHT_GAP - b.w - b.x, screen.height as i32 - BOTTOM_GAP - b.h - b.y);
    window.bounds()
}

#[derive(Default)]
pub struct Infostand {
    furni: FurniStand,
    user: UserStand,
    pet: pet::PetStand,
}

impl ModuleDef<Client> for Infostand {
    const MANIFEST: Manifest = Manifest::new("game_infostand").views(views::VIEWS)
        .describe("Furniture and user info stands")
        .deps(&["game_furni"])
        .packets(&["UserBadges", "RelationshipStatusInfo", "PetInfo", "PetCommands"])
        .layer(91);
}

impl Infostand {
    fn close(&mut self, ctx: &mut Ctx) {
        if self.pet.is_open() {
            ctx.emit(Event::Pet(PetRequest::CancelRename));
        }
        self.furni.close();
        self.pet.close();
        self.user.close(ctx);
    }
}

impl Module<Client> for Infostand {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "PetCommands" => {
                if let Ok(commands) = PetCommands::parse(r) {
                    self.pet.commands(ctx, commands);
                }
            }
            "PetInfo" => {
                if let Ok(info) = PetInfo::parse(r)
                    && self.pet.info(ctx, info)
                {
                    self.furni.close();
                    self.user.close(ctx);
                }
            }
            "UserBadges" => {
                if let Ok(badges) = parse_user_badges(r) {
                    self.user.badges(ctx, &badges);
                }
            }
            "RelationshipStatusInfo" => {
                if let Ok(info) = RelationshipStatusInfo::parse(r) {
                    self.user.relationships(info);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.user.event(ctx, event);
        match event {
            Event::Selected(Some(t @ (Target::Furni(_) | Target::WallItem(_)))) => {
                self.user.close(ctx);
                self.pet.close();
                self.furni.open(ctx, *t);
            }
            Event::Selected(Some(Target::Unit(index))) if user::is_blocked(ctx.state, *index) => {}
            Event::Selected(Some(Target::Unit(index))) => {
                self.furni.close();
                match pet_request::pet_id(ctx, *index) {
                    Some(pet_id) => pet_request::selected(ctx, pet_id),
                    None => self.pet.close(),
                }
                if !self.user.open(ctx, *index) {
                    self.user.close(ctx);
                }
            }
            Event::Selected(None) => self.close(ctx),
            _ if event.ends_room() => {
                self.close(ctx);
                self.pet.stop_training();
            }
            Event::Submit { focus } if branding::is_field(focus) => self.furni.save_branding(ctx),
            Event::Submit { focus } if focus.owner == "game_infostand" => self.user.submit(ctx),
            &Event::Hover { x, y } => {
                self.user.hover(ctx, x as i32, y as i32);
                self.pet.hover(x as i32, y as i32);
            }
            &Event::Click { x, y } if self.pet.training_click(ctx, x as i32, y as i32) => {}
            &Event::Press { x, y } => {
                self.pet.press(ctx, x as i32, y as i32);
            }
            Event::Release { .. } => self.pet.release(),
            &Event::Pet(PetRequest::Renamed { pet_id }) => self.pet.renamed(ctx, pet_id),
            &Event::PetTraining { open } => self.pet.training(ctx, open),
            &Event::Click { x, y } if self.user.is_open() => self.user.click(ctx, x as i32, y as i32),
            &Event::Click { x, y } if self.pet.is_open() => self.pet.click(ctx, x as i32, y as i32),
            _ => {}
        }
        self.furni.event(ctx, event);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        ctx.state.hud.infostand = None;
        self.furni.draw(ctx, frame);
        self.user.draw(ctx, frame);
        self.pet.draw(ctx, frame);
        ctx.state.extensions.set_floor(ctx.state.hud.infostand.map(|stand| stand.y));
    }
}
