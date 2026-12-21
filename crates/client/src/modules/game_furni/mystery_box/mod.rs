mod colors;
mod reward;
mod tracker;
mod views;
mod waiting;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GotMysteryBoxPrize, MysteryBoxKeys, MysteryBoxWaitingCanceled};
use proto::wire::{Reader, WireResult};
use render::Quad;
use ui::window::Window;

use self::tracker::{Click, Tracker};
use self::waiting::Role;
use super::actions;
use super::picture::{Picture, PicturePainter};
use super::widget::FurniWidget;
use crate::engine::browser;
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::imaging::image_box;
use crate::windows::{WindowPainter, modal};

const NAME: &str = "game_furni_mystery_box";
const TRACKER_ACTIVE: &str = "mysterybox.tracker.active";
const NO_OWNER: i32 = -1;

enum Dialog {
    Waiting(Window),
    Reward { window: Window, picture: Picture },
}

#[derive(Default)]
pub struct MysteryBoxes {
    keys: MysteryBoxKeys,
    opening: Option<i32>,
    dialog: Option<Dialog>,
    tracker: Option<Tracker>,
    painter: PicturePainter,
    image: Vec<Quad>,
    drawn_epoch: Option<u64>,
}

impl ModuleDef<Client> for MysteryBoxes {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Opening mystery boxes with a matching key and the box and key tracker")
        .deps(&["game_furni"])
        .packets(&["ShowMysteryBoxWait", "CancelMysteryBoxWait", "GotMysteryBoxPrize", "MysteryBoxKeys"])
        .layer(97);
}

fn owner_of(state: &State, furni_id: i32) -> Option<i32> {
    state.furni.floor.get(&furni_id).map(|furni| furni.object.owner_id)
}

impl Dialog {
    fn window(&self) -> &Window {
        match self {
            Self::Waiting(window) | Self::Reward { window, .. } => window,
        }
    }

    fn window_mut(&mut self) -> &mut Window {
        match self {
            Self::Waiting(window) | Self::Reward { window, .. } => window,
        }
    }
}

impl MysteryBoxes {
    fn start(&mut self, ctx: &mut Ctx, furni_id: i32) {
        self.opening = Some(furni_id);
        ctx.send("UseFurniture", |w| {
            w.int(furni_id).int(0);
        });
    }

    fn show(&mut self, state: &mut State, mut dialog: Dialog) {
        let Some(boot) = state.boot.as_ref() else { return };
        crate::windows::autosize(dialog.window_mut(), &boot.content.ui, &mut state.text);
        state.ui.activate(dialog.window().id());
        self.drawn_epoch = None;
        self.image.clear();
        self.dialog = Some(dialog);
    }

    fn show_waiting(&mut self, state: &mut State) {
        let Some(boot) = state.boot.clone() else { return };
        let role = if self.opening.is_some_and(|id| actions::is_owner(state, id)) { Role::BoxOwner } else { Role::KeyHolder };
        let window = waiting::build(&boot.content.ui.mystery_box.waiting.root, &boot.gamedata.texts, role, &self.keys);
        self.show(state, Dialog::Waiting(window));
    }

    fn show_reward(&mut self, state: &mut State, prize: &GotMysteryBoxPrize) {
        let Some(boot) = state.boot.clone() else { return };
        let picture = reward::picture(prize, &boot.gamedata.furnidata);
        let window = reward::build(&boot.content.ui.mystery_box.reward.root);
        self.show(state, Dialog::Reward { window, picture });
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "ShowMysteryBoxWait" => self.show_waiting(ctx.state),
            "CancelMysteryBoxWait" => self.dialog = None,
            "GotMysteryBoxPrize" => self.show_reward(ctx.state, &GotMysteryBoxPrize::parse(r)?),
            "MysteryBoxKeys" => {
                self.keys = MysteryBoxKeys::parse(r)?;
                self.refresh_tracker(ctx.state);
            }
            _ => {}
        }
        Ok(())
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(dialog) = self.dialog.as_ref() {
            let window = dialog.window();
            let Some(path) = window.accepts(&ctx.state.ui, x, y).then(|| window.hit(x, y)).flatten() else { return };
            match dialog {
                Dialog::Waiting(_) if waiting::cancels(&path) => {
                    self.dialog = None;
                    if let Some(id) = self.opening {
                        ctx.post(&MysteryBoxWaitingCanceled { owner_id: owner_of(ctx.state, id).unwrap_or(NO_OWNER) });
                    }
                }
                Dialog::Reward { .. } if reward::closes(&path) => self.dialog = None,
                _ => {}
            }
            return;
        }
        let Some(tracker) = self.tracker.as_mut().filter(|tracker| tracker.window.accepts(&ctx.state.ui, x, y)) else { return };
        let Some(click) = tracker.window.hit(x, y).and_then(|path| tracker::classify(&path)) else { return };
        tracker.resize(click);
        if click == Click::Faq
            && let Some(url) = ctx.state.boot.as_ref().and_then(|boot| tracker::faq_url(&boot.gamedata.variables))
        {
            browser::open(&url);
        }
        self.refresh_tracker(ctx.state);
    }

    fn attach_tracker(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref().filter(|boot| boot.gamedata.variables.boolean(TRACKER_ACTIVE)) else { return };
        let mut tracker = Tracker::new(&boot.content.ui.mystery_box.tracker.root, &boot.gamedata.variables);
        crate::windows::autosize(&mut tracker.window, &boot.content.ui, &mut state.text);
        self.tracker = Some(tracker);
        self.refresh_tracker(state);
    }

    fn refresh_tracker(&mut self, state: &mut State) {
        let (Some(tracker), Some(boot)) = (self.tracker.as_mut(), state.boot.as_ref()) else { return };
        tracker.refresh(&boot.gamedata.texts, &self.keys);
        state.extensions.attach(Extension::MysteryBox, tracker.window.root.rect.h);
    }

    fn leave_room(&mut self, state: &mut State) {
        self.dialog = None;
        self.opening = None;
        self.tracker = None;
        state.extensions.detach(Extension::MysteryBox);
    }

    fn draw_reward(&mut self, state: &mut State) {
        let Some(Dialog::Reward { window, picture }) = self.dialog.as_mut() else { return };
        let epoch = state.assets.epoch();
        if self.drawn_epoch == Some(epoch) {
            return;
        }
        let complete = self.painter.paint(state, picture, (0, 0), &mut self.image);
        self.drawn_epoch = complete.then_some(epoch);
        let Some([left, top, right, bottom]) = image_box::extent(&self.image) else { return };
        let size = ((right - left) as i32, (bottom - top) as i32);
        image_box::centre(&mut self.image, size);
        reward::fit_image(window, size);
    }

    fn draw_tracker(&mut self, state: &mut State, frame: &mut Frame) {
        let (Some(tracker), Some(boot)) = (self.tracker.as_mut(), state.boot.as_ref()) else { return };
        let Some(top) = state.extensions.top(Extension::MysteryBox) else { return };
        tracker.window.origin = (Extensions::left(state.screen.width), top);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut tracker.window, &mut state.ui);
    }
}

impl Module<Client> for MysteryBoxes {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::MysteryBox } => self.start(ctx, furni_id),
            Event::RoomEntered { .. } => {
                self.leave_room(ctx.state);
                self.attach_tracker(ctx.state);
            }
            Event::RoomLeft => self.leave_room(ctx.state),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.window_mut().hover(x, y, false);
                }
                if let Some(tracker) = self.tracker.as_mut() {
                    tracker.window.hover(x, y, false);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        self.draw_tracker(state, frame);
        self.draw_reward(state);
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), state.boot.as_ref()) else { return };
        let window = dialog.window_mut();
        modal::fit(window, state.screen.size());
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[(reward::IMAGE, &self.image)])
            .window(window, &mut state.ui);
    }
}
