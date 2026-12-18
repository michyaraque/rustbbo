mod views;
use framework::{Manifest, Module, ModuleDef};
use ui::window::{Context, Window};

use crate::host::{Client, Ctx, Event, Frame, ToolbarIcon};
use crate::windows::WindowPainter;

const LEFT: i32 = 3;
const TOOLBAR_HEIGHT: i32 = 46;
const HIDDEN: [&str; 4] = ["guide", "minimail", "collectibles", "talents"];
const ITEMS: [&str; 8] = ["guide", "talents", "minimail", "profile", "rooms", "clothes", "forums", "collectibles"];
const HOVER_TEXT: &str = "0x21cff4";
const TEXT: &str = "0xffffff";
const OWN_ROOMS: &str = "myworld_view";

#[derive(Default)]
pub struct MeMenu {
    window: Option<Window>,
    visible: bool,
    hovered: Option<&'static str>,
}

impl ModuleDef<Client> for MeMenu {
    const MANIFEST: Manifest = Manifest::new("client_toolbar_me_menu").views(views::VIEWS).describe("Me menu above the toolbar head icon").autoload(31).layer(112);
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

impl MeMenu {
    fn build(ctx: &Ctx) -> Option<Window> {
        let mut window = Window::new(ctx.state.boot.as_ref()?.content.ui.me_menu.root.clone()).in_context(Context::Popups);
        for item in HIDDEN {
            window.show(item, false);
        }
        for item in ITEMS {
            highlight(&mut window, item, false);
        }
        window.arrange();
        Some(window)
    }

    fn act(&mut self, ctx: &mut Ctx, item: &str) {
        self.visible = false;
        match item {
            "rooms" => ctx.emit(Event::NavigatorSearch { code: OWN_ROOMS }),
            "profile" => {
                let user_id = ctx.state.me.as_ref().map_or(0, |m| m.id);
                ctx.post(&proto::messages::GetExtendedProfile { user_id, open: true });
            }
            "clothes" => ctx.emit(Event::OpenAvatarEditor),
            other => log::info!("me menu: {other} is not ported yet"),
        }
    }
}

impl Module<Client> for MeMenu {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::MeMenu) => self.visible = !self.visible,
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
