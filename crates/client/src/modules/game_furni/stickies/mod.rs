mod note;
#[cfg(test)]
mod tests;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{AddSpamWallPostIt, SetItemData, StickieData};

use self::note::{Kind, Note, Outcome};
use self::view::{Click, StickieWindow, TEXT_FIELD};
use crate::host::{Client, Ctx, Event, Focus, Frame, State};
use crate::windows::WindowPainter;

pub const NAME: &str = "game_furni_stickies";
const MODERATOR: i32 = 5;
const LINE_PROBE: &str = "x";

#[derive(Default)]
pub struct Stickies {
    furni: Option<StickieWindow>,
    spam_wall: Option<StickieWindow>,
    pointer: (i32, i32),
}

impl ModuleDef<Client> for Stickies {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Sticky note widget for post-its and spam walls").deps(&["game_room", "game_furni_wall_items"]).layer(89);
}

fn controller(state: &State) -> bool {
    let owner = state.room.as_ref().is_some_and(|r| r.rights.owner);
    owner || state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR)
}

fn field(kind: Kind) -> &'static str {
    match kind {
        Kind::Furni => "stickie_text",
        Kind::SpamWall => "spam_wall_text",
    }
}

fn send(ctx: &mut Ctx, outcome: Outcome) {
    match outcome {
        Outcome::Nothing => {}
        Outcome::SetItemData { id, color_hex, text } => {
            let m = SetItemData { id, color_hex, text };
            ctx.send("SetItemData", |w| m.write(w));
        }
        Outcome::AddSpamWallPostIt { id, location, color_hex, text } => {
            let m = AddSpamWallPostIt { item_id: id, location, color_hex, message: text };
            ctx.send("AddSpamWallPostIt", |w| m.write(w));
        }
        Outcome::RemoveItem { id } => ctx.send("RemoveItem", |w| {
            w.int(id);
        }),
    }
}

impl Stickies {
    fn slot(&mut self, kind: Kind) -> &mut Option<StickieWindow> {
        match kind {
            Kind::Furni => &mut self.furni,
            Kind::SpamWall => &mut self.spam_wall,
        }
    }

    fn hide(&mut self, ctx: &mut Ctx, kind: Kind, save: bool) {
        let Some(view) = self.slot(kind).take() else { return };
        if save {
            send(ctx, view.note.close(&view.field));
        }
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, field(kind))) {
            ctx.state.focus = None;
        }
    }

    fn stickie_data(&mut self, ctx: &mut Ctx, id: i32) {
        let Some(furni) = ctx.state.furni.wall.get(&id) else { return };
        let Some(data) = StickieData::from_item_data(&furni.item_data) else { return };
        let note = Note::furni(id, furni.class.to_string(), data.color_hex, data.text, controller(ctx.state));
        self.hide(ctx, Kind::Furni, false);
        self.open(ctx, note);
    }

    fn open(&mut self, ctx: &mut Ctx, note: Note) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let kind = note.kind;
        let screen = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        let view = StickieWindow::open(&boot.content.ui, &boot.content.ui.stickie, note, self.pointer, screen);
        *self.slot(kind) = Some(view);
    }

    fn click(&mut self, ctx: &mut Ctx, kind: Kind, x: i32, y: i32) -> bool {
        let Some(view) = self.slot(kind).as_mut() else { return false };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        let Some(path) = view.window.hit(x, y) else { return true };
        let edited = view.field.clone();
        match view.click(&path) {
            Click::Close => self.hide(ctx, kind, true),
            Click::Delete => {
                if let Some(outcome) = view.note.delete() {
                    send(ctx, outcome);
                    self.hide(ctx, kind, false);
                }
            }
            Click::Color(rgb) => {
                if let Some(outcome) = view.note.recolor(rgb, &edited) {
                    send(ctx, outcome);
                    if let Some(boot) = ctx.state.boot.clone() {
                        view.show(&boot.content.ui);
                    }
                    if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, field(kind))) {
                        focus.text = view.note.text.clone();
                    }
                }
            }
            Click::Text => ctx.state.focus = Some(Focus::new(NAME, field(kind), edited)),
            Click::Nothing => {}
        }
        true
    }

    fn observe(view: &mut StickieWindow, state: &mut State) {
        let focused = state.focus.as_ref().filter(|f| f.is(NAME, field(view.note.kind))).map(|f| f.text.as_str());
        let shown = view.window.root.find(TEXT_FIELD).map(|n| (n.caption.as_str(), n.var("caret") == Some("true")));
        match (focused, shown) {
            (Some(text), Some((caption, true))) if text == caption => return,
            (None, Some((caption, false))) if caption == view.field => return,
            _ => {}
        }
        if focused.is_none() {
            let text = view.field.clone();
            return view.set_text(&text, false);
        }
        let (Some(boot), Some(probe)) = (state.boot.clone(), view.window.root.find(TEXT_FIELD).cloned()) else { return };
        let (ui, cache) = (&boot.content.ui, &mut state.text);
        let mut line = probe.clone();
        LINE_PROBE.clone_into(&mut line.caption);
        let single = crate::windows::text_height(ui, cache, &line).max(1);
        let mut measured = probe;
        let Some(focus) = state.focus.as_mut() else { return };
        note::limit(&mut focus.text, |text| {
            text.clone_into(&mut measured.caption);
            (crate::windows::text_height(ui, cache, &measured) / single) as usize
        });
        view.field.clone_from(&focus.text);
        let text = view.field.clone();
        view.set_text(&text, true);
    }
}

impl Module<Client> for Stickies {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let &Event::Hover { x, y } | &Event::Click { x, y } | &Event::DoubleClick { x, y } = event {
            self.pointer = (x as i32, y as i32);
        }
        match event {
            &Event::StickieDataReceived { id } => self.stickie_data(ctx, id),
            Event::SpamWallPostItRequested { item_id, location, object_type } => {
                self.hide(ctx, Kind::SpamWall, false);
                self.open(ctx, Note::spam_wall(*item_id, location.clone(), object_type.clone()));
            }
            &Event::Click { x, y } => {
                if !self.click(ctx, Kind::SpamWall, x as i32, y as i32) {
                    self.click(ctx, Kind::Furni, x as i32, y as i32);
                }
            }
            Event::Submit { focus } if focus.owner == NAME => {
                if let Some(f) = ctx.state.focus.as_mut() {
                    f.insert("\r");
                }
            }
            &Event::Press { x, y } => {
                let (px, py) = (x as i32, y as i32);
                for view in [self.spam_wall.as_mut(), self.furni.as_mut()].into_iter().flatten() {
                    if view.window.accepts(&ctx.state.ui, px, py) && view.window.drag_handle(px, py) {
                        view.drag = Some((px - view.window.origin.0, py - view.window.origin.1));
                        break;
                    }
                }
            }
            Event::Release { .. } => {
                for view in [self.spam_wall.as_mut(), self.furni.as_mut()].into_iter().flatten() {
                    view.drag = None;
                }
            }
            &Event::Hover { x, y } => {
                let (px, py) = (x as i32, y as i32);
                for view in [self.spam_wall.as_mut(), self.furni.as_mut()].into_iter().flatten() {
                    if let Some((dx, dy)) = view.drag {
                        view.window.origin = (px - dx, py - dy);
                    }
                    view.window.hover(px, py, false);
                }
            }
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.hide(ctx, Kind::Furni, false);
                self.hide(ctx, Kind::SpamWall, false);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        for view in [self.spam_wall.as_mut(), self.furni.as_mut()].into_iter().flatten() {
            Self::observe(view, ctx.state);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        for view in [self.furni.as_mut(), self.spam_wall.as_mut()].into_iter().flatten() {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut view.window, &mut state.ui);
        }
    }
}
