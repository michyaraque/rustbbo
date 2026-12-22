mod presets;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RoomDimmerChangeState, RoomDimmerGetPresets, RoomDimmerPresets};
use proto::wire::Reader;

use self::presets::{Presets, Save};
use self::view::{Click, DimmerView, HEX_FIELD, Status};
use super::actions;
use super::dialog::Dialog;
use super::field::{Field, FieldChange};
use super::hex_color;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::scene::room_tint::DimmerEvent;
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_dimmer";
const OPENING_PLACE: (i32, i32) = (100, 100);

struct Open {
    presets: Presets,
    view: DimmerView,
    hex: Field,
}

#[derive(Default)]
pub struct Dimmer {
    open: Option<Open>,
}

impl ModuleDef<Client> for Dimmer {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Room dimmer window with its three presets")
        .deps(&["game_furni", "game_room_color"])
        .packets(&["RoomDimmerPresets"])
        .layer(90);
}

impl Open {
    fn select(&mut self, ctx: &mut Ctx, tab: usize) {
        if let Some(setting) = self.presets.select(tab) {
            self.view.show(tab, setting);
            self.hex.set(&mut self.view.dialog.window, ctx.state, hex_color::format(setting.color));
            self.preview(ctx);
        }
        self.refresh(ctx.state);
    }

    fn preview(&self, ctx: &mut Ctx) {
        if self.presets.is_on {
            ctx.emit(Event::Dimmer(DimmerEvent::Preview(self.view.tint())));
        }
    }

    fn refresh(&mut self, state: &mut State) {
        self.view.refresh(Status { on: self.presets.is_on, hex_is_valid: hex_color::parse(self.hex.text()).is_some() });
        self.view.dialog.fit(state);
    }

    fn save(&mut self, ctx: &mut Ctx, save: Save) {
        if let Some(message) = self.presets.store(self.view.setting, save)
            && actions::controls_room(ctx.state)
        {
            ctx.post(&message);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close => {}
            Click::Tab(tab) if tab == self.presets.selected() => {}
            Click::Tab(tab) => {
                self.save(ctx, Save::Keep);
                self.select(ctx, tab);
            }
            Click::Color(color) => {
                self.view.mark_color(color);
                self.hex.set(&mut self.view.dialog.window, ctx.state, hex_color::format(color));
                self.refresh(ctx.state);
                self.preview(ctx);
            }
            Click::Type => {
                self.view.toggle_effect();
                self.preview(ctx);
            }
            Click::Lighting => {
                self.view.toggle_lighting();
                self.preview(ctx);
            }
            Click::Apply => {
                if hex_color::parse(self.hex.text()).is_some() {
                    self.save(ctx, Save::Apply);
                }
            }
            Click::OnOff => {
                if actions::controls_room(ctx.state) {
                    ctx.post(&RoomDimmerChangeState(self.presets.item_id));
                }
            }
            Click::Hex => self.hex.focus(ctx.state),
        }
    }

    fn slide(&mut self, ctx: &mut Ctx, event: &Event) -> bool {
        let (slider, window) = (&mut self.view.slider, &mut self.view.dialog.window);
        match *event {
            Event::Press { x, y } => window.accepts(&ctx.state.ui, x as i32, y as i32) && slider.grab(window, x as i32, y as i32),
            Event::Hover { x, .. } if slider.is_grabbed() => {
                slider.drag(window, x as i32);
                true
            }
            Event::Click { .. } => slider.is_grabbed(),
            Event::Release { .. } => {
                if slider.release() {
                    self.view.take_brightness();
                    self.preview(ctx);
                }
                false
            }
            _ => false,
        }
    }
}

impl Dimmer {
    fn show(&mut self, ctx: &mut Ctx, message: RoomDimmerPresets) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let presets = Presets::new(message);
        let tab = presets.selected();
        match self.open.as_mut() {
            Some(open) => open.presets = presets,
            None => {
                let texts = &boot.gamedata.texts;
                let mut window = view::build(&boot.content.ui.furni_dialogs.dimmer, texts);
                window.origin = OPENING_PLACE;
                let view = DimmerView::new(Dialog::open(window, ctx.state), texts);
                self.open = Some(Open { presets, view, hex: Field::new(NAME, HEX_FIELD) });
            }
        }
        if let Some(open) = self.open.as_mut() {
            open.select(ctx, tab);
        }
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        if let Some(open) = self.open.take() {
            open.hex.leave(ctx.state);
            ctx.emit(Event::Dimmer(DimmerEvent::EndPreview));
        }
    }

    fn dimmer_changed(&mut self, ctx: &mut Ctx, change: DimmerEvent) {
        let Some(open) = self.open.as_mut() else { return };
        match change {
            DimmerEvent::Switched { item_id, on } if item_id == open.presets.item_id => {
                open.presets.is_on = on;
                open.refresh(ctx.state);
            }
            DimmerEvent::Removed { item_id } if item_id == open.presets.item_id => self.hide(ctx),
            _ => {}
        }
    }
}

impl Module<Client> for Dimmer {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match RoomDimmerPresets::parse(r) {
            Ok(message) => self.show(ctx, message),
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::Dimmer } => {
                if actions::controls_room(ctx.state) {
                    ctx.post(&RoomDimmerGetPresets(furni_id));
                }
            }
            Event::Dimmer(change) => self.dimmer_changed(ctx, change),
            Event::RoomEntered { .. } | Event::RoomLeft => self.hide(ctx),
            _ => {
                let Some(open) = self.open.as_mut() else { return };
                if open.slide(ctx, event) {
                    return;
                }
                match open.view.dialog.clicked(&ctx.state.ui, event).and_then(|path| view::classify(&path)) {
                    Some(Click::Close) => self.hide(ctx),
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
        if let Some(color) = hex_color::parse(open.hex.text()) {
            open.view.mark_color(color);
            open.preview(ctx);
        }
        open.refresh(ctx.state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(open), Some(boot)) = (self.open.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut open.view.dialog.window, &mut state.ui);
    }
}
