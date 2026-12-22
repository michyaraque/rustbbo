mod sending;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ABOVE_STACK, AdjacentHeight, SetAdjacentCustomStackingHeight, SetCustomStackingHeight};

use self::sending::Sending;
use self::view::{Click, INPUT, StackHeightView, Steps, Tile};
use super::actions;
use super::dialog::Dialog;
use super::field::{Field, FieldChange};
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_stack_height";
const WALK_TILE_CLASS: &str = "tile_walkmagic";
const SEVERAL_MAY_WALK: i32 = 1;
const MAX_HEIGHT: f64 = 80.0;

struct Open {
    furni_id: i32,
    view: StackHeightView,
    field: Field,
    edited: bool,
    known_height: f64,
    sending: Sending,
}

#[derive(Default)]
pub struct StackHeight {
    open: Option<Open>,
}

impl ModuleDef<Client> for StackHeight {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Height window of the stacking and walking helper tiles")
        .deps(&["game_furni"])
        .layer(93);
}

fn may_change(state: &State, furni_id: i32) -> bool {
    actions::controls_room(state) || actions::is_owner(state, furni_id)
}

fn height_of(state: &State, furni_id: i32) -> Option<f64> {
    state.furni.floor.get(&furni_id).map(|furni| furni.motion.position().z)
}

impl Open {
    fn is_shown(&self) -> bool {
        self.view.dialog.window.visible
    }

    fn write(&mut self, state: &mut State, text: String) {
        self.edited = false;
        self.field.set(&mut self.view.dialog.window, state, text);
    }

    fn set_height(&mut self, state: &mut State, height: f64) {
        self.write(state, height.to_string());
        self.view.follow(self.field.text());
    }

    fn send(&mut self, ctx: &mut Ctx, multi_walk: Option<bool>) {
        let centimeters = view::centimeters(self.field.text());
        ctx.post(&SetCustomStackingHeight { furni_id: self.furni_id, centimeters, multi_walk });
    }

    fn send_slider(&mut self, ctx: &mut Ctx, steps: Steps) {
        self.write(ctx.state, self.view.height(steps));
        self.send(ctx, None);
        self.sending.sent(ctx.time() * 1000.0);
    }

    fn step(&mut self, ctx: &mut Ctx, adjacent: AdjacentHeight) {
        ctx.post(&SetAdjacentCustomStackingHeight { furni_id: self.furni_id, adjacent });
    }

    fn click(&mut self, ctx: &mut Ctx, click: Click, x: i32) {
        if let Click::Floor | Click::AboveStack | Click::MoveDown | Click::MoveUp = click {
            self.sending.cancel();
            self.edited = false;
        }
        match click {
            Click::Floor => {
                self.set_height(ctx.state, 0.0);
                self.send(ctx, None);
            }
            Click::AboveStack => ctx.post(&SetCustomStackingHeight { furni_id: self.furni_id, centimeters: ABOVE_STACK, multi_walk: None }),
            Click::MoveDown => self.step(ctx, AdjacentHeight::Lower),
            Click::MoveUp => self.step(ctx, AdjacentHeight::Higher),
            Click::Track => {
                self.view.jump(x);
                self.send_slider(ctx, Steps::Centimeters);
            }
            Click::MultiWalk => {
                self.view.set_several_walk(!self.view.several_walk);
                self.send(ctx, Some(self.view.several_walk));
            }
            Click::Input => self.field.focus(ctx.state),
            Click::Handle | Click::Close => {}
        }
    }

    fn slide(&mut self, ctx: &mut Ctx, event: &Event) -> bool {
        let (slider, window) = (&mut self.view.slider, &mut self.view.dialog.window);
        match *event {
            Event::Press { x, y } => {
                let grabbed = window.accepts(&ctx.state.ui, x as i32, y as i32) && slider.grab(window, x as i32, y as i32);
                if grabbed {
                    self.edited = false;
                    self.sending.begin();
                }
                grabbed
            }
            Event::Hover { x, .. } if slider.is_grabbed() => {
                if slider.drag(window, x as i32) {
                    self.write(ctx.state, self.view.height(Steps::Centimeters));
                    self.sending.moved();
                }
                true
            }
            Event::Click { .. } => slider.is_grabbed(),
            Event::Release { .. } => {
                if slider.release() {
                    self.sending.end();
                }
                false
            }
            _ => false,
        }
    }

    fn follow_furni(&mut self, state: &mut State) {
        let Some(height) = height_of(state, self.furni_id) else {
            self.view.dialog.window.visible = false;
            self.sending.cancel();
            self.field.leave(state);
            return;
        };
        if height == self.known_height || !may_change(state, self.furni_id) {
            return;
        }
        self.known_height = height;
        if self.sending.is_idle() && !self.edited {
            self.set_height(state, height);
        }
    }
}

impl StackHeight {
    fn show(&mut self, ctx: &mut Ctx, furni_id: i32) {
        if !may_change(ctx.state, furni_id) {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(furni) = ctx.state.furni.floor.get(&furni_id) else { return };
        let several = furni.object.extra == SEVERAL_MAY_WALK;
        let tile = if furni.class.starts_with(WALK_TILE_CLASS) { Tile::Walk { several } } else { Tile::Stack };
        let height = furni.motion.position().z;
        let open = self.open.get_or_insert_with(|| {
            let window = view::build(&boot.content.ui.furni_dialogs.stack_height);
            Open {
                furni_id,
                view: StackHeightView::new(Dialog::centered(window, ctx.state)),
                field: Field::new(NAME, INPUT),
                edited: false,
                known_height: height,
                sending: Sending::default(),
            }
        });
        open.furni_id = furni_id;
        open.sending = Sending::default();
        open.known_height = height;
        open.view.show_tile(&boot.gamedata.texts, tile);
        open.view.dialog.fit(ctx.state);
        open.set_height(ctx.state, height.min(MAX_HEIGHT));
    }

    fn hide(&mut self, state: &mut State) {
        if let Some(open) = self.open.take() {
            open.field.leave(state);
        }
    }
}

impl Module<Client> for StackHeight {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            &Event::FurniWidget { furni_id, widget: FurniWidget::StackHeight } => return self.show(ctx, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => return self.hide(ctx.state),
            _ => {}
        }
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        match *event {
            Event::Submit { ref focus } if focus.is(NAME, INPUT) => {
                open.write(ctx.state, focus.text.clone());
                open.sending.cancel();
                open.view.follow(open.field.text());
                open.send(ctx, None);
            }
            Event::DoubleClick { x, y } => {
                let window = &open.view.dialog.window;
                let path = window.accepts(&ctx.state.ui, x as i32, y as i32).then(|| window.hit(x as i32, y as i32)).flatten();
                if path.and_then(|path| view::classify(&path)) == Some(Click::Handle) {
                    open.send_slider(ctx, Steps::Meters);
                }
            }
            _ if open.slide(ctx, event) => {}
            _ => {
                let click = open.view.dialog.clicked(&ctx.state.ui, event).and_then(|path| view::classify(&path));
                match (click, event) {
                    (Some(Click::Close), _) => self.hide(ctx.state),
                    (Some(click), &Event::Click { x, .. }) => open.click(ctx, click, x as i32),
                    _ => {}
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        match open.field.sync(&mut open.view.dialog.window, ctx.state) {
            FieldChange::Edited => open.edited = true,
            FieldChange::Left if open.edited => open.set_height(ctx.state, open.known_height),
            FieldChange::Left | FieldChange::None => {}
        }
        open.follow_furni(ctx.state);
        if open.sending.take_due(ctx.time() * 1000.0) {
            open.send(ctx, None);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(open), Some(boot)) = (self.open.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut open.view.dialog.window, &mut state.ui);
    }
}
