mod views;

use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{CANT_CONNECT_BANNED, CANT_CONNECT_BLOCKED, CANT_CONNECT_FULL, CANT_CONNECT_QUEUE_ERROR, CantConnect, FlatAccess};
use proto::wire::Reader;
use ui::window::{Context, Window};

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_navigator_doorbell";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Asking,
    Waiting,
    NoAnswer,
}

pub fn alert_texts(c: &CantConnect) -> (String, String) {
    match c.reason {
        CANT_CONNECT_FULL => ("navigator.guestroomfull.title".into(), "navigator.guestroomfull.text".into()),
        CANT_CONNECT_QUEUE_ERROR => ("room.queue.error.title".into(), format!("room.queue.error.{}", c.parameter)),
        CANT_CONNECT_BANNED => ("navigator.banned.title".into(), "navigator.banned.text".into()),
        CANT_CONNECT_BLOCKED => ("navigator.blocked.title".into(), "navigator.blocked.text".into()),
        _ => ("room.queue.error.title".into(), "room.queue.error.title".into()),
    }
}

fn text(texts: &Variables, key: &str) -> String {
    texts.get(key).unwrap_or_else(|| key.to_string())
}

fn set_title(window: &mut Window, title: &str) {
    window.root.caption = title.to_string();
    if let Some(t) = window.root.find_tag_mut("_TITLE") {
        t.caption = title.to_string();
    }
}

struct Visitor {
    window: Window,
    room_id: i32,
    stage: Stage,
}

impl Visitor {
    fn render(&mut self, ui: &UiContent, cache: &mut TextCache, texts: &Variables) {
        let (info, cancel) = match self.stage {
            Stage::Asking => ("navigator.doorbell.info", "generic.cancel"),
            Stage::Waiting => ("navigator.doorbell.waiting", "navigator.doorbell.button.cancel.entering"),
            Stage::NoAnswer => ("navigator.doorbell.no.answer", "generic.cancel"),
        };
        self.window.caption("info", text(texts, info));
        if self.stage != Stage::NoAnswer {
            self.window.caption("cancel", text(texts, cancel));
        }
        self.window.show("ring", self.stage == Stage::Asking);
        crate::windows::autosize(&mut self.window, ui, cache);
        self.window.arrange();
        self.window.visible = true;
    }
}

#[derive(Default)]
pub struct Doorbell {
    visitor: Option<Visitor>,
    alert: Option<Window>,
    drag: Option<(bool, i32, i32)>,
}

impl ModuleDef<Client> for Doorbell {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Guest room doorbell and the room entry alerts")
        .deps(&["game_navigator"])
        .autoload(41)
        .layer(111)
        .packets(&["Doorbell", "FlatAccessible", "FlatAccessDenied", "CantConnect"]);
}

impl Doorbell {
    fn show(&mut self, ui: &UiContent, cache: &mut TextCache, texts: &Variables, room_id: i32, room_name: &str, screen: (i32, i32)) {
        let mut window = Window::new(ui.doorbell.visitor.root.clone()).in_context(Context::Popups);
        window.caption("room_name", room_name.to_string());
        window.center(screen);
        let mut visitor = Visitor { window, room_id, stage: Stage::Asking };
        visitor.render(ui, cache, texts);
        self.visitor = Some(visitor);
    }

    fn set_stage(&mut self, ctx: &mut Ctx, stage: Stage) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some(v) = self.visitor.as_mut() {
            v.stage = stage;
            v.render(&boot.content.ui, &mut ctx.state.text, &boot.gamedata.texts);
        }
    }

    fn show_alert(&mut self, ctx: &mut Ctx, title: &str, body: &str) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let mut window = Window::new(boot.content.ui.doorbell.alert.root.clone()).in_context(Context::Popups);
        set_title(&mut window, title);
        window.caption("body_text", body);
        crate::windows::autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        window.arrange();
        window.center(ctx.state.screen.size());
        self.alert = Some(window);
    }

    fn cant_connect(&mut self, ctx: &mut Ctx, c: &CantConnect) {
        if let Some(boot) = ctx.state.boot.clone() {
            let (title, body) = alert_texts(c);
            let texts = &boot.gamedata.texts;
            self.show_alert(ctx, &text(texts, &title), &text(texts, &body));
        }
        ctx.send("Quit", |_| {});
        ctx.state.room = None;
        ctx.emit(Event::RoomLeft);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(alert) = self.alert.as_ref()
            && alert.accepts(&ctx.state.ui, x, y)
        {
            let path = alert.hit(x, y).unwrap_or_default();
            if path.iter().any(|p| p == "ok" || p == "header_button_close") {
                self.alert = None;
            }
            return;
        }
        let Some(v) = self.visitor.as_mut() else { return };
        if !v.window.visible || !v.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let path = v.window.hit(x, y).unwrap_or_default();
        if path.iter().any(|p| p == "ring") && v.stage == Stage::Asking {
            let room = v.room_id;
            v.window.visible = false;
            crate::modules::game_navigator::open_room(ctx, room);
        } else if path.iter().any(|p| p == "cancel_region" || p == "header_button_close") {
            if v.stage == Stage::Waiting {
                ctx.send("Quit", |_| {});
            }
            self.visitor = None;
        }
    }

    fn windows(&mut self) -> impl Iterator<Item = (bool, &mut Window)> {
        self.visitor.as_mut().map(|v| (false, &mut v.window)).into_iter().chain(self.alert.as_mut().map(|a| (true, a)))
    }
}

impl Module<Client> for Doorbell {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "Doorbell" => {
                if r.string().is_ok_and(|n| n.is_empty()) && self.visitor.is_some() {
                    self.set_stage(ctx, Stage::Waiting);
                }
            }
            "FlatAccessible" => {
                if FlatAccess::parse_accessible(r).is_ok_and(|a| a.user_name.is_empty())
                    && let Some(v) = self.visitor.as_mut()
                {
                    v.window.visible = false;
                }
            }
            "FlatAccessDenied" => {
                if FlatAccess::parse_denied(r).is_ok_and(|a| a.user_name.is_empty()) && self.visitor.is_some() {
                    self.set_stage(ctx, Stage::NoAnswer);
                }
            }
            "CantConnect" => {
                if let Ok(c) = CantConnect::parse(r) {
                    self.cant_connect(ctx, &c);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::DoorbellRequested { room_id, room_name } => {
                if let Some(boot) = ctx.state.boot.clone() {
                    let screen = ctx.state.screen.size();
                    self.show(&boot.content.ui, &mut ctx.state.text, &boot.gamedata.texts, *room_id, room_name, screen);
                }
            }
            Event::NavigatorAlert { title, text } => self.show_alert(ctx, title, text),
            Event::RoomEntered { .. } => self.alert = None,
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Press { x, y } => {
                let (px, py) = (x as i32, y as i32);
                let ui = &ctx.state.ui;
                let hit = self.windows().find(|(_, w)| w.visible && w.accepts(ui, px, py) && w.drag_handle(px, py)).map(|(alert, w)| (alert, w.origin));
                if let Some((alert, origin)) = hit {
                    self.drag = Some((alert, px - origin.0, py - origin.1));
                }
            }
            Event::Release { .. } => self.drag = None,
            &Event::Hover { x, y } => {
                let (px, py) = (x as i32, y as i32);
                let drag = self.drag;
                for (alert, w) in self.windows() {
                    if let Some((which, dx, dy)) = drag
                        && which == alert
                    {
                        w.origin = (px - dx, py - dy);
                    }
                    w.hover(px, py, false);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        for (_, w) in self.windows() {
            if w.visible {
                WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(w, &mut state.ui);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_has_its_reference_alert() {
        let c = |reason, parameter: &str| alert_texts(&CantConnect { reason, parameter: parameter.into() });
        assert_eq!(c(CANT_CONNECT_FULL, "").1, "navigator.guestroomfull.text");
        assert_eq!(c(CANT_CONNECT_QUEUE_ERROR, "c").1, "room.queue.error.c");
        assert_eq!(c(CANT_CONNECT_BANNED, "").0, "navigator.banned.title");
        assert_eq!(c(2, ""), ("room.queue.error.title".into(), "room.queue.error.title".into()));
    }
}
