mod settings;
mod view;
mod views;

use ahash::AHashMap;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{FurnitureLabel, LABEL_VISIBILITY_EVERYONE};

use self::settings::{Click, LabelSettings};
use self::view::LabelView;
use crate::windows::dropdown::DropPopup;
use crate::windows::WindowPainter;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Access, Focus, Frame, State};

const NAME: &str = "game_furni_label";
const FIELD: &str = "label";

#[derive(Default)]
pub struct FurniLabelWidget {
    views: AHashMap<i32, LabelView>,
    hovered: Option<i32>,
    changed: Vec<i32>,
    editing: Option<i32>,
    settings: Option<LabelSettings>,
}

fn save(ctx: &mut Ctx, id: i32, text: Option<String>) {
    if let Some(text) = text.filter(|_| ctx.state.wired_write()) {
        ctx.send("SetFurnitureLabelData", |w| {
            w.int(id).str(&text);
        });
    }
}

impl ModuleDef<Client> for FurniLabelWidget {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS).describe("Wired label bubbles over furni").deps(&["game_furni"]).layer(85);
}

fn can_view(state: &State, label: Option<&FurnitureLabel>) -> bool {
    match label {
        Some(l) => l.visibility == LABEL_VISIBILITY_EVERYONE || state.wired_read(),
        None => false,
    }
}

impl FurniLabelWidget {
    fn label(state: &State, id: i32) -> Option<FurnitureLabel> {
        state.furni_labels.label(id).filter(|l| can_view(state, Some(l))).cloned()
    }

    fn toggle(&mut self, ctx: &mut Ctx, id: i32) {
        let Some(data) = Self::label(ctx.state, id) else {
            self.views.remove(&id);
            return;
        };
        let can_modify = ctx.state.wired_write();
        let view = self.views.entry(id).or_insert_with(|| LabelView::new(data.clone(), can_modify));
        let open = !view.is_open();
        let saved = view.set_open(open);
        if self.editing == Some(id) {
            self.stop_editing(ctx);
        }
        save(ctx, id, saved);
    }

    fn start_editing(&mut self, ctx: &mut Ctx, id: i32) {
        if self.editing.is_some_and(|e| e != id) {
            self.stop_editing(ctx);
        }
        let Some(view) = self.views.get_mut(&id) else { return };
        view.set_focused(true);
        let focus = if view.editable() { Focus::new(NAME, FIELD, view.input()) } else { Focus::reading(NAME, FIELD, view.input()) };
        ctx.state.focus = Some(focus);
        self.editing = Some(id);
    }

    fn stop_editing(&mut self, ctx: &mut Ctx) {
        let Some(id) = self.editing.take() else { return };
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, FIELD)) {
            ctx.state.focus = None;
        }
        let Some(view) = self.views.get_mut(&id) else { return };
        view.set_focused(false);
        let saved = view.save_if_changed();
        save(ctx, id, saved);
    }

    fn open_settings(&mut self, ctx: &mut Ctx, id: i32) {
        if !ctx.state.wired_write() {
            return;
        }
        let (Some(boot), Some(data)) = (ctx.state.boot.clone(), ctx.state.furni_labels.label(id).cloned()) else { return };
        let screen = ctx.state.screen.size();
        self.settings = Some(LabelSettings::open(&boot.content.ui, &boot.gamedata.texts, id, &data, screen));
    }

    fn click_settings(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(settings) = self.settings.as_mut() else { return false };
        if let Some(popup) = settings.popup.take() {
            if let Some(index) = popup.picked(x, y) {
                settings.picked(popup.menu, index);
            }
            if popup.window.contains(x, y) {
                return true;
            }
        }
        if !settings.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        let Some(path) = settings.window.hit(x, y) else { return true };
        match settings.click(&path) {
            Click::Close => self.settings = None,
            Click::Save(s) => {
                if ctx.state.wired_write() {
                    ctx.send("SetFurnitureLabelSettings", |w| {
                        w.int(s.furni_id).int(s.color).int(s.visibility).bool(s.always_open);
                    });
                }
                self.settings = None;
            }
            Click::Menu(menu) => {
                if let Some(boot) = ctx.state.boot.clone() {
                    settings.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &settings.window, menu, ctx.state.ui.desktop);
                }
            }
            Click::Nothing => {}
        }
        true
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(settings) = self.settings.as_mut()
            && settings.window.accepts(&ctx.state.ui, x, y)
        {
            if settings.window.drag_handle(x, y) {
                settings.drag = Some((x - settings.window.origin.0, y - settings.window.origin.1));
            }
            return;
        }
        let target = self.views.iter().find(|(_, v)| v.interactive() && v.input_hit(x, y)).map(|(&id, _)| id);
        match target {
            Some(id) if self.editing != Some(id) => self.start_editing(ctx, id),
            Some(_) => {}
            None => self.stop_editing(ctx),
        }
    }

    fn hover(&mut self, state: &State, id: i32, on: bool) {
        if !on {
            if let Some(v) = self.views.get_mut(&id) {
                v.set_hovered(false);
            }
            return;
        }
        let Some(data) = Self::label(state, id) else {
            self.views.remove(&id);
            return;
        };
        let can_modify = state.wired_write();
        self.views.entry(id).or_insert_with(|| LabelView::new(data, can_modify)).set_hovered(true);
    }

    fn refresh(&mut self, state: &State, id: i32) {
        let Some(data) = Self::label(state, id) else {
            self.views.remove(&id);
            return;
        };
        let can_modify = state.wired_write();
        match self.views.get_mut(&id) {
            Some(v) => v.apply(data, can_modify),
            None if data.always_open => {
                self.views.insert(id, LabelView::new(data, can_modify));
            }
            None => {}
        }
    }

    fn sync_permissions(&mut self, state: &State) {
        let can_modify = state.wired_write();
        self.views.retain(|&id, v| match Self::label(state, id) {
            Some(data) => {
                v.apply(data, can_modify);
                true
            }
            None => false,
        });
    }
}

impl Module<Client> for FurniLabelWidget {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurnitureLabelSettings { furni_id } => self.open_settings(ctx, furni_id),
            Event::Click { x, y } => {
                self.click_settings(ctx, x as i32, y as i32);
            }
            Event::Release { .. } => {
                if let Some(s) = self.settings.as_mut() {
                    s.drag = None;
                }
            }
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.settings = None;
                self.stop_editing(ctx);
                self.views.clear();
                self.hovered = None;
            }
            Event::Selected(Some(Target::Furni(id))) if ctx.state.modifiers.none() => self.toggle(ctx, id),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Submit { ref focus } if focus.is(NAME, FIELD) => {
                if let Some(f) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, FIELD) && f.access == Access::Edit)
                    && f.text.chars().count() < view::MAX_CHARS
                {
                    f.insert("\n");
                }
            }
            Event::Hover { x, y } => {
                if let Some(s) = self.settings.as_mut() {
                    let (px, py) = (x as i32, y as i32);
                    if let Some((dx, dy)) = s.drag {
                        s.window.origin = (px - dx, py - dy);
                    }
                    s.window.hover(px, py, false);
                    if let Some(p) = s.popup.as_mut() {
                        p.window.hover(px, py, false);
                    }
                }
                let picked = match ctx.state.over_ui(x, y) {
                    true => None,
                    false => match crate::modules::game_room::picked_at(ctx.state, x, y) {
                        Some(Target::Furni(id)) => Some(id),
                        _ => None,
                    },
                };
                if picked != self.hovered {
                    if let Some(old) = self.hovered {
                        self.hover(ctx.state, old, false);
                    }
                    if let Some(new) = picked {
                        self.hover(ctx.state, new, true);
                    }
                    self.hovered = picked;
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(id) = self.editing {
            let focus = ctx.state.focus.as_ref().filter(|f| f.is(NAME, FIELD));
            match (focus, self.views.get_mut(&id)) {
                (Some(focus), Some(view)) if view.editable() && focus.access == Access::Edit => view.type_text(&focus.text),
                (Some(focus), Some(view)) if view.interactive() && focus.access == Access::Read && focus.text == view.input() => {}
                _ => self.stop_editing(ctx),
            }
        }
        let state = &mut *ctx.state;
        state.furni_labels.take_changed(&mut self.changed);
        for i in 0..self.changed.len() {
            let id = self.changed[i];
            self.refresh(state, id);
        }
        self.views.retain(|id, _| state.furni.floor.contains_key(id));
        self.sync_permissions(state);
        if !state.wired_write() {
            self.settings = None;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.paint_labels(ctx, frame);
        let state = &mut *ctx.state;
        if let (Some(settings), Some(boot)) = (self.settings.as_mut(), state.boot.as_ref()) {
            let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
            painter.window(&mut settings.window, &mut state.ui);
            if let Some(popup) = settings.popup.as_mut() {
                painter.window(&mut popup.window, &mut state.ui);
            }
        }
    }
}

impl FurniLabelWidget {
    fn paint_labels(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.views.is_empty() {
            return;
        }
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let ui = &boot.content.ui;
        let scale = view::label_scale(view.geometry.scale(), state.screen.room_zoom);
        for (&id, label) in self.views.iter_mut() {
            if !label.needs_position() {
                continue;
            }
            let Some(furni) = state.furni.floor.get(&id) else { continue };
            let Some((sx, sy, _)) = view.screen(furni.motion.position()) else {
                label.clear_position();
                continue;
            };
            let location = state.screen.on_screen((sx, sy));
            let top = view::rows(furni.visual.layers()).map(|(top, bottom)| location.1 + state.screen.span_on_screen((top.into(), bottom.into())).start);
            label.layout(ui, &mut state.text);
            label.place(location, top, scale);
            label.paint(ui, &mut state.assets, &mut state.text, &mut state.ui, &mut frame.overlay);
        }
    }
}
