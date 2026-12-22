mod target;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GuestRoom, parse_guest_room_result};
use proto::wire::Reader;

use self::target::{Destination, forum_link_of, leading_number, link_of};
use super::actions::{logic_of, model_of};
use super::widget::FurniWidget;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, State};

const NAME: &str = "game_furni_links";
const INTERNAL_LINK_LOGIC: &str = "furniture_internal_link";
const EDITABLE_LINK_LOGIC: &str = "furniture_editable_internal_link";
const TITLE: &str = "${room.link.confirmation.title}";
const MESSAGE: &str = "room.link.confirmation.message";
const RESTING_STATE: i32 = 0;
const USED_STATE: i32 = 1;
const USED_MS: f64 = 2500.0;

struct Journey {
    link: String,
    room_id: Option<i32>,
}

#[derive(Default)]
pub struct FurniLinks {
    journey: Option<Journey>,
    resting: Vec<(f64, i32)>,
}

impl ModuleDef<Client> for FurniLinks {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .describe("Furni that lead to another room or open a link of the client")
        .deps(&["game_furni"])
        .packets(&["GetGuestRoomResult"]);
}

fn show_state(state: &mut State, furni_id: i32, index: i32) {
    if let Some(furni) = state.furni.floor.get_mut(&furni_id) {
        furni.visual.show_state(index);
    }
}

pub fn calm(state: &mut State, furni_id: i32) {
    let calms = match logic_of(state, furni_id) {
        Some(EDITABLE_LINK_LOGIC) => true,
        Some(INTERNAL_LINK_LOGIC) => {
            model_of(state, furni_id).and_then(|model| model.action.as_ref()).is_some_and(|action| action.starts_shown)
        }
        _ => false,
    };
    if calms {
        show_state(state, furni_id, RESTING_STATE);
    }
}

fn question(state: &State, room: &GuestRoom) -> String {
    let text = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(MESSAGE)).unwrap_or_else(|| MESSAGE.into());
    text.replacen("%%room_name%%", &room.name, 1).replacen("%%room_owner%%", &room.owner_name, 1)
}

fn travel(ctx: &mut Ctx, link: &str) {
    match Destination::of(link) {
        Destination::Room(room_id) => ctx.send("GetGuestRoom", |w| {
            w.int(room_id).int(0).int(1);
        }),
        Destination::Named(name) => ctx.send("ForwardToSomeRoom", |w| {
            w.str(&name);
        }),
    }
}

impl FurniLinks {
    fn ask(&mut self, ctx: &mut Ctx, furni_id: i32) {
        show_state(ctx.state, furni_id, USED_STATE);
        self.resting.push((ctx.time() * 1000.0 + USED_MS, furni_id));
        let Some(link) = link_of(ctx.state, furni_id) else { return };
        self.forget(ctx);
        let room_id = leading_number(&link);
        if let Some(room_id) = room_id {
            ctx.send("GetGuestRoom", |w| {
                w.int(room_id).int(0).int(0);
            });
        }
        self.journey = Some(Journey { link, room_id });
    }

    fn forget(&mut self, ctx: &mut Ctx) {
        if self.journey.take().is_some() {
            ctx.emit(Event::ConfirmWithdrawn(ConfirmAction::FollowRoomLink));
        }
    }
}

impl Module<Client> for FurniLinks {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let Some(journey) = self.journey.as_mut().filter(|journey| journey.room_id.is_some()) else { return };
        match parse_guest_room_result(r) {
            Ok(result) if Some(result.room.id) == journey.room_id => {
                journey.room_id = None;
                let summary = question(ctx.state, &result.room);
                ctx.emit(Event::Alert(Alert { kind: AlertKind::ConfirmThen(ConfirmAction::FollowRoomLink), title: TITLE.into(), summary }));
            }
            Ok(_) => {}
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::RoomLink } => self.ask(ctx, furni_id),
            Event::FurniWidget { furni_id, widget: FurniWidget::InternalLink } => {
                if let Some(link) = link_of(ctx.state, furni_id) {
                    ctx.emit(Event::ClientLink(link));
                }
            }
            Event::FurniWidget { furni_id, widget: FurniWidget::GroupForum } => {
                if let Some(link) = link_of(ctx.state, furni_id).or_else(|| forum_link_of(ctx.state, furni_id)) {
                    ctx.emit(Event::ClientLink(link));
                }
            }
            Event::Confirmed(ConfirmAction::FollowRoomLink) => {
                if let Some(journey) = self.journey.take() {
                    travel(ctx, &journey.link);
                }
            }
            Event::Dismissed(ConfirmAction::FollowRoomLink) => self.journey = None,
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.forget(ctx);
                self.resting.clear();
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        self.resting.retain(|&(due, furni_id)| {
            if due <= now {
                show_state(ctx.state, furni_id, RESTING_STATE);
            }
            due > now
        });
    }
}
