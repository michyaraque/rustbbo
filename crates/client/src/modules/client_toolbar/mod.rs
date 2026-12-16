use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const IN_ROOM: [&str; 7] = ["RECEPTION", "NAVIGATOR", "GAMES", "CATALOGUE", "BUILDER", "INVENTORY", "MEMENU"];
const MARGIN: i32 = 8;
const LIST_PADDING: i32 = 5;

#[derive(Default)]
pub struct Toolbar {
    window: Option<Window>,
}

impl ModuleDef<Client> for Toolbar {
    const MANIFEST: Manifest = Manifest::new("client_toolbar").describe("The main toolbar").autoload(30).layer(95);
}

impl Toolbar {
    fn build(ctx: &Ctx) -> Option<Window> {
        let boot = ctx.state.boot.as_ref()?;
        let mut window = Window::new(boot.content.ui.toolbar.root.clone());
        let items: Vec<String> = window.root.find_mut("toolbar_items")?.children.iter().map(|c| c.name.to_string()).collect();
        for item in items {
            window.show(&item, IN_ROOM.contains(&item.as_str()));
        }
        window.arrange();
        let list = window.root.find_mut("toolbar_items")?.rect;
        window.root.rect.h = list.y + list.h + LIST_PADDING;
        Some(window)
    }
}

impl Module<Client> for Toolbar {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Hover { x, y } => {
                if let Some(w) = self.window.as_mut() {
                    w.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } => {
                let Some(path) = self.window.as_ref().and_then(|w| w.hit(x as i32, y as i32)) else { return };
                let Some(item) = path.iter().find(|p| IN_ROOM.contains(&p.as_str())) else { return };
                match item.as_str() {
                    "RECEPTION" => {
                        ctx.send("Quit", |_| {});
                        ctx.state.room = None;
                    }
                    other => log::info!("toolbar: {other} is not ported yet"),
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.window.is_none() {
            self.window = Self::build(ctx);
        }
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        window.origin = (MARGIN, state.screen.height as i32 - window.root.rect.h - MARGIN);
        WindowPainter { ui: &boot.content.ui, assets: &mut state.assets, text: &mut state.text, out: &mut frame.overlay }
            .window(window, &mut state.ui_rects);
    }
}
