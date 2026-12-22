mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::SetRoomBackgroundColorData;
use render::Quad;

use self::view::{Click, HEX_FIELD, Tone, TonerView};
use super::actions;
use super::dialog::Dialog;
use super::field::{Field, FieldChange};
use super::hex_color;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_background_color";

struct Open {
    furni_id: i32,
    view: TonerView,
    hex: Field,
}

#[derive(Default)]
pub struct BackgroundColor {
    open: Option<Open>,
}

impl ModuleDef<Client> for BackgroundColor {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Background toner window with its hue, saturation and lightness")
        .deps(&["game_furni"])
        .layer(91);
}

fn tone_of(state: &State, furni_id: i32) -> Option<Tone> {
    let values = &state.furni.floor.get(&furni_id)?.object.data.values;
    Some(Tone([1, 2, 3].map(|index| values.int(index).unwrap_or(0).max(0))))
}

impl Open {
    fn show_color(&mut self, state: &mut State) {
        self.hex.set(&mut self.view.dialog.window, state, hex_color::format(self.view.tone.color()));
        self.view.enable_apply(true);
    }

    fn click(&self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Apply if hex_color::parse(self.hex.text()).is_some() => {
                let [hue, saturation, lightness] = self.view.tone.0;
                ctx.post(&SetRoomBackgroundColorData { furni_id: self.furni_id, hue, saturation, lightness });
            }
            Click::OnOff => ctx.send("UseFurniture", |w| {
                w.int(self.furni_id).int(0);
            }),
            Click::Hex => self.hex.focus(ctx.state),
            Click::Apply | Click::Close => {}
        }
    }

    fn slide(&mut self, state: &mut State, event: &Event) -> bool {
        match *event {
            Event::Press { x, y } => self.view.dialog.window.accepts(&state.ui, x as i32, y as i32) && self.view.grab(x as i32, y as i32),
            Event::Hover { x, .. } if self.view.is_sliding() => {
                if self.view.drag(x as i32) {
                    self.show_color(state);
                }
                true
            }
            Event::Click { .. } => self.view.is_sliding(),
            Event::Release { .. } => {
                self.view.release();
                false
            }
            _ => false,
        }
    }
}

impl BackgroundColor {
    fn show(&mut self, ctx: &mut Ctx, furni_id: i32) {
        if !actions::controls_room(ctx.state) {
            return;
        }
        let (Some(boot), Some(tone)) = (ctx.state.boot.clone(), tone_of(ctx.state, furni_id)) else { return };
        match self.open.as_mut() {
            Some(open) => {
                open.furni_id = furni_id;
                open.view.show(tone);
            }
            None => {
                let window = view::build(&boot.content.ui.furni_dialogs.background_color, &boot.gamedata.texts);
                let view = TonerView::new(Dialog::centered(window, ctx.state), tone);
                self.open = Some(Open { furni_id, view, hex: Field::new(NAME, HEX_FIELD) });
            }
        }
        if let Some(open) = self.open.as_mut() {
            open.show_color(ctx.state);
        }
    }

    fn hide(&mut self, state: &mut State) {
        if let Some(open) = self.open.take() {
            open.hex.leave(state);
        }
    }
}

impl Module<Client> for BackgroundColor {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::BackgroundColor } => self.show(ctx, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => self.hide(ctx.state),
            _ => {
                let Some(open) = self.open.as_mut() else { return };
                if open.slide(ctx.state, event) {
                    return;
                }
                match open.view.dialog.clicked(&ctx.state.ui, event).and_then(|path| view::classify(&path)) {
                    Some(Click::Close) => self.hide(ctx.state),
                    Some(click) => open.click(ctx, click),
                    None => {}
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(open) = self.open.as_mut() else { return };
        if open.hex.sync(&mut open.view.dialog.window, ctx.state) != FieldChange::Edited {
            return;
        }
        let color = hex_color::parse(open.hex.text());
        if let Some(color) = color {
            open.view.show(Tone::of_color(color));
        }
        open.view.enable_apply(color.is_some());
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(open), Some(boot)) = (self.open.as_mut(), state.boot.as_ref()) else { return };
        let window = &mut open.view.dialog.window;
        let area = window.rect_of(view::PREVIEW).unwrap_or_default();
        let fill =
            [Quad::sprite(state.screen.white, 0.0, 0.0, false).scaled(area.w as f32, area.h as f32).tint(open.view.tone.color(), 255)];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[(view::PREVIEW, &fill)])
            .window(window, &mut state.ui);
    }
}
