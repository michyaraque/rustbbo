mod board;
mod draft;
mod format;
mod overlay;
mod paging;
mod projector;
#[cfg(test)]
mod tests;
mod view;
mod views;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use glam::DVec2;
use proto::messages::{
    GetExtendedProfile, LeaderboardDescriptor, LeaderboardLocation, RoomEntryInfo, VariableLeaderboardChunkUpdate,
    VariableLeaderboardSnapshot,
};
use proto::wire::Reader;
use render::Quad;

use self::board::{Leaderboards, Subscription, resolve_selection};
use self::overlay::{Body, Overlay};
use self::view::{Action, View};
use crate::host::{Client, Ctx, Event, Frame};
use crate::modules::game_wired::leaderboard_edit::LeaderboardEdit;
use crate::imaging::portrait::{Faces, face_crop};
use crate::windows::WindowPainter;

const NAME: &str = "game_wired_leaderboard";
const VIEW: &str = "variable_leaderboard_panel";
const FACE_DIRECTION: u8 = 2;
const FACE_ZOOM: f32 = 0.5;
const FACE_SIZE: i32 = 24;
const FACE: Portrait = Portrait { scale: Scale::Large, dir: FACE_DIRECTION, head_only: true };
const RELATIVE_TIME_REFRESH: f64 = 30.0;
const FADED: f32 = 0.35;
const DRAFT: i32 = 0;

struct Drag {
    key: i32,
    grab: (i32, i32),
}

#[derive(Default)]
pub struct VariableLeaderboards {
    boards: Leaderboards,
    views: Vec<(i32, View)>,
    draft: Option<(Overlay, Option<View>)>,
    edit_revision: Option<u64>,
    edited: Option<i32>,
    drag: Option<Drag>,
    faces: Vec<Vec<Quad>>,
    slot_names: Vec<String>,
    composer: Composer,
    refreshed: f64,
}

impl ModuleDef<Client> for VariableLeaderboards {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Wired variable leaderboards shown over room tiles")
        .deps(&["game_room"])
        .autoload(48)
        .layer(84)
        .packets(&["RoomEntryInfo", "VariableLeaderboardSnapshot", "VariableLeaderboardChunkUpdate"]);
}

fn send(ctx: &mut Ctx, out: Vec<Subscription>) {
    for subscription in out {
        ctx.post(&subscription);
    }
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

fn new_view(ctx: &mut Ctx) -> Option<View> {
    let boot = ctx.state.boot.clone()?;
    let state = &mut *ctx.state;
    state.views.root(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &[]).map(View::new)
}

impl VariableLeaderboards {
    fn clear(&mut self) {
        self.boards.clear();
        self.views.clear();
        self.draft = None;
        self.edited = None;
        self.drag = None;
    }

    fn apply_edit(&mut self, ctx: &mut Ctx) {
        let edit = ctx.state.leaderboard_edit.clone();
        let mut out = Vec::new();
        let edited = edit.as_ref().filter(|e| e.published()).map(|e| e.overlay_id);
        if let Some(previous) = self.edited.filter(|p| Some(*p) != edited) {
            self.boards.edit_entries(previous, None, &mut out);
        }
        self.edited = edited;
        if let (Some(id), Some(edit)) = (edited, edit.as_ref()) {
            let entries = draft::descriptor(&edit.draft).entries_per_page() as i32;
            self.boards.edit_entries(id, Some(entries), &mut out);
        }
        for overlay in self.boards.overlays_mut() {
            overlay.dirty = true;
        }
        self.draft = match edit.filter(|e| !e.published()) {
            Some(edit) => {
                let descriptor = draft::descriptor(&edit.draft);
                let selection = resolve_selection(&descriptor, None);
                let mut overlay = Overlay::new(descriptor);
                overlay.reset_query_scope(selection);
                let view = self.draft.take().and_then(|(_, v)| v).or_else(|| new_view(ctx));
                Some((overlay, view))
            }
            None => None,
        };
        send(ctx, out);
    }

    fn effective(&self, overlay: &Overlay, edit: Option<&LeaderboardEdit>) -> LeaderboardDescriptor {
        match edit.filter(|e| self.edited == Some(overlay.id()) && e.overlay_id == overlay.id()) {
            Some(edit) => draft::edited(&overlay.descriptor, &edit.draft),
            None => overlay.descriptor.clone(),
        }
    }

    fn sync_views(&mut self, ctx: &mut Ctx) {
        self.views.retain(|(id, _)| self.boards.overlays().iter().any(|o| o.id() == *id));
        let missing: Vec<i32> =
            self.boards.overlays().iter().map(Overlay::id).filter(|id| !self.views.iter().any(|(v, _)| v == id)).collect();
        for id in missing {
            if let Some(view) = new_view(ctx) {
                self.views.push((id, view));
                if let Some(overlay) = self.boards.overlay_mut(id) {
                    overlay.dirty = true;
                }
            }
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = &boot.gamedata.texts;
        let text = |key: &str| texts.get(key);
        let edit = ctx.state.leaderboard_edit.as_ref();
        let now = now_ms();
        let dirty: Vec<(i32, LeaderboardDescriptor)> =
            self.boards.overlays().iter().filter(|o| o.dirty).map(|o| (o.id(), self.effective(o, edit))).collect();
        for (id, descriptor) in dirty {
            let Some(overlay) = self.boards.overlay_mut(id) else { continue };
            overlay.dirty = false;
            let body = overlay.body();
            if let Some((_, view)) = self.views.iter_mut().find(|(v, _)| *v == id) {
                view.present(&descriptor, overlay, body, &text, now);
            }
        }
        if let Some((overlay, Some(view))) = self.draft.as_mut()
            && std::mem::take(&mut overlay.dirty)
        {
            view.present(&overlay.descriptor, overlay, Body::NoEntries, &text, now);
        }
    }

    fn act(&mut self, ctx: &mut Ctx, id: i32, action: Action) {
        let mut out = Vec::new();
        match action {
            Action::Previous => {
                self.boards.move_page(id, -1, &mut out);
            }
            Action::Next => {
                self.boards.move_page(id, 1, &mut out);
            }
            Action::ToggleChoices => {
                if let Some((_, view)) = self.views.iter_mut().find(|(v, _)| *v == id) {
                    view.dropdown = !view.dropdown;
                }
                self.mark(id);
            }
            Action::Choice(index) => {
                let variable = self
                    .boards
                    .overlays()
                    .iter()
                    .find(|o| o.id() == id)
                    .and_then(|o| o.descriptor.choices.get(index))
                    .map(|c| c.variable_id.clone());
                if let Some(variable) = variable {
                    self.boards.select(id, &variable, &mut out);
                }
                if let Some((_, view)) = self.views.iter_mut().find(|(v, _)| *v == id) {
                    view.dropdown = false;
                }
                self.mark(id);
            }
            Action::Profile(slot) => {
                let user = self.boards.overlays().iter().find(|o| o.id() == id).and_then(|o| o.row(slot)).map(|r| r.user_id);
                if let Some(user_id) = user {
                    ctx.post(&GetExtendedProfile { user_id, open: true });
                }
            }
        }
        send(ctx, out);
    }

    fn mark(&mut self, id: i32) {
        if let Some(overlay) = self.boards.overlay_mut(id) {
            overlay.dirty = true;
        }
    }

    fn edited_view(&self) -> Option<(i32, &View)> {
        match self.draft.as_ref() {
            Some((_, Some(view))) => Some((DRAFT, view)),
            Some((_, None)) => None,
            None => self.edited.and_then(|id| self.views.iter().find(|(v, _)| *v == id).map(|(_, view)| (id, view))),
        }
    }

    fn start_drag(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some((key, view)) = self.edited_view() else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) || view.window.hit(x, y).and_then(|p| view::classify(&p)).is_some() {
            return;
        }
        self.drag = Some(Drag { key, grab: (x - view.window.origin.0, y - view.window.origin.1) });
    }

    fn drag_to(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(drag) = self.drag.as_ref() else { return };
        let size = match (drag.key, self.edited_view()) {
            (key, Some((k, view))) if key == k => (view.window.root.rect.w, view.window.root.rect.h),
            _ => return,
        };
        let state = &mut *ctx.state;
        let Some(room) = state.room.as_ref() else { return };
        let center = state.screen.center();
        let anchor = projector::screen_anchor((x - drag.grab.0, y - drag.grab.1), size);
        let Some(location) = projector::unproject(&room.geometry, anchor, DVec2::new(center[0] as f64, center[1] as f64)) else { return };
        if let Some(edit) = state.leaderboard_edit.as_mut().filter(|e| e.draft.location != location) {
            edit.draft.location = location;
            edit.dragged = Some(location);
        }
    }

    fn location(&self, ctx: &Ctx, key: i32) -> Option<LeaderboardLocation> {
        let edit = ctx.state.leaderboard_edit.as_ref();
        if key == DRAFT || self.edited == Some(key) {
            return edit.map(|e| e.draft.location);
        }
        self.boards.overlays().iter().find(|o| o.id() == key).map(|o| o.descriptor.location)
    }

    fn compose_faces(&mut self, ctx: &mut Ctx, figures: &[String]) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        self.faces.resize_with(figures.len(), Vec::new);
        while self.slot_names.len() < figures.len() {
            self.slot_names.push(view::face_slot(self.slot_names.len()));
        }
        for (quads, figure) in self.faces.iter_mut().zip(figures) {
            quads.clear();
            if figure.is_empty() {
                continue;
            }
            let mut crop = face_crop(FACE_DIRECTION, FACE_ZOOM);
            crop.width = FACE_SIZE;
            crop.height = FACE_SIZE;
            if let Some(tex) =
                faces.avatar_image(&mut self.composer, &mut state.compositions, &parse_figure(figure), FACE, true, Some(crop))
            {
                quads.push(Quad::sprite(tex, 0.0, 0.0, false));
            }
        }
    }

    fn paint(&mut self, ctx: &mut Ctx, frame: &mut Frame, key: i32) {
        let Some(location) = self.location(ctx, key) else { return };
        let faded = ctx.state.leaderboard_edit.is_some() && key != DRAFT && self.edited != Some(key);
        let Some(figures) = self.view_mut(key).map(|v| std::mem::take(&mut v.figures)) else { return };
        self.compose_faces(ctx, &figures);
        let count = figures.len();
        let state = &mut *ctx.state;
        let (Some(boot), Some(room)) = (state.boot.clone(), state.room.as_ref()) else { return };
        let center = state.screen.center();
        let anchor = projector::project(&room.geometry, location, DVec2::new(center[0] as f64, center[1] as f64));
        let view = match key {
            DRAFT => self.draft.as_mut().and_then(|(_, v)| v.as_mut()),
            id => self.views.iter_mut().find(|(v, _)| *v == id).map(|(_, v)| v),
        };
        let Some(view) = view else { return };
        view.figures = figures;
        let size = (view.window.root.rect.w, view.window.root.rect.h);
        view.window.origin = projector::window_position(anchor, size);
        view.window.root.blend = if faded { FADED } else { 1.0 };
        let slots: Vec<(&str, &[Quad])> =
            self.slot_names[..count].iter().map(String::as_str).zip(self.faces.iter().map(Vec::as_slice)).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut view.window, &mut state.ui);
    }

    fn view_mut(&mut self, key: i32) -> Option<&mut View> {
        match key {
            DRAFT => self.draft.as_mut().and_then(|(_, v)| v.as_mut()),
            id => self.views.iter_mut().find(|(v, _)| *v == id).map(|(_, v)| v),
        }
    }
}

impl Module<Client> for VariableLeaderboards {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let mut out = Vec::new();
        match name {
            "RoomEntryInfo" => {
                if let Ok(info) = RoomEntryInfo::parse(r) {
                    self.boards.on_room_entry(info.room_id, &mut out);
                }
            }
            "VariableLeaderboardSnapshot" => {
                match VariableLeaderboardSnapshot::parse(r) {
                    Ok(Some(snapshot)) => self.boards.on_snapshot(snapshot, &mut out),
                    Ok(None) => {}
                    Err(e) => log::warn!("leaderboard snapshot: {e}"),
                }
            }
            "VariableLeaderboardChunkUpdate" => {
                match VariableLeaderboardChunkUpdate::parse(r) {
                    Ok(Some(chunk)) => self.boards.on_chunk(chunk, &mut out),
                    Ok(None) => {}
                    Err(e) => log::warn!("leaderboard rows: {e}"),
                }
            }
            _ => {}
        }
        send(ctx, out);
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if ctx.state.room.as_ref().is_some_and(|v| v.is_ready()) {
            let mut out = Vec::new();
            self.boards.bind_host(&mut out);
            send(ctx, out);
        }
        let revision = ctx.state.leaderboard_edit.as_ref().map(|e| e.revision);
        if revision != self.edit_revision {
            self.edit_revision = revision;
            self.apply_edit(ctx);
        }
        let now = ctx.time();
        if now - self.refreshed >= RELATIVE_TIME_REFRESH {
            self.refreshed = now;
            for overlay in self.boards.overlays_mut() {
                overlay.dirty = true;
            }
        }
        self.sync_views(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } | Event::Disconnected { .. } => self.clear(),
            Event::Press { x, y } => self.start_drag(ctx, x as i32, y as i32),
            Event::Release { .. } => self.drag = None,
            Event::Hover { x, y } => {
                self.drag_to(ctx, x as i32, y as i32);
                let mut changed = Vec::new();
                for (id, view) in &mut self.views {
                    view.window.hover(x as i32, y as i32, false);
                    let hovered = view.window.hit(x as i32, y as i32).and_then(|p| match view::classify(&p) {
                        Some(Action::Choice(i)) => Some(i),
                        _ => None,
                    });
                    if hovered != view.hovered_choice {
                        view.hovered_choice = hovered;
                        changed.push(*id);
                    }
                }
                for id in changed {
                    self.mark(id);
                }
            }
            Event::Click { x, y } => {
                let hit = self.views.iter().rev().find_map(|(id, view)| {
                    view.window
                        .accepts(&ctx.state.ui, x as i32, y as i32)
                        .then(|| view.window.hit(x as i32, y as i32))
                        .flatten()
                        .map(|p| (*id, p))
                });
                if let Some((id, action)) = hit.and_then(|(id, p)| view::classify(&p).map(|a| (id, a))) {
                    self.act(ctx, id, action);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        for at in 0..self.views.len() {
            let id = self.views[at].0;
            self.paint(ctx, frame, id);
        }
        if self.draft.is_some() {
            self.paint(ctx, frame, DRAFT);
        }
    }
}
