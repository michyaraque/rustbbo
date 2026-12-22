mod confirm;
mod engraving;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{FriendFurniConfirmLock, FriendFurniStartConfirmation};
use proto::wire::{Reader, WireResult};

use self::confirm::{Answer, Confirm};
use self::engraving::Engraving;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;

const NAME: &str = "game_furni_friend_furni";

#[derive(Default)]
pub struct FriendFurni {
    confirm: Option<Confirm>,
    engraving: Option<Engraving>,
}

impl ModuleDef<Client> for FriendFurni {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Locking of the friendship furni and the engraving of the locked ones")
        .deps(&["game_furni"])
        .packets(&["FriendFurniStartConfirmation", "FriendFurniOtherLockConfirmed", "FriendFurniCancelLock"])
        .layer(96);
}

fn answer(ctx: &mut Ctx, confirm: &Confirm, answer: Answer) {
    ctx.post(&FriendFurniConfirmLock { furni_id: confirm.furni_id, confirmed: answer == Answer::Confirm });
}

impl FriendFurni {
    fn start(&mut self, ctx: &mut Ctx, start: FriendFurniStartConfirmation) {
        if let Some(replaced) = self.confirm.take() {
            answer(ctx, &replaced, Answer::Refuse);
        }
        self.confirm = Confirm::open(ctx.state, start.furni_id, start.side);
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        if name == "FriendFurniStartConfirmation" {
            let start = FriendFurniStartConfirmation::parse(r)?;
            self.start(ctx, start);
            return Ok(());
        }
        let furni_id = r.int()?;
        let Some(confirm) = self.confirm.as_mut().filter(|confirm| confirm.furni_id == furni_id) else { return Ok(()) };
        if name == "FriendFurniOtherLockConfirmed" {
            confirm.friend_confirmed();
        } else {
            self.confirm = None;
        }
        Ok(())
    }
}

impl Module<Client> for FriendFurni {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::Engraving } => self.engraving = Engraving::open(ctx.state, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => *self = Self::default(),
            _ => {}
        }
        let clicked = self.confirm.as_mut().and_then(|confirm| confirm.dialog.clicked(&ctx.state.ui, event));
        if let Some(decision) = clicked.and_then(|path| confirm::classify(&path))
            && let Some(confirm) = self.confirm.take()
        {
            answer(ctx, &confirm, decision);
        }
        let clicked = self.engraving.as_mut().and_then(|engraving| engraving.dialog.clicked(&ctx.state.ui, event));
        if clicked.is_some_and(|path| named(&path, "header_button_close")) {
            self.engraving = None;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if let Some(engraving) = self.engraving.as_mut() {
            engraving.paint(state);
        }
        let Some(boot) = state.boot.as_ref() else { return };
        if let Some(engraving) = self.engraving.as_mut() {
            let (window, portraits) = engraving.parts();
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&portraits)
                .window(window, &mut state.ui);
        }
        if let Some(confirm) = self.confirm.as_mut() {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut confirm.dialog.window, &mut state.ui);
        }
    }
}
