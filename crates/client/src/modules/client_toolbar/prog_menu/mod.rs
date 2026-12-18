mod views;
use framework::{Manifest, Module, ModuleDef};
use ui::window::{Context, Window};

use crate::host::{Client, Ctx, Event, Frame, ProgressionItem, ToolbarIcon};
use crate::windows::WindowPainter;

const LEFT: i32 = 3;
const TOOLBAR_HEIGHT: i32 = 46;
const HOVER_TEXT: &str = "0x21cff4";
const TEXT: &str = "0xffffff";
const HIDE_QUESTS: &str = "toolbar.hide.quests";
const DAILY_TASKS: &str = "dailytasks.enabled";

#[derive(Default)]
pub struct ProgMenu {
    window: Option<Window>,
    visible: bool,
    hovered: Option<ProgressionItem>,
}

impl ModuleDef<Client> for ProgMenu {
    const MANIFEST: Manifest =
        Manifest::new("client_toolbar_prog_menu").views(views::VIEWS).describe("Progression menu above the toolbar progression icon").autoload(31).layer(112);
}

fn item_at(window: &Window, x: i32, y: i32) -> Option<ProgressionItem> {
    let path = window.hit(x, y)?;
    ProgressionItem::ALL.into_iter().find(|item| path.iter().any(|p| p == item.name()))
}

fn highlight(window: &mut Window, item: ProgressionItem, on: bool) {
    let name = item.name();
    window.show(&format!("{name}_icon_color"), on);
    window.show(&format!("{name}_icon_grey"), !on);
    if let Some(text) = window.node_mut(name).and_then(|n| n.find_mut("field_text")) {
        text.vars.insert("text_color".into(), if on { HOVER_TEXT } else { TEXT }.into());
    }
}

impl ProgMenu {
    fn build(ctx: &Ctx) -> Option<Window> {
        let boot = ctx.state.boot.as_ref()?;
        let flag = |key: &str| boot.gamedata.variables.get(key).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"));
        let mut window = Window::new(boot.content.ui.prog_menu.root.clone()).in_context(Context::Popups);
        if flag(HIDE_QUESTS) {
            window.show(ProgressionItem::Quests.name(), false);
        }
        if !flag(DAILY_TASKS) {
            window.show(ProgressionItem::DailyTasks.name(), false);
        }
        for item in ProgressionItem::ALL {
            highlight(&mut window, item, false);
        }
        window.arrange();
        Some(window)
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
                    self.visible = false;
                    ctx.emit(Event::Progression(item));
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
