pub(super) mod data;
mod preview;
mod view;
mod views;

use assets::gamedata::{Gamedata, base_class};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RecolorFurniture, RecolorUpdate, parse_furni_recolor_update};
use proto::wire::Reader;
use room::furni::recolor_of;

use self::preview::{Preview, Subject};
use self::view::{Click, PREVIEWS, RecolorView, SCOPE};
use super::actions;
use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::imaging::recolor_palette::palette;
use crate::windows::WindowPainter;
use crate::windows::dropdown::DropPopup;

const NAME: &str = "game_furni_recolor";
const RECOLORABLE_LOGIC: &str = "furniture_recolorable";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    OnlyThisOne = 0,
    SameColor = 1,
    SameKind = 2,
    SameKindAndColor = 3,
}

struct Open {
    furni_id: i32,
    subject: Subject,
    view: RecolorView,
    original: Preview,
    recolored: Preview,
    pending: Option<u32>,
    stale_room_colors: bool,
}

#[derive(Default)]
pub struct Recolor {
    open: Option<Open>,
}

impl ModuleDef<Client> for Recolor {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Recolouring window of the building block furni")
        .deps(&["game_furni"])
        .packets(&["FurniRecolorUpdate"])
        .layer(97);
}

fn has_rights(state: &State) -> bool {
    !state.is_play_testing() && actions::controls_room(state)
}

pub fn color_of(state: &State, furni_id: i32) -> Option<u32> {
    let furni = state.furni.floor.get(&furni_id)?;
    (actions::logic_of(state, furni_id) == Some(RECOLORABLE_LOGIC)).then(|| recolor_of(&furni.object.data.values))
}

pub fn palette_of(state: &State, furni_id: i32) -> Vec<u32> {
    let furni = state.furni.floor.get(&furni_id).filter(|_| color_of(state, furni_id).is_some());
    let (Some(furni), Some(boot)) = (furni, state.boot.as_ref()) else { return Vec::new() };
    palette(&boot.gamedata.variables, &class_of(&boot.gamedata, furni.object.type_id))
}

pub fn paint(ctx: &mut Ctx, furni_id: i32, scope: Scope, color: u32) {
    if has_rights(ctx.state) && palette_of(ctx.state, furni_id).contains(&color) {
        ctx.post(&RecolorFurniture { furni_id, scope: scope as i32, color });
    }
}

pub fn takes(state: &State, class: &str, color: u32) -> bool {
    let model = state.assets.peek(base_class(class)).and_then(|loaded| loaded.library.furni.as_ref());
    let is_block = model.is_some_and(|model| &*model.logic_type == RECOLORABLE_LOGIC);
    is_block && state.boot.as_ref().is_some_and(|boot| palette(&boot.gamedata.variables, class).contains(&color))
}

fn class_of(gamedata: &Gamedata, type_id: i32) -> Box<str> {
    gamedata.furnidata.floor(type_id).map(|data| data.classname.clone()).unwrap_or_default()
}

fn room_colors(state: &State, view: &RecolorView) -> Vec<u32> {
    let mut colors: Vec<u32> = state.furni.floor.keys().filter_map(|&id| color_of(state, id)).filter(|&color| view.allows(color)).collect();
    colors.sort_unstable();
    colors.dedup();
    colors
}

impl Open {
    fn is_shown(&self) -> bool {
        self.view.dialog.window.visible
    }

    fn select(&mut self, color: u32) {
        self.view.select(color);
        self.recolored.show(&self.subject, color);
    }

    fn apply(&mut self, ctx: &mut Ctx) {
        let color = self.view.color;
        if !self.view.allows(color) {
            return;
        }
        if !has_rights(ctx.state) || !ctx.state.furni.floor.contains_key(&self.furni_id) {
            return self.view.hide();
        }
        let Some(scope) = self.view.scope() else { return };
        self.pending = Some(color);
        ctx.post(&RecolorFurniture { furni_id: self.furni_id, scope, color });
    }

    fn received(&mut self, updates: &[RecolorUpdate]) {
        let Some(pending) = self.pending else { return };
        let applied = |update: &RecolorUpdate| {
            let color = (i32::from(update.red) << 16) | (i32::from(update.green) << 8) | i32::from(update.blue);
            color as u32 == pending && update.furni_ids.contains(&self.furni_id)
        };
        if updates.iter().any(applied) {
            self.pending = None;
            self.original.show(&self.subject, pending);
            self.stale_room_colors = true;
        }
    }

    fn click(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close => self.view.hide(),
            Click::Apply => self.apply(ctx),
            Click::Color(color) => self.select(color),
            Click::Scope => {
                if let Some(boot) = ctx.state.boot.as_ref() {
                    let (window, desktop) = (&self.view.dialog.window, ctx.state.ui.desktop);
                    self.view.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, window, SCOPE, desktop);
                }
            }
        }
    }

    fn pick_scope(&mut self, event: &Event) -> bool {
        let Some(popup) = self.view.popup.as_mut() else { return false };
        match *event {
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let (picked, inside) = (popup.picked(x, y), popup.window.contains(x, y));
                self.view.popup = None;
                if let Some(index) = picked {
                    self.view.set_scope(index);
                }
                inside
            }
            _ => false,
        }
    }
}

impl Recolor {
    fn show(&mut self, state: &mut State, furni_id: i32) {
        if !has_rights(state) {
            return;
        }
        let (Some(boot), Some(color)) = (state.boot.clone(), color_of(state, furni_id)) else { return };
        let Some(furni) = state.furni.floor.get(&furni_id) else { return };
        let subject = Subject::of(furni);
        let colors = palette_of(state, furni_id);
        let view = match self.open.take() {
            Some(open) => open.view,
            None => {
                let (window, template) = view::build(&boot.content.ui.furni_dialogs.recolor);
                RecolorView::new(Dialog::centered(window, state), template)
            }
        };
        let open = self.open.insert(Open {
            furni_id,
            subject,
            view,
            original: Preview::default(),
            recolored: Preview::default(),
            pending: None,
            stale_room_colors: false,
        });
        open.view.set_palette(&colors);
        let used = room_colors(state, &open.view);
        open.view.set_room_colors(&used);
        open.original.show(&open.subject, color);
        open.select(color);
        open.view.reset();
        state.ui.activate(open.view.dialog.window.id());
    }
}

impl Module<Client> for Recolor {
    fn packet(&mut self, _: &mut Ctx, name: &str, r: &mut Reader) {
        let Some(open) = self.open.as_mut() else { return };
        match parse_furni_recolor_update(r) {
            Ok(updates) => open.received(&updates),
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::Recolor } => return self.show(ctx.state, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => return self.open = None,
            _ => {}
        }
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        if open.pick_scope(event) {
            return;
        }
        let click = open.view.dialog.clicked(&ctx.state.ui, event).and_then(|path| open.view.classify(&path));
        if let Some(click) = click {
            open.click(ctx, click);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        if !ctx.state.furni.floor.contains_key(&open.furni_id) {
            return open.view.hide();
        }
        if std::mem::take(&mut open.stale_room_colors) {
            let used = room_colors(ctx.state, &open.view);
            open.view.set_room_colors(&used);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        open.original.paint(state, &open.subject);
        open.recolored.paint(state, &open.subject);
        let Some(boot) = state.boot.as_ref() else { return };
        let bitmaps = [(PREVIEWS[0], open.original.quads()), (PREVIEWS[1], open.recolored.quads())];
        let mut painter =
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&bitmaps);
        painter.window(&mut open.view.dialog.window, &mut state.ui);
        if let Some(popup) = open.view.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
