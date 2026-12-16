use framework::{Manifest, Module, ModuleDef};
use ui::skin::State;
use ui::window::Window;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const HEAD_CLEARANCE: i32 = 118;
const MAIN: [&str; 4] = ["change_looks", "dance", "expressions", "signs"];
const EXPRESSIONS: [&str; 7] = ["wave", "laugh", "blow", "jump", "idle", "sit", "stand"];
const DANCES: [&str; 6] = ["dance_stop", "dance_1", "dance_2", "dance_3", "dance_4", "back"];
const VIP: [&str; 3] = ["laugh", "blow", "jump"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Normal,
    Expressions,
    Dances,
}

const OTHER_USER: [&str; 6] = ["friend", "trade", "whisper", "respect", "ignore", "report"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Kind {
    #[default]
    Own,
    User,
    Bot,
}

#[derive(Default)]
pub struct AvatarMenu {
    window: Option<Window>,
    unit: Option<i32>,
    mode: Mode,
    kind: Kind,
}

impl ModuleDef<Client> for AvatarMenu {
    const MANIFEST: Manifest = Manifest::new("game_avatar_menu").describe("The own avatar context menu").deps(&["game_avatar"]).layer(90);
}

fn buttons(window: &Window) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(list) = window.root.children.first().and_then(|b| b.children.iter().find(|c| &*c.name == "buttons")) {
        names.extend(list.children.iter().map(|c| c.name.to_string()));
    }
    names
}

const LIST_PADDING: i32 = 22;
const BUBBLE_PADDING: i32 = 10;

fn fit(window: &mut Window) {
    let Some(border) = window.root.children.first_mut() else { return };
    let Some(list) = border.children.iter().find(|c| &*c.name == "buttons").map(|l| l.rect) else { return };
    border.rect.h = list.y + list.h + LIST_PADDING;
    let height = border.rect.h + BUBBLE_PADDING;
    window.root.rect.h = height;
}

fn disable_vip(window: &mut Window, vip: bool) {
    if vip {
        return;
    }
    for name in VIP {
        if let Some(b) = window.node_mut(name).and_then(|n| n.children.first_mut()) {
            b.state = State::Disabled;
        }
    }
}

impl AvatarMenu {
    fn configure(&mut self, ctx: &Ctx) {
        let Some(window) = self.window.as_mut() else { return };
        let unit = self.unit.and_then(|i| ctx.state.units.get(i));
        let posture = unit.and_then(|u| u.posture.clone());
        let name = unit.map(|u| u.info.name.clone()).unwrap_or_default();
        window.caption("name", name);
        for b in buttons(window) {
            window.show(&b, false);
        }
        let shown: Vec<&str> = match (self.kind, self.mode) {
            (Kind::User, _) => OTHER_USER.to_vec(),
            (Kind::Bot, _) => Vec::new(),
            (Kind::Own, mode) => match mode {
                Mode::Normal => MAIN.to_vec(),
                Mode::Dances => DANCES.to_vec(),
                Mode::Expressions => {
                    let mut list: Vec<&str> = EXPRESSIONS.iter().copied().filter(|b| !matches!(*b, "sit" | "stand")).collect();
                    list.push(if posture.as_deref() == Some("sit") { "stand" } else { "sit" });
                    list.push("back");
                    list
                }
            },
        };
        for b in shown {
            window.show(b, true);
        }
        let respect = ctx.state.me.as_ref().map_or(0, |m| m.respect_left);
        if let Some(label) = window.node_mut("respect").and_then(|n| n.find_mut("label")) {
            label.caption = label.caption.replace("%count%", &respect.to_string());
        }
        window.show("respect", self.kind != Kind::User || respect > 0);
        window.arrange();
        fit(window);
        disable_vip(window, ctx.state.me.as_ref().is_some_and(|m| m.has_vip()));
    }

    fn act(&mut self, ctx: &mut Ctx, button: &str) {
        let expression = |n: i32| {
            move |w: &mut proto::wire::Writer| {
                w.int(n);
            }
        };
        match button {
            "expressions" => self.mode = Mode::Expressions,
            "dance" => self.mode = Mode::Dances,
            "back" => self.mode = Mode::Normal,
            "wave" => ctx.send("AvatarExpression", expression(1)),
            "blow" => ctx.send("AvatarExpression", expression(2)),
            "laugh" => ctx.send("AvatarExpression", expression(3)),
            "idle" => ctx.send("AvatarExpression", expression(5)),
            "jump" => ctx.send("AvatarExpression", expression(6)),
            "sit" => ctx.send("ChangePosture", expression(1)),
            "stand" => ctx.send("ChangePosture", expression(0)),
            "dance_stop" => ctx.send("Dance", expression(0)),
            d if d.starts_with("dance_") => ctx.send("Dance", expression(d[6..].parse().unwrap_or(1))),
            _ => return,
        }
        if !matches!(button, "expressions" | "dance" | "back") {
            self.close(ctx);
        } else {
            self.configure(ctx);
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.window = None;
        self.unit = None;
        self.mode = Mode::Normal;
        if matches!(ctx.state.selected, Some(Target::Unit(_))) {
            ctx.state.selected = None;
        }
    }
}

impl Module<Client> for AvatarMenu {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Selected(Some(Target::Unit(index))) => {
                let own = ctx.state.me.as_ref().map(|m| m.id);
                let Some(unit) = ctx.state.units.get(index) else { return };
                self.kind = match unit.info.kind {
                    _ if Some(unit.info.web_id) == own => Kind::Own,
                    proto::messages::UnitKind::User => Kind::User,
                    _ => Kind::Bot,
                };
                let Some(boot) = ctx.state.boot.as_ref() else { return };
                let layout = if self.kind == Kind::Own { &boot.content.ui.own_avatar_menu } else { &boot.content.ui.avatar_menu };
                self.window = Some(Window::new(layout.root.clone()));
                self.unit = Some(index);
                self.mode = Mode::Normal;
                self.configure(ctx);
            }
            Event::Selected(_) | Event::RoomEntered { .. } => self.close(ctx),
            Event::Hover { x, y } => {
                let vip = ctx.state.me.as_ref().is_some_and(|m| m.has_vip());
                if let Some(w) = self.window.as_mut() {
                    w.hover(x as i32, y as i32, false);
                    disable_vip(w, vip);
                }
            }
            Event::Click { x, y } => {
                let Some(path) = self.window.as_ref().and_then(|w| w.hit(x as i32, y as i32)) else { return };
                let vip = ctx.state.me.as_ref().is_some_and(|m| m.has_vip());
                if let Some(button) = path.iter().rev().nth(1).cloned()
                    && (vip || !VIP.contains(&button.as_str()))
                {
                    self.act(ctx, &button);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(window), Some(index), Some(view), Some(boot)) =
            (self.window.as_mut(), self.unit, state.room.as_ref(), state.boot.as_ref())
        else {
            return;
        };
        let Some(unit) = state.units.get(index) else { return };
        let Some((sx, sy, _)) = view.screen(unit.motion.position()) else { return };
        let center = state.screen.center();
        let zoom = state.screen.room_zoom as f32;
        let (ax, ay) = (center[0] + sx as f32 * zoom, center[1] + sy as f32 * zoom);
        let b = window.root.rect;
        window.origin = ((ax as i32) - b.x - b.w / 2, (ay as i32) - HEAD_CLEARANCE * zoom as i32 - b.y - b.h);
        WindowPainter { ui: &boot.content.ui, assets: &mut state.assets, text: &mut state.text, out: &mut frame.overlay }
            .window(window, &mut state.ui_rects);
    }
}
