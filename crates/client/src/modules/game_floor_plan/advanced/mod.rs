mod canvas;
mod digits;
mod editor;
mod pattern;
pub mod texts;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use render::Quad;

use self::canvas::{Canvas, Point, Scene, Tiles};
use self::digits::Digits;
use self::editor::{Editor, Refusal, Spot, Tool};
use self::window::{AdvancedWindow, Click, HEIGHT_BAR, PLAN, Part, WINDOW};
use super::colors::HeightColors;
use super::draft::Draft;
use super::plan::MAX_SIDE_LENGTH;
use super::{draw, sprites};
use crate::engine::keybinds::{Key, Mods};
use crate::host::{Client, Ctx, Event, Frame};
use crate::modules::game_chat::commands::may_edit_the_floor;
use crate::session::notification::{Notification, NotificationStyle};
use crate::windows::WindowPainter;
use crate::windows::dropdown::DropPopup;
use crate::windows::panel::{self, Drag};

const NAME: &str = "game_floor_plan_advanced";
const UPDATES_TO_WAIT: u8 = 3;
const REFUSAL_S: f64 = 4.0;
const DRAFT_WAIT_S: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grip {
    Drawing,
    Panning(Point),
    Height,
}

#[derive(Default)]
pub struct AdvancedFloorEditor {
    view: Option<AdvancedWindow>,
    popup: Option<DropPopup>,
    drag: Drag,
    grip: Option<Grip>,
    editor: Editor,
    canvas: Canvas,
    colors: HeightColors,
    pointer: Option<Spot>,
    refusal: Option<(Refusal, f64)>,
    seen: Option<(u64, u64)>,
    waits: u8,
    awaits_draft_until: Option<f64>,
    has_numbers: bool,
    is_outdated: bool,
    plan_quads: Vec<Quad>,
    bar_quads: Vec<Quad>,
}

impl ModuleDef<Client> for AdvancedFloorEditor {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Advanced floor plan editor: a zoomable plan with areas, selections, shapes and undo")
        .deps(&["game_floor_plan"])
        .autoload(903)
        .guards()
        .layer(123);
}

fn point(x: f32, y: f32) -> Point {
    (x as i32, y as i32)
}

fn notice(text: &str) -> Event {
    Event::Notify(Notification::new(text.to_owned(), NotificationStyle::Info))
}

impl AdvancedFloorEditor {
    fn open(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        if let Some(view) = &self.view {
            return state.ui.activate(view.window.id());
        }
        let texts = texts::of(state);
        if state.additions.is_without_floor_editor {
            return ctx.emit(notice(texts.turned_off));
        }
        let (Some(boot), Some(draft)) = (state.boot.clone(), &state.floor_draft) else {
            if state.room.is_none() || !may_edit_the_floor(state) {
                return ctx.emit(notice(texts.no_room));
            }
            self.awaits_draft_until = Some(ctx.time() + DRAFT_WAIT_S);
            return ctx.emit(Event::OpenFloorPlanEditor);
        };
        self.awaits_draft_until = None;
        let captions = window::captions(texts);
        self.editor = Editor::default();
        self.take(draft);
        let Some(mut window) = state.views.window(WINDOW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions) else {
            return;
        };
        window.arrange();
        window.center(state.screen.size());
        let view = AdvancedWindow::new(window, texts);
        self.canvas.show_all(self.editor.plan(), view.plan_size());
        state.ui.activate(view.window.id());
        self.view = Some(view);
    }

    fn close(&mut self) {
        (self.view, self.popup, self.grip, self.pointer) = (None, None, None, None);
        (self.refusal, self.seen, self.waits) = (None, None, 0);
        self.drag.release();
        self.editor = Editor::default();
    }

    fn take(&mut self, draft: &Draft) {
        self.editor.adopt(draft);
        (self.seen, self.waits, self.is_outdated) = (Some((draft.turn, draft.revision)), 0, true);
    }

    fn follow_draft(&mut self, ctx: &Ctx) {
        let Some(draft) = &ctx.state.floor_draft else { return self.close() };
        if self.editor.is_drawing() {
            return;
        }
        let is_same = draft.drawing == *self.editor.drawing();
        if !is_same && self.waits > 0 {
            self.waits -= 1;
        } else if !is_same || self.seen != Some((draft.turn, draft.revision)) {
            self.take(draft);
        }
    }

    fn tell(&mut self, ctx: &mut Ctx, is_changed: bool) {
        if is_changed {
            self.waits = UPDATES_TO_WAIT;
            ctx.emit(Event::DrawFloor(Box::new(self.editor.drawing().clone())));
        }
        if let Some(why) = self.editor.take_refusal() {
            self.refusal = Some((why, ctx.time() + REFUSAL_S));
        }
    }

    fn press(&mut self, ctx: &mut Ctx, at: Point) {
        let Some(view) = self.view.as_ref().filter(|view| view.window.accepts(&ctx.state.ui, at.0, at.1)) else { return };
        ctx.state.ui.activate(view.window.id());
        match view.part(at) {
            Some(Part::HeightBar) => {
                self.grip = Some(Grip::Height);
                self.editor.set_height(view.height_at(at.0));
            }
            Some(Part::Plan(place)) => {
                let spot = self.canvas.spot(place);
                let modifiers = ctx.state.modifiers;
                if modifiers.ctrl || !Canvas::is_floor(spot) || (self.editor.tool == Tool::Move && !self.editor.is_placing()) {
                    self.grip = Some(Grip::Panning(at));
                    return;
                }
                let is_changed = self.editor.press(spot, modifiers.shift);
                self.grip = self.editor.is_drawing().then_some(Grip::Drawing);
                self.tell(ctx, is_changed);
            }
            None => {
                self.drag.press(&view.window, &ctx.state.ui, at.0, at.1);
            }
        }
    }

    fn press_wheel(&mut self, ctx: &Ctx, at: Point) {
        let Some(view) = self.view.as_ref().filter(|view| view.window.accepts(&ctx.state.ui, at.0, at.1)) else { return };
        if self.grip.is_none() && matches!(view.part(at), Some(Part::Plan(_))) {
            self.grip = Some(Grip::Panning(at));
        }
    }

    fn release_wheel(&mut self) {
        if matches!(self.grip, Some(Grip::Panning(_))) {
            self.grip = None;
        }
    }

    fn hover(&mut self, ctx: &Ctx, at: Point) {
        if let Some(popup) = &mut self.popup {
            popup.window.hover(at.0, at.1, false);
        }
        let Some(view) = &mut self.view else { return };
        self.drag.hover(&mut view.window, at.0, at.1);
        let is_over = view.window.accepts(&ctx.state.ui, at.0, at.1) && matches!(view.part(at), Some(Part::Plan(_)));
        let spot = self.canvas.spot(view.in_plan(at));
        self.pointer = (is_over || self.grip == Some(Grip::Drawing)).then_some(spot);
        match self.grip {
            Some(Grip::Drawing) => self.editor.drag((spot.0.clamp(0, MAX_SIDE_LENGTH - 1), spot.1.clamp(0, MAX_SIDE_LENGTH - 1))),
            Some(Grip::Panning(last)) => {
                self.canvas.pan((at.0 - last.0, at.1 - last.1));
                self.grip = Some(Grip::Panning(at));
            }
            Some(Grip::Height) => self.editor.set_height(view.height_at(at.0)),
            None => {}
        }
    }

    fn release(&mut self, ctx: &mut Ctx) {
        self.drag.release();
        if self.grip.take() == Some(Grip::Drawing) {
            let is_changed = self.editor.release();
            self.tell(ctx, is_changed);
        }
    }

    fn wheel(&mut self, ctx: &Ctx, steps: i32, at: Point) {
        if let Some(popup) = self.popup.as_mut().filter(|popup| popup.window.contains(at.0, at.1)) {
            return panel::wheel(&mut popup.window, steps, at.0, at.1);
        }
        let Some(view) = self.view.as_ref().filter(|view| view.window.accepts(&ctx.state.ui, at.0, at.1)) else { return };
        if let Some(Part::Plan(place)) = view.part(at) {
            self.canvas.zoom_at(steps.signum(), place);
            self.pointer = Some(self.canvas.spot(place));
        }
    }

    fn click(&mut self, ctx: &mut Ctx, at: Point) {
        if let Some(popup) = self.popup.take() {
            if let Some((index, view)) = popup.picked(at.0, at.1).zip(self.view.as_mut()) {
                view.pick(popup.menu, index);
                self.editor.stamp(view.shape.pattern(view.size));
            }
            if popup.window.contains(at.0, at.1) {
                return;
            }
        }
        let Some(view) = &self.view else { return };
        let Some(path) = panel::clicked(&view.window, &ctx.state.ui, at.0, at.1) else { return };
        if panel::is_close(&path) {
            return self.close();
        }
        if let Some(click) = Click::of(&path) {
            self.obey(ctx, click);
        }
    }

    fn obey(&mut self, ctx: &mut Ctx, click: Click) {
        let is_changed = match click {
            Click::Fill => self.editor.fill(),
            Click::Delete => self.editor.delete(),
            Click::Undo => self.editor.undo(),
            Click::Redo => self.editor.redo(),
            Click::Raise(step) => self.editor.raise(step),
            _ => {
                self.arrange(ctx, click);
                false
            }
        };
        self.is_outdated = true;
        self.tell(ctx, is_changed);
    }

    fn arrange(&mut self, ctx: &mut Ctx, click: Click) {
        let Some(view) = &self.view else { return };
        match click {
            Click::Tool(tool) => {
                self.editor.stop();
                self.editor.tool = tool;
            }
            Click::SelectAll => self.editor.select_all(),
            Click::Deselect => self.editor.deselect(),
            Click::Copy => self.editor.copy(),
            Click::Lift => self.editor.lift(),
            Click::Numbers => self.has_numbers = !self.has_numbers,
            Click::Stamp => self.editor.stamp(view.shape.pattern(view.size)),
            Click::Turn => self.editor.turn(),
            Click::Stop => self.editor.stop(),
            Click::ShowAll => self.canvas.show_all(self.editor.plan(), view.plan_size()),
            Click::Zoom(steps) => self.canvas.zoom_middle(steps),
            Click::Save => ctx.emit(Event::SaveFloorPlan),
            Click::Menu(menu) => {
                let Some(boot) = ctx.state.boot.clone() else { return };
                self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &view.window, menu, ctx.state.ui.desktop);
            }
            Click::Fill | Click::Delete | Click::Undo | Click::Redo | Click::Raise(_) => {}
        }
    }

    fn shortcut(&self, key: Key, mods: Mods, shift: bool) -> Option<Click> {
        let is_selected = self.editor.selection().count() > 0;
        match key {
            Key::Escape if self.editor.is_placing() => Some(Click::Stop),
            Key::Escape if is_selected => Some(Click::Deselect),
            Key::Delete if is_selected => Some(Click::Delete),
            Key::Char('+') if is_selected && mods == Mods::default() => Some(Click::Raise(1)),
            Key::Char('-') if is_selected && mods == Mods::default() => Some(Click::Raise(-1)),
            Key::Char(letter) if (mods.ctrl || mods.command) && !mods.alt => match letter.to_ascii_lowercase() {
                'z' if shift => Some(Click::Redo),
                'z' => Some(Click::Undo),
                'y' => Some(Click::Redo),
                'a' => Some(Click::SelectAll),
                'c' if is_selected => Some(Click::Copy),
                'x' if is_selected => Some(Click::Lift),
                _ => None,
            },
            _ => None,
        }
    }
}

impl Module<Client> for AdvancedFloorEditor {
    fn unload(&mut self, _: &mut Ctx) {
        self.close();
    }

    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        if ctx.state.additions.is_without_floor_editor {
            return self.close();
        }
        if self.view.is_some() {
            self.follow_draft(ctx);
            ctx.bus.guarded = true;
        } else if let Some(until) = self.awaits_draft_until {
            if ctx.state.floor_draft.is_some() {
                self.open(ctx);
            } else if ctx.time() > until {
                self.awaits_draft_until = None;
            }
        }
    }

    fn admits_event(&mut self, ctx: &mut Ctx, event: &mut Event) -> bool {
        let Event::KeyChord { key, mods, shift } = *event else { return true };
        let (x, y) = ctx.state.ui.mouse;
        let is_over = self.view.as_ref().is_some_and(|view| view.window.accepts(&ctx.state.ui, x, y));
        if !is_over || ctx.state.focus.is_some() || self.editor.is_drawing() {
            return true;
        }
        let Some(click) = self.shortcut(key, mods, shift) else { return true };
        self.obey(ctx, click);
        false
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.is_outdated |= event.is_pointer();
        match *event {
            Event::OpenAdvancedFloorEditor => self.open(ctx),
            _ if self.view.is_none() => {}
            Event::Press { x, y } if self.popup.is_none() => self.press(ctx, point(x, y)),
            Event::Hover { x, y } => self.hover(ctx, point(x, y)),
            Event::Release { .. } => self.release(ctx),
            Event::WheelPress { x, y } => self.press_wheel(ctx, point(x, y)),
            Event::WheelRelease => self.release_wheel(),
            Event::Wheel { steps, x, y } => self.wheel(ctx, steps, point(x, y)),
            Event::Click { x, y } => self.click(ctx, point(x, y)),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(view) = &mut self.view else { return };
        let state = &mut *ctx.state;
        let ui = &boot.content.ui;
        let texts = texts::of(state);
        let before = self.canvas;
        self.canvas.resize(view.plan_size());
        self.is_outdated |= self.canvas != before;
        if self.is_outdated
            && let Some(tiles) = Tiles::load(|name| draw::texture(&mut state.assets, ui, name))
        {
            let digits = self.has_numbers.then(|| Digits::new(state.text.white));
            let scene = Scene { editor: &self.editor, pointer: self.pointer, digits: digits.as_ref() };
            self.canvas.paint(&scene, &tiles, &self.colors, &mut self.plan_quads);
            self.is_outdated = false;
        }
        sprites::colormap(&self.colors, state.text.white, view.bar_size(), &mut self.bar_quads);
        let may_save = state.floor_draft.as_ref().is_some_and(|draft| draft.may_save);
        view.refresh(&self.editor, &self.canvas, texts, may_save, self.has_numbers);
        self.refusal = self.refusal.filter(|(_, until)| now < *until);
        let hint = match (self.refusal, self.editor.tool) {
            (Some((why, _)), _) => texts.refusal(why),
            _ if self.editor.is_placing_from_the_top() => texts.hint_top,
            _ if self.editor.is_placing() => texts.hint_place,
            (None, Tool::Select) => texts.hint_select,
            (None, Tool::Move) => texts.hint_pan,
            (None, Tool::Raise | Tool::Lower) if self.editor.selection().count() > 0 => texts.hint_region,
            _ => texts.hint_draw,
        };
        view.say(window::status(&self.editor, self.pointer, texts), hint);
        let bitmaps: [(&str, &[Quad]); 2] = [(PLAN, &self.plan_quads), (HEIGHT_BAR, &self.bar_quads)];
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut view.window, &mut state.ui);
        if let Some(popup) = &mut self.popup {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut popup.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: &str = "xxxx\rx000\rx000\r";

    #[test]
    fn keys_do_nothing_when_there_is_nothing_to_do_with_them() {
        let mut advanced = AdvancedFloorEditor::default();
        let ctrl = Mods { ctrl: true, ..Mods::default() };
        let told = |advanced: &AdvancedFloorEditor, key, mods, shift| advanced.shortcut(key, mods, shift);
        assert_eq!(told(&advanced, Key::Escape, Mods::default(), false), None);
        assert_eq!(told(&advanced, Key::Char('c'), ctrl, false), None);
        assert_eq!(told(&advanced, Key::Char('z'), Mods::default(), false), None);
        assert_eq!(told(&advanced, Key::Char('z'), ctrl, false), Some(Click::Undo));
        assert_eq!(told(&advanced, Key::Char('Z'), ctrl, true), Some(Click::Redo));
        let mut plan = super::super::plan::FloorPlan::default();
        plan.load(ROOM);
        let mut draft = None;
        super::super::draft::Publisher::default().publish(&plan, &mut draft);
        advanced.take(&draft.unwrap());
        advanced.editor.select_all();
        assert_eq!(told(&advanced, Key::Char('c'), ctrl, false), Some(Click::Copy));
        assert_eq!(told(&advanced, Key::Char('-'), Mods::default(), false), Some(Click::Raise(-1)));
        assert_eq!(told(&advanced, Key::Char('+'), ctrl, false), None, "it is the zoom of the client");
        assert_eq!(told(&advanced, Key::Escape, Mods::default(), false), Some(Click::Deselect));
        advanced.editor.copy();
        assert_eq!(told(&advanced, Key::Escape, Mods::default(), false), Some(Click::Stop));
    }
}
