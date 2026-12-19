mod board;
mod format;
mod overlay;
mod paging;
mod view;
mod views;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{GetExtendedProfile, RoomEntryInfo, VariableLeaderboardChunkUpdate, VariableLeaderboardSnapshot};
use proto::wire::Reader;
use render::Quad;

use self::board::{Leaderboards, Subscription};
use self::view::{Action, View};
use crate::host::{Client, Ctx, Event, Frame};
use crate::portrait::{Faces, face_crop};
use crate::windows::WindowPainter;

const NAME: &str = "game_wired_leaderboard";
const VIEW: &str = "variable_leaderboard_panel";
const BASE_GEOMETRY_SCALE: f64 = 64.0;
const FACE_DIRECTION: u8 = 2;
const FACE_ZOOM: f32 = 0.5;
const FACE_SIZE: i32 = 24;
const FACE: Portrait = Portrait { scale: Scale::Large, dir: FACE_DIRECTION, head_only: true };
const RELATIVE_TIME_REFRESH: f64 = 30.0;

#[derive(Default)]
pub struct VariableLeaderboards {
    boards: Leaderboards,
    views: Vec<(i32, View)>,
    faces: Vec<Vec<Quad>>,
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

impl VariableLeaderboards {
    fn clear(&mut self) {
        self.boards.clear();
        self.views.clear();
    }

    fn sync_views(&mut self, ctx: &mut Ctx) {
        self.views.retain(|(id, _)| self.boards.overlays().iter().any(|o| o.id() == *id));
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        for overlay in self.boards.overlays_mut() {
            let id = overlay.id();
            if !self.views.iter().any(|(v, _)| *v == id) {
                let Some(root) = state.views.root(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &[]) else { continue };
                self.views.push((id, View::new(root)));
                overlay.dirty = true;
            }
            if !std::mem::take(&mut overlay.dirty) {
                continue;
            }
            let Some((_, view)) = self.views.iter_mut().find(|(v, _)| *v == id) else { continue };
            let texts = &boot.gamedata.texts;
            view.present(overlay, &|key: &str| texts.get(key), now_ms());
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

    fn draw_faces(&mut self, ctx: &mut Ctx, at: usize) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let (_, view) = &self.views[at];
        self.faces.resize_with(view.figures.len(), Vec::new);
        for (quads, figure) in self.faces.iter_mut().zip(&view.figures) {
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
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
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
                if let Ok(Some(snapshot)) = VariableLeaderboardSnapshot::parse(r) {
                    self.boards.on_snapshot(snapshot, &mut out);
                }
            }
            "VariableLeaderboardChunkUpdate" => {
                if let Ok(Some(chunk)) = VariableLeaderboardChunkUpdate::parse(r) {
                    self.boards.on_chunk(chunk, &mut out);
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
            Event::RoomLeft | Event::Disconnected { .. } => self.clear(),
            Event::Hover { x, y } => {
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
            let Some(location) = self.boards.overlays().iter().find(|o| o.id() == id).map(|o| o.descriptor.location) else { continue };
            self.draw_faces(ctx, at);
            let state = &mut *ctx.state;
            let (Some(boot), Some(room)) = (state.boot.clone(), state.room.as_ref()) else { return };
            let tile = DVec3::new(location.tile_x as f64 + 0.5, location.tile_y as f64 + 0.5, 0.0);
            let Some((sx, sy, _)) = room.screen(tile) else { continue };
            let scale = room.geometry.scale() / BASE_GEOMETRY_SCALE;
            let center = state.screen.center();
            let anchor =
                (sx + center[0] as f64 + location.offset_x as f64 * scale, sy + center[1] as f64 - location.altitude as f64 * scale);
            let view = &mut self.views[at].1;
            let (w, h) = (view.window.root.rect.w as f64, view.window.root.rect.h as f64);
            view.window.origin = ((anchor.0 - w / 2.0).round() as i32, (anchor.1 - h).round() as i32);
            let names: Vec<String> = (0..self.faces.len()).map(view::face_slot).collect();
            let slots: Vec<(&str, &[Quad])> = names.iter().map(String::as_str).zip(self.faces.iter().map(Vec::as_slice)).collect();
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut view.window, &mut state.ui);
        }
    }
}
