use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use crate::host::{Client, Ctx, Event, Frame, ToolbarIcon};
use crate::windows::WindowPainter;

const LEFT: i32 = 3;
const TOOLBAR_HEIGHT: i32 = 46;
const ITEMS: [&str; 5] = ["dailytasks", "quests", "achievements", "leaderboards", "introduction"];
const HOVER_TEXT: &str = "0x21cff4";
const TEXT: &str = "0xffffff";
const HIDE_QUESTS: &str = "toolbar.hide.quests";
const DAILY_TASKS: &str = "dailytasks.enabled";

#[derive(Default)]
pub struct ProgMenu {
    window: Option<Window>,
    visible: bool,
    hovered: Option<&'static str>,
}

impl ModuleDef<Client> for ProgMenu {
    const MANIFEST: Manifest =
        Manifest::new("client_prog_menu").describe("Progression menu above the toolbar progression icon").autoload(31).layer(112);
}

fn item_at(window: &Window, x: i32, y: i32) -> Option<&'static str> {
    let path = window.hit(x, y)?;
    ITEMS.into_iter().find(|item| path.iter().any(|p| p == item))
}

fn highlight(window: &mut Window, item: &str, on: bool) {
    window.show(&format!("{item}_icon_color"), on);
    window.show(&format!("{item}_icon_grey"), !on);
    if let Some(text) = window.node_mut(item).and_then(|n| n.find_mut("field_text")) {
        text.vars.insert("text_color".into(), if on { HOVER_TEXT } else { TEXT }.into());
    }
}

fn enabled(ctx: &Ctx, key: &str) -> bool {
    let value = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).unwrap_or_default();
    matches!(value.to_ascii_lowercase().as_str(), "1" | "true")
}

impl ProgMenu {
    fn build(ctx: &Ctx) -> Option<Window> {
        let mut window = Window::new(ctx.state.boot.as_ref()?.content.ui.prog_menu.root.clone());
        for item in ITEMS {
            highlight(&mut window, item, false);
        }
        if enabled(ctx, HIDE_QUESTS) {
            window.show("quests", false);
        }
        if !enabled(ctx, DAILY_TASKS) {
            window.show("dailytasks", false);
        }
        window.arrange();
        Some(window)
    }

    fn act(&mut self, ctx: &mut Ctx, item: &str) {
        self.visible = false;
        match item {
            "achievements" => ctx.emit(Event::ShowAchievements { category: None }),
            other => log::info!("progression menu: {other} is not ported yet"),
        }
    }
}

impl Module<Client> for ProgMenu {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::Progression) => self.visible = !self.visible,
            Event::Toolbar(_) => self.visible = false,
            Event::Hover { x, y } => {
                let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
                let hovered = item_at(window, x as i32, y as i32);
                if hovered != self.hovered {
                    if let Some(old) = self.hovered {
                        highlight(window, old, false);
                    }
                    if let Some(new) = hovered {
                        highlight(window, new, true);
                    }
                    self.hovered = hovered;
                }
            }
            Event::Click { x, y } => {
                let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
                if let Some(item) = item_at(window, x as i32, y as i32) {
                    self.act(ctx, item);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.visible {
            return;
        }
        if self.window.is_none() {
            self.window = Self::build(ctx);
        }
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        let b = window.root.rect;
        window.origin = (LEFT - b.x, state.screen.height as i32 - TOOLBAR_HEIGHT - b.h - b.y);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
