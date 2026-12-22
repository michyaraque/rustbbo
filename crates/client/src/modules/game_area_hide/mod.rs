mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};

use self::view::{AUTO_SAVE, AreaHideData, AreaHideWindow, Click};
use crate::scene::area_selection::{Highlight, Owner};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const ROOM_CONTROLLER: i32 = 1;
const MODERATOR: i32 = 5;

#[derive(Default)]
pub struct AreaHide {
    view: Option<AreaHideWindow>,
}

impl ModuleDef<Client> for AreaHide {
    const MANIFEST: Manifest =
        Manifest::new("game_area_hide").views(views::VIEWS).describe("Area hide furni settings window").deps(&["game_room", "game_furni"]).layer(88);
}

fn has_rights(state: &State) -> bool {
    let rights = state.room.as_ref().map(|r| r.rights).unwrap_or_default();
    let staff = state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR);
    rights.owner || staff || state.controller_level() >= ROOM_CONTROLLER
}

fn furni_data(state: &State, id: i32) -> Option<AreaHideData> {
    let f = state.furni.floor.get(&id)?;
    let values = &f.object.data.values;
    let mut data = AreaHideData::from_values(|i| values.int(i).unwrap_or(0));
    data.on = f.object.data.state_number() != 0;
    Some(data)
}

impl AreaHide {
    fn open(&mut self, ctx: &mut Ctx, id: i32) {
        if !has_rights(ctx.state) {
            return;
        }
        let (Some(boot), Some(data)) = (ctx.state.boot.clone(), furni_data(ctx.state, id)) else { return };
        let screen = ctx.state.screen.size();
        let reopened = self.view.as_ref().map(|v| v.window.origin);
        let mut view = AreaHideWindow::open(&boot.content.ui, &boot.gamedata.texts, id, data, screen);
        if let Some(origin) = reopened {
            view.window.origin = origin;
        }
        view.selection_active = ctx.state.area_selection.is_owned_by(Owner::AreaHide);
        self.view = Some(view);
        self.update_selecting(ctx.state);
    }

    fn close(&mut self, state: &mut State) {
        if self.view.take().is_some_and(|v| v.selection_active) {
            state.area_selection.deactivate();
        }
    }

    fn update_selecting(&mut self, state: &mut State) {
        let Some(view) = self.view.as_mut() else { return };
        if view.wants_selection() {
            if !view.selection_active {
                view.selection_active = state.area_selection.activate(Owner::AreaHide, Highlight::Darken);
            }
            if view.selection_active {
                state.area_selection.set_highlight(view.data.area);
            }
        } else if view.selection_active {
            state.area_selection.deactivate();
            view.selection_active = false;
        }
        view.refresh();
    }

    fn save(ctx: &mut Ctx, view: &mut AreaHideWindow) {
        let (id, d) = (view.furni_id, view.data);
        ctx.send("SetAreaHideData", |w| {
            w.int(id).int(d.area.x).int(d.area.y).int(d.area.width).int(d.area.length).bool(d.invisibility).bool(d.wall_items).bool(d.invert);
        });
        view.saved();
        view.refresh();
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(view) = self.view.as_mut() else { return false };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        let Some(path) = view.window.hit(x, y) else { return true };
        match view.click(&path) {
            Click::Close => self.close(ctx.state),
            Click::Toggle => {
                let id = view.furni_id;
                ctx.send("UseFurniture", |w| {
                    w.int(id).int(0);
                });
            }
            Click::Select => {
                ctx.state.area_selection.start_selecting();
                view.refresh();
            }
            Click::Clear => ctx.state.area_selection.clear_highlight(),
            Click::Changed if AUTO_SAVE => Self::save(ctx, view),
            Click::Changed | Click::Nothing => {}
        }
        true
    }
}

impl Module<Client> for AreaHide {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::AreaHideRequested { furni_id } => self.open(ctx, furni_id),
            Event::Click { x, y } => {
                self.click(ctx, x as i32, y as i32);
            }
            Event::Press { x, y } => {
                if let Some(v) = self.view.as_mut()
                    && v.window.accepts(&ctx.state.ui, x as i32, y as i32)
                    && v.window.drag_handle(x as i32, y as i32)
                {
                    v.drag = Some((x as i32 - v.window.origin.0, y as i32 - v.window.origin.1));
                }
            }
            Event::Release { .. } => {
                if let Some(v) = self.view.as_mut() {
                    v.drag = None;
                }
            }
            Event::Hover { x, y } => {
                if let Some(v) = self.view.as_mut() {
                    let (px, py) = (x as i32, y as i32);
                    if let Some((dx, dy)) = v.drag {
                        v.window.origin = (px - dx, py - dy);
                    }
                    v.window.hover(px, py, false);
                }
            }
            Event::RoomEntered { .. } | Event::RoomLeft => self.close(ctx.state),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(view) = self.view.as_mut() else { return };
        if let Some(on) = furni_data(ctx.state, view.furni_id).map(|d| d.on)
            && on != view.data.on
        {
            view.data.on = on;
            self.update_selecting(ctx.state);
        }
        let Some(view) = self.view.as_mut() else { return };
        if let Some(area) = ctx.state.area_selection.take_selected(Owner::AreaHide) {
            view.area_selected(area);
            if AUTO_SAVE {
                Self::save(ctx, view);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if let (Some(view), Some(boot)) = (self.view.as_mut(), state.boot.as_ref()) {
            if view.layout_dirty {
                view.layout_dirty = false;
                crate::windows::autosize(&mut view.window, &boot.content.ui, &mut state.text);
                view.window.arrange();
            }
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut view.window, &mut state.ui);
        }
    }
}
