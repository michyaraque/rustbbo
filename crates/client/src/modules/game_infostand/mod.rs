mod furni;
mod pet_request;
mod user;
mod user_view;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RelationshipStatusInfo, parse_user_badges};
use proto::wire::Reader;
use ui::window::Window;

use self::furni::FurniStand;
use self::user::UserStand;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, Screen};

const DESKTOP: (i32, i32) = (1348, 641);
const CONTAINER: (i32, i32, i32, i32) = (1143, 331, 200, 300);
const BOTTOM_MARGIN: i32 = 47;
const RIGHT_GAP: i32 = DESKTOP.0 - (CONTAINER.0 + CONTAINER.2);
const BOTTOM_GAP: i32 = DESKTOP.1 - (CONTAINER.1 + CONTAINER.3) + BOTTOM_MARGIN;

fn place(window: &mut Window, screen: &Screen) {
    let b = window.root.rect;
    window.origin = (screen.width as i32 - RIGHT_GAP - b.w - b.x, screen.height as i32 - BOTTOM_GAP - b.h - b.y);
}

#[derive(Default)]
pub struct Infostand {
    furni: FurniStand,
    user: UserStand,
}

impl ModuleDef<Client> for Infostand {
    const MANIFEST: Manifest = Manifest::new("game_infostand")
        .describe("Furniture and user info stands")
        .deps(&["game_furni"])
        .packets(&["UserBadges", "RelationshipStatusInfo"])
        .layer(91);
}

impl Module<Client> for Infostand {
    fn packet(&mut self, _ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "UserBadges" => {
                if let Ok(badges) = parse_user_badges(r) {
                    self.user.badges(&badges);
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
        match event {
            Event::Selected(Some(t @ (Target::Furni(_) | Target::WallItem(_)))) => {
                self.user.close(ctx);
                self.furni.open(ctx, *t);
            }
            Event::Selected(Some(Target::Unit(index))) => {
                self.furni.close();
                if let Some(pet_id) = pet_request::pet_id(ctx, *index) {
                    pet_request::selected(ctx, pet_id);
                }
                if !self.user.open(ctx, *index) {
                    self.user.close(ctx);
                }
            }
            Event::Selected(None) | Event::RoomEntered { .. } => {
                self.furni.close();
                self.user.close(ctx);
            }
            Event::Submit { focus } if focus.owner == "game_infostand" => self.user.submit(ctx),
            &Event::Hover { x, y } => self.user.hover(x as i32, y as i32),
            &Event::Click { x, y } if self.user.is_open() => self.user.click(ctx, x as i32, y as i32),
            _ => {}
        }
        self.furni.event(ctx, event);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.furni.draw(ctx, frame);
        self.user.draw(ctx, frame);
    }
}
