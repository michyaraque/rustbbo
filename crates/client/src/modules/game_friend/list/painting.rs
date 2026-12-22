use render::{Clip, Quad};
use ui::window::Window;

use super::input::LIST;
use super::measure::Measurer;
use super::model::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH};
use super::notices::variable;
use super::view::{self, Built, Input, Options, Portrait};
use super::{DEFAULT_LOCATION, EMBEDDED_MINIMAIL, FriendList};
use crate::host::Ctx;
use crate::imaging::group_badge;
use crate::imaging::portrait::Faces;

const LIST_FACE_SIZE: i32 = 20;

impl FriendList {
    fn options(ctx: &Ctx) -> Options {
        let spaweb = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get("spaweb")).and_then(|v| v.parse::<i32>().ok());
        Options {
            select_all: variable(ctx, "friend_list.select_all.enabled"),
            relationships: variable(ctx, "relationship.status.enabled"),
            persisted_messages: variable(ctx, "friend_list.persistent_message_status.enabled"),
            category_management: variable(ctx, "friendship.category.management.enabled") && spaweb != Some(1),
            embedded_minimail: variable(ctx, EMBEDDED_MINIMAIL),
        }
    }

    pub(super) fn rebuild(&mut self, ctx: &mut Ctx) {
        self.chooser = None;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let options = Self::options(ctx);
        let me = ctx.state.me.as_ref().map_or(0, |m| m.id);
        if let Some(scroll) = self.window.as_ref().and_then(|w| w.root.find(LIST)).map(|l| l.scroll) {
            self.scroll = scroll;
        }
        let state = &mut *ctx.state;
        let mut measure = Measurer { ui, text: &mut state.text, assets: &mut state.assets, texts: &boot.gamedata.texts };
        let input = Input {
            tabs: &self.tabs,
            friends: &mut self.friends,
            requests: &self.requests,
            search: &self.search,
            filter_field: self.filter_field.as_ref(),
            filter: &self.filter,
            query: &self.query,
            me,
            options,
            info: &self.info,
            scroll: self.scroll,
        };
        let Built { root, faces, complete } = view::build(&ui.friend_list, input, &mut measure);
        let mut window = match self.window.take() {
            Some(mut window) => {
                window.replace_root(root);
                window
            }
            None => Window::new(root),
        };
        if complete && !self.prepared {
            self.prepared = true;
            self.tabs.resize((DEFAULT_WINDOW_WIDTH - window.root.rect.w, DEFAULT_WINDOW_HEIGHT - window.root.rect.h));
            self.window = Some(window);
            return self.rebuild(ctx);
        }
        window.set_scalable(self.tabs.selected().is_some());
        window.origin = self.origin.unwrap_or((DEFAULT_LOCATION.0 - window.root.rect.x, DEFAULT_LOCATION.1 - window.root.rect.y));
        self.origin = Some(window.origin);
        crate::windows::autosize(&mut window, ui, &mut state.text);
        if let Some(row) = self.hovered_row.as_deref() {
            view::hover_eye(&mut window.root, row, true);
        }
        self.window = Some(window);
        self.faces = faces;
        self.face_quads.retain(|slot, _| self.faces.iter().any(|f| f.slot == *slot));
        self.dirty = !complete;
    }

    pub(super) fn draw_faces(&mut self, ctx: &mut Ctx) {
        let Some(window) = self.window.as_ref() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(view) = window.rect_of(LIST) else { return };
        for face in &self.faces {
            if let Portrait::GroupBadge(code) = &face.portrait {
                group_badge::ensure(ctx, code);
            }
        }
        let state = &mut *ctx.state;
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        for face in &self.faces {
            let Some(dest) = window.rect_of(&face.slot) else { continue };
            let local = view.intersect(dest);
            if local.w <= 0 || local.h <= 0 {
                continue;
            }
            let quads = self.face_quads.entry(face.slot.clone()).or_default();
            let image = match &face.portrait {
                Portrait::Avatar(figure) => {
                    faces.user_face(&mut self.composer, &mut state.compositions, figure, |crop| crop.centred_rows(LIST_FACE_SIZE))
                }
                Portrait::GroupBadge(code) => group_badge::image_for(faces.assets, &state.social, code, true),
            };
            quads.clear();
            quads.extend(image.map(|image| Quad::sprite(image, 0.0, 0.0, false)));
            let clip = ui::skin::Rect::new(local.x - dest.x, local.y - dest.y, local.w, local.h).intersect(ui::skin::Rect::new(
                0,
                0,
                LIST_FACE_SIZE,
                LIST_FACE_SIZE,
            ));
            for q in quads.iter_mut() {
                *q = q.clip(Clip::Rect { x: clip.x as f32, y: clip.y as f32, w: clip.w as f32, h: clip.h as f32 });
            }
        }
    }
}
