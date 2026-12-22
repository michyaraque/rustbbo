mod menu;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;

use self::menu::{AreaMenu, Row};
use super::{Kind, allowed, choose, entries, exists};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};

const VIEW: &str = "furni_area_menu";
const ENABLED: &str = "overlapping.furni.selector.desktop.enabled";
const CLOSES_AFTER_CLICK: &str = "overlapping.furni.selector.closeafterclick.desktop.enabled";
const BLOCKED_USER: &str = "infostand.blocked_user";
const TOLERANCE_PER_SCALE: f64 = 0.2;

#[derive(Default)]
pub struct FurniAreaMenu {
    menu: Option<AreaMenu>,
}

impl ModuleDef<Client> for FurniAreaMenu {
    const MANIFEST: Manifest = Manifest::new("game_room_chooser_area")
        .views(views::VIEWS)
        .describe("Menu of the overlapping furni and users under the pointer")
        .deps(&["game_room_chooser"])
        .autoload(51)
        .layer(152)
        .packets(&["ConfigurationItemStates"]);
}

fn enabled(state: &State, key: &str) -> bool {
    let Some(boot) = state.boot.as_ref() else { return false };
    let variables = &boot.gamedata.variables;
    variables.get(key).is_none() || variables.boolean(key)
}

fn targets_at(state: &State, x: f32, y: f32) -> Vec<Target> {
    let (Some(masks), Some(room)) = (state.assets.masks.as_ref(), state.room.as_ref()) else { return Vec::new() };
    let radius = (room.geometry.scale() * TOLERANCE_PER_SCALE).round() as i32;
    let (px, py) = state.screen.unzoom(x, y);
    let mut found: Vec<Target> = Vec::new();
    for hit in state.hits.from_nearest(|hit| masks.near(hit, px, py, radius)) {
        if !found.contains(&hit.target) {
            found.push(hit.target);
        }
    }
    found
}

fn row(state: &State, target: Target, users: bool) -> Option<Row> {
    let gamedata = &state.boot.as_ref()?.gamedata;
    let blocked = match target {
        Target::Unit(_) if !users => return None,
        Target::Unit(index) => state.units.get(index).is_some_and(|unit| state.social.is_blocked(unit.info.web_id)),
        Target::Furni(id) | Target::WallItem(id) if id <= 0 => return None,
        _ => false,
    };
    if blocked {
        return Some(Row::blocked(target, gamedata.texts.get(BLOCKED_USER)?));
    }
    Some(Row::new(target, entries::name(state, gamedata, target)?))
}

impl FurniAreaMenu {
    fn open(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        if ctx.state.room.is_none() || ctx.state.over_ui(x, y) || ctx.state.placing.is_some() || !enabled(ctx.state, ENABLED) {
            return;
        }
        self.close(ctx);
        let users = allowed(Kind::Users, ctx.state);
        let rows: Vec<Row> = targets_at(ctx.state, x, y).into_iter().filter_map(|target| row(ctx.state, target, users)).collect();
        if rows.is_empty() {
            return;
        }
        let Some(root) = ctx.state.instantiate(VIEW) else { return };
        self.menu = AreaMenu::new(root, rows, (x as i32, y as i32), ctx.state.screen.size());
        if let Some(menu) = self.menu.as_ref() {
            ctx.state.ui.activate(menu.window.id());
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.unhover(ctx);
        self.menu = None;
    }

    fn unhover(&mut self, ctx: &mut Ctx) {
        let left = self.menu.as_mut().and_then(|menu| menu.hover(None));
        ctx.state.chooser.hovered.take_if(|hovered| Some(*hovered) == left);
    }

    fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(menu) = self.menu.as_mut() else { return };
        let over = menu.row_at(&ctx.state.ui, x, y);
        if over == menu.hovered() {
            return;
        }
        let left = menu.hover(over);
        match over {
            Some(_) => ctx.state.chooser.hovered = over,
            None => {
                ctx.state.chooser.hovered.take_if(|hovered| Some(*hovered) == left);
            }
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(target) = self.menu.as_ref().and_then(|menu| menu.row_at(&ctx.state.ui, x, y)) else { return };
        self.unhover(ctx);
        if enabled(ctx.state, CLOSES_AFTER_CLICK) {
            self.menu = None;
        }
        if !matches!(target, Target::Unit(_)) || allowed(Kind::Users, ctx.state) {
            choose(ctx, target);
        }
    }
}

impl Module<Client> for FurniAreaMenu {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, _: &mut Reader) {
        if !allowed(Kind::Users, ctx.state) {
            self.close(ctx);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RightClick { x, y } = *event {
            return self.open(ctx, x, y);
        }
        if self.menu.is_none() {
            return;
        }
        match *event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } | Event::RoomEntered { .. } | Event::OpenChooser(Kind::Furni) => {
                self.close(ctx)
            }
            Event::Press { x, y } if !ctx.state.over_ui(x, y) => self.close(ctx),
            Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Wheel { steps, x, y } => {
                let scrolled = self.menu.as_mut().is_some_and(|menu| menu.scroll(&ctx.state.ui, steps, x as i32, y as i32));
                if scrolled {
                    self.unhover(ctx);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(menu) = self.menu.as_mut() else { return };
        if !menu.has_lost(|target| !exists(ctx.state, target)) {
            return;
        }
        self.unhover(ctx);
        let screen = ctx.state.screen.size();
        let emptied = self.menu.as_mut().is_some_and(|menu| !menu.keep(screen, |target| exists(ctx.state, target)));
        if emptied {
            self.menu = None;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(menu) = self.menu.as_mut() {
            menu.draw(ctx.state, frame);
        }
    }
}
