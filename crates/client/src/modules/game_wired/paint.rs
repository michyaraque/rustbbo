use avatar::compose::{Portrait, Scale};
use avatar::figure::parse_figure;
use render::Quad;
use ui::window::{Pointer, Window};

use super::client_env::ClientEnv;
use super::form::{self, Control, ControlId};
use super::hit::Hit;
use super::layout::{self, Layouter};
use super::style::WiredStyle;
use super::surfaces::{Placement, scroll_offset, set_scroll_offset};
use super::{Wired, fx_preview, glow};
use crate::host::{Ctx, Frame};
use crate::imaging::portrait::Faces;
use crate::windows::{WindowPainter, copying};

const AVATAR_DEFAULT_FIGURE: &str = "hd-180-1.ch-210-66.lg-270-82.sh-290-81";
const AVATAR_PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: 3, head_only: false };
const SCROLL_HEIGHT_DIVISOR: f32 = 1.8;

impl Wired {
    pub(super) fn paint(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(editor) = self.editor.as_ref() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let permissions = self.permissions(ctx);
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let screen = state.screen.size();
        let screen_resolution = state.screen.resolution();
        let rebuild = self.dirty || self.window.is_none();
        let avatars: Vec<(ControlId, String)> = editor
            .form
            .controls
            .iter()
            .enumerate()
            .filter_map(|(i, control)| match control {
                Control::Avatar(avatar) => Some((ControlId(i), avatar.figure.clone())),
                _ => None,
            })
            .collect();
        let mut env = ClientEnv {
            ui,
            text: &mut state.text,
            assets: &mut state.assets,
            texts: &boot.gamedata.texts,
            views: &mut state.views,
            pending: false,
        };
        let mut extras = None;
        if rebuild {
            let kind = editor.form.style;
            let style = WiredStyle::new(kind, kind.template(&ui.wired_styles))
                .with_value_icons(&ui.wired_value_icons.root)
                .with_scroll_list(&ui.wired_scroll_list.root)
                .with_hierarchy(&ui.hierarchical_dropdown.root);
            let mut layouter = Layouter::new(style, &mut env, &editor.form, self.focused);
            let scroll = editor.scrolling().then(|| layout::Scroll::up_to((screen_resolution.1 as f32 / SCROLL_HEIGHT_DIVISOR) as i32));
            let root = layouter.frame(&editor.form.blocks, editor.width_modifier(), scroll);
            let origin = match (self.window.as_ref(), self.saved_position) {
                (Some(w), _) => w.origin,
                (None, Some(saved)) => saved,
                (None, None) => ((screen.0 - root.rect.w) / 2, (screen.1 - root.rect.h) / 2),
            };
            let scrolled = self.window.as_ref().map_or(0, scroll_offset);
            let mut window = Window::new(root);
            window.origin = origin;
            if scrolled > 0 {
                set_scroll_offset(&mut window, scrolled);
            }
            self.window = Some(window);
            let count = editor.form.detached.len();
            self.detached.resize_with(count, || None);
            self.placements.resize(count, None);
            for (i, d) in editor.form.detached.iter().enumerate() {
                if !d.visible {
                    if let Some(w) = self.detached[i].take() {
                        self.placements[i] = Some(Placement::of(&w));
                    }
                    continue;
                }
                let root = layouter.detached(d);
                let centre = Placement { origin: ((screen.0 - root.rect.w) / 2, (screen.1 - root.rect.h) / 2), scroll: 0 };
                let placement =
                    self.detached[i].as_ref().map(Placement::of).or(self.placements[i].filter(|_| !d.recentered)).unwrap_or(centre);
                let mut window = Window::new(root);
                window.origin = placement.origin;
                if placement.scroll > 0 {
                    set_scroll_offset(&mut window, placement.scroll);
                }
                self.detached[i] = Some(window);
            }
            extras = Some((std::mem::take(&mut layouter.glows), std::mem::take(&mut layouter.headers)));
        }
        if self.menu_open && (rebuild || self.menu_window.is_none()) {
            let anchor = self.window.as_ref().and_then(|w| w.rect_of(&Hit::Menu.name()));
            let mut window = Window::new(self.menu.build(
                &WiredStyle::new(editor.form.style, editor.form.style.template(&ui.wired_styles)),
                &mut env,
                permissions,
            ));
            if let Some(a) = anchor {
                window.origin = (a.x, a.y + a.h);
            }
            self.menu_window = Some(window);
        }
        let pending = env.pending;
        self.dirty = pending;
        if let Some((glows, headers)) = extras {
            self.glows = glows;
            let texts = |k: &str| boot.gamedata.texts.get(k).unwrap_or_default();
            if let Some(editor) = self.editor.as_mut() {
                for (i, control) in editor.form.controls.iter_mut().enumerate() {
                    if let form::Control::Value(v) = control {
                        v.picker.set_header(headers.iter().find(|(id, _)| id.0 == i).map(|(_, n)| n.clone()));
                        if v.picker.is_expanded() {
                            v.picker.rebuild_popup(&texts);
                        }
                    }
                }
            }
        }
        let mut bitmaps = glow::bitmaps(&self.glows, ui, &mut state.assets, &mut state.compositions);
        bitmaps.extend(self.message_preview.bitmap(&boot, state));
        if !avatars.is_empty() {
            let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
            for (id, figure) in avatars {
                let empty = figure.is_empty();
                let parsed = parse_figure(if empty { AVATAR_DEFAULT_FIGURE } else { &figure });
                let mut quads = Vec::new();
                if let Some(tex) = faces.avatar_image(&mut self.composer, &mut state.compositions, &parsed, AVATAR_PORTRAIT, false, None) {
                    let quad = Quad::sprite(tex, 0.0, 0.0, false);
                    quads.push(if empty { quad.greyscale() } else { quad });
                }
                bitmaps.push((id.avatar_slot(), quads));
            }
        }
        let mut floor_bitmap = std::mem::take(&mut self.floor_bitmap);
        if let Some(editor) = self.editor.as_ref() {
            self.pack_icons.bitmaps(&editor.form, &self.detached, ui, &boot.gamedata, &mut state.assets, &mut bitmaps);
            let previews = editor.form.controls.iter().enumerate().filter(|(_, c)| matches!(c, Control::FxPreview(_)));
            bitmaps.extend(previews.map(|(i, _)| (fx_preview::slot(ControlId(i)), self.fx_player.quads())));
            floor_bitmap.refresh(&editor.form, ui, &mut state.assets, state.screen.white);
        }
        let named: Vec<(&str, &[Quad])> = bitmaps.iter().map(|(n, q)| (n.as_str(), q.as_slice())).chain(floor_bitmap.named()).collect();
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&named);
        let detached = self.detached.iter_mut().flatten();
        for window in [self.window.as_mut()].into_iter().flatten().chain(detached).chain(
            [self.menu_window.as_mut(), self.mode_menu.as_mut().map(|m| &mut m.window), self.hierarchy_popup.as_mut().map(|(_, w)| w)]
                .into_iter()
                .flatten(),
        ) {
            painter.window(window, &mut state.ui);
        }
        let pointed = self.window.as_ref().filter(|window| state.ui.topmost(window.id(), state.ui.mouse.0, state.ui.mouse.1));
        if let Some(window) = pointed
            && copying::light(ui, painter.text, window, state.ui.mouse, painter.out)
        {
            state.ui.point(window.id(), Pointer::Hand);
        }
        if let Some(popup) = self.popup_picker().and_then(|p| p.popup.as_mut()) {
            painter.window(popup, &mut state.ui);
        }
        if let Some(c) = self.confirm.as_mut() {
            if !c.placed {
                crate::windows::autosize(&mut c.window, ui, painter.text);
                c.window.center(screen);
                c.placed = true;
            }
            painter.window(&mut c.window, &mut state.ui);
        }
        self.floor_bitmap = floor_bitmap;
    }
}
