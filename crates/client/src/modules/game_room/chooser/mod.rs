pub mod area;
mod entries;
mod panel;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;

pub use self::entries::Kind;
use self::panel::{Click, Panel};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Focus, Frame, LockedWindow, State};

const NAME: &str = "game_room_chooser";
const ROOM_CONTROLLER: i32 = 1;
const WHEEL_STEP: i32 = 20;

#[derive(Default)]
pub struct RoomChooser {
    panels: Vec<Panel>,
    hovered: Option<Target>,
}

impl ModuleDef<Client> for RoomChooser {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Lists of the users and the furni of the room")
        .deps(&["game_room", "game_furni", "game_avatar"])
        .autoload(50)
        .layer(152)
        .packets(&["ConfigurationItemStates"]);
}

fn allowed(kind: Kind, state: &State) -> bool {
    let window = match kind {
        Kind::Users => LockedWindow::UserList,
        Kind::Furni => LockedWindow::FurniList,
    };
    let controller = state.controller_level() >= ROOM_CONTROLLER || state.unlocked_windows.contains(window);
    let Some(room) = state.room.as_ref() else { return false };
    match kind {
        Kind::Users => controller || !room.chooser_disabled,
        Kind::Furni => controller || state.me.as_ref().is_some_and(|me| me.ambassador),
    }
}

fn exists(state: &State, target: Target) -> bool {
    match target {
        Target::Unit(index) => state.units.get(index).is_some(),
        Target::Furni(id) => state.furni.floor.contains_key(&id),
        Target::WallItem(id) => state.furni.wall.contains_key(&id),
    }
}

fn now(ctx: &Ctx) -> f64 {
    ctx.time() * 1000.0
}

fn choose(ctx: &mut Ctx, target: Target) {
    ctx.state.selected = Some(target);
    ctx.emit(Event::Selected(Some(target)));
    ctx.state.chooser.chosen = Some(target).filter(|target| !matches!(target, Target::Unit(_)) && exists(ctx.state, *target));
}

impl RoomChooser {
    fn open(&mut self, ctx: &mut Ctx, kind: Kind) {
        if !allowed(kind, ctx.state) {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some(panel) = self.panels.iter_mut().find(|panel| panel.kind == kind) {
            return panel.raise();
        }
        self.panels.push(Panel::new(kind, &boot.content.ui, &boot.gamedata.texts, ctx.state.screen.size()));
        self.refresh(ctx);
    }

    fn refresh(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        for panel in &mut self.panels {
            let fingerprint = entries::fingerprint(panel.kind, ctx.state);
            if panel.fingerprint != fingerprint {
                panel.fingerprint = fingerprint;
                panel.set_entries(&boot.gamedata, entries::list(panel.kind, ctx.state, &boot.gamedata), now(ctx));
            }
        }
    }

    fn close(&mut self, ctx: &mut Ctx, kind: Kind) {
        self.panels.retain(|panel| panel.kind != kind);
        ctx.state.focus.take_if(|focus| focus.is(NAME, kind.search_field()) || focus.is(NAME, kind.cell_field()));
        ctx.state.chooser.hovered = None;
        if kind == Kind::Furni {
            ctx.state.chooser.chosen = None;
        }
    }

    fn close_all(&mut self, ctx: &mut Ctx) {
        for kind in [Kind::Users, Kind::Furni] {
            self.close(ctx, kind);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        for panel in &mut self.panels {
            if let Some(changed) = panel.pick(x, y) {
                if changed {
                    panel.filter(&boot.gamedata.texts, now(ctx));
                }
                return;
            }
        }
        let clicked = self.panels.iter().find_map(|panel| Some((panel.kind, panel.click(&ctx.state.ui, x, y)?)));
        let Some((kind, Some(click))) = clicked else { return };
        let Some(panel) = self.panels.iter_mut().find(|panel| panel.kind == kind) else { return };
        match click {
            Click::Close => self.close(ctx, kind),
            Click::Search => ctx.state.focus = Some(Focus::new(NAME, kind.search_field(), panel.text.clone())),
            Click::Clear => {
                panel.text.clear();
                if let Some(focus) = ctx.state.focus.as_mut().filter(|focus| focus.is(NAME, kind.search_field())) {
                    *focus = Focus::new(NAME, kind.search_field(), "");
                }
                panel.filter(&boot.gamedata.texts, now(ctx));
            }
            Click::Menu => panel.open_menu(&boot.content.ui, ctx.state),
        }
    }

    fn sync_focus(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let focus = ctx.state.focus.as_ref();
        for panel in &mut self.panels {
            let typed = focus.filter(|focus| focus.is(NAME, panel.kind.search_field())).map(|focus| focus.text.as_str());
            if panel.sync_input(typed) {
                panel.filter(&boot.gamedata.texts, now(ctx));
            }
            if !focus.is_some_and(|focus| focus.is(NAME, panel.kind.cell_field())) {
                panel.end_inspection();
            }
        }
    }
}

impl Module<Client> for RoomChooser {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, _: &mut Reader) {
        if !allowed(Kind::Users, ctx.state) {
            self.close(ctx, Kind::Users);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::OpenChooser(kind) => self.open(ctx, kind),
            Event::RoomLeft | Event::RoomSessionStarted { .. } | Event::RoomEntered { .. } => self.close_all(ctx),
            Event::Selected(target) if ctx.state.chooser.chosen != target => ctx.state.chooser.chosen = None,
            Event::Press { x, y } => {
                let ui = &ctx.state.ui;
                let chosen: Vec<Target> = self.panels.iter_mut().filter_map(|panel| panel.press(ui, x as i32, y as i32)).collect();
                for target in chosen {
                    choose(ctx, target);
                }
            }
            Event::Release { .. } => self.panels.iter_mut().for_each(|panel| panel.dialog.release()),
            Event::Hover { x, y } => {
                let ui = &ctx.state.ui;
                let hovered = self.panels.iter_mut().fold(None, |found, panel| panel.hover(ui, x as i32, y as i32).or(found));
                if hovered != self.hovered {
                    self.hovered = hovered;
                    ctx.state.chooser.hovered = hovered;
                }
            }
            Event::Wheel { steps, x, y } => {
                for panel in &mut self.panels {
                    panel.scroll(&ctx.state.ui, x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            Event::DoubleClick { x, y } => {
                for panel in &mut self.panels {
                    if let Some(text) = panel.inspect(&ctx.state.ui, x as i32, y as i32) {
                        ctx.state.focus = Some(Focus::new(NAME, panel.kind.cell_field(), text));
                    }
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if !self.panels.is_empty() {
            self.refresh(ctx);
            self.sync_focus(ctx);
        }
        let gone = |target: &mut Target| !exists(ctx.state, *target);
        let mut chooser = ctx.state.chooser;
        chooser.hovered.take_if(gone);
        chooser.chosen.take_if(gone);
        ctx.state.chooser = chooser;
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let now = now(ctx);
        for panel in &mut self.panels {
            panel.draw(&boot.content.ui, ctx.state, frame, now);
        }
    }
}
