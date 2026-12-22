mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetRentableSpaceStatus, RentableSpaceCancelRent, RentableSpaceRent, RentableSpaceStatus};
use proto::wire::{Reader, WireResult};

use self::view::{Click, Offer, SpaceView, Tenancy, classify};
use super::actions;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_rentable_space";
const MODERATOR: i32 = 5;

#[derive(Default)]
pub struct RentableSpaces {
    furni_id: Option<i32>,
    view: Option<SpaceView>,
}

impl ModuleDef<Client> for RentableSpaces {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Renting of the spaces of a room")
        .deps(&["game_furni"])
        .packets(&["RentableSpaceStatus", "RentableSpaceRentOk", "RentableSpaceRentFailed"])
        .layer(95);
}

fn tenancy(state: &State, furni_id: i32) -> Tenancy {
    let moderator = state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR);
    if moderator || actions::is_owner(state, furni_id) { Tenancy::Cancellable } else { Tenancy::Fixed }
}

impl RentableSpaces {
    fn hide(&mut self) {
        *self = Self::default();
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "RentableSpaceStatus" => {
                let status = RentableSpaceStatus::parse(r)?;
                self.show(ctx.state, &status);
            }
            "RentableSpaceRentOk" => {
                if let Some(furni_id) = self.furni_id {
                    ctx.post(&GetRentableSpaceStatus(furni_id));
                }
            }
            _ => {
                let reason = r.int()?;
                if let Some(view) = self.view.as_mut() {
                    view.show_error(ctx.state, reason);
                }
            }
        }
        Ok(())
    }

    fn show(&mut self, state: &mut State, status: &RentableSpaceStatus) {
        let Some(furni_id) = self.furni_id else { return };
        if self.view.is_none() {
            self.view = SpaceView::open(state);
        }
        let Some(view) = self.view.as_mut() else { return };
        if status.rented {
            view.show_tenant(state, status, tenancy(state, furni_id));
        } else {
            view.show_offer(state, status.price, Offer::of(status, state.wallet.credits));
        }
    }
}

impl Module<Client> for RentableSpaces {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::RentableSpace } => {
                self.furni_id = Some(furni_id);
                ctx.post(&GetRentableSpaceStatus(furni_id));
                return;
            }
            Event::RoomEntered { .. } | Event::RoomLeft => return self.hide(),
            _ => {}
        }
        let (Some(view), Some(furni_id)) = (self.view.as_mut(), self.furni_id) else { return };
        let clicked = view.dialog.clicked(&ctx.state.ui, event);
        match clicked.and_then(|path| classify(&path)) {
            Some(Click::Close) => self.hide(),
            Some(Click::Rent) => ctx.post(&RentableSpaceRent(furni_id)),
            Some(Click::Cancel) => ctx.post(&RentableSpaceCancelRent(furni_id)),
            None => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if self.furni_id.is_some_and(|id| !ctx.state.furni.floor.contains_key(&id)) {
            self.hide();
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (self.view.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut view.dialog.window, &mut state.ui);
    }
}
