use framework::{Manifest, Module, ModuleDef};
use ui::layout::Node;
use ui::window::Window;

use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const LEFT: i32 = -5;
const FROM_BOTTOM: i32 = 55;
const RIGHT_INSET: i32 = 5;
const HIDDEN: [&str; 4] = ["button_zoom", "button_achievements", "button_like", "button_camera"];
const STRETCHED: [&str; 6] = ["side_bar_collapse", "button_collapse", "side_bar_expand", "button_expand", "itemlist_buttons", "window_bg"];
const ARROWS: [&str; 2] = ["arrow_collapse", "arrow_expand"];
const HISTORY: [&str; 3] = ["button_history_back", "button_history", "button_history_forward"];
const MAX_ZOOM: i32 = 3;

#[derive(Default)]
pub struct RoomTools {
    window: Option<Window>,
    zoom_caption: String,
    zoom: i32,
    collapsed: bool,
}

impl ModuleDef<Client> for RoomTools {
    const MANIFEST: Manifest = Manifest::new("game_room_tools")
        .describe("Zoom, settings and history at the bottom left of a room")
        .deps(&["game_room"])
        .autoload(37)
        .layer(94);
}

fn zoom_level(room_zoom: u32) -> i32 {
    room_zoom.max(1).ilog2() as i32 + 1
}

impl RoomTools {
    fn build(template: &Node) -> (Window, String) {
        let mut window = Window::new(template.clone());
        for name in HIDDEN {
            window.show(name, false);
        }
        for name in HISTORY {
            window.enable(name, false);
        }
        window.arrange();
        let caption = window.root.find("zoom_text").map(|n| n.caption.clone()).unwrap_or_default();
        (window, caption)
    }

    fn layout(&mut self, height: i32) {
        let collapsed = self.collapsed;
        let Some(window) = self.window.as_mut() else { return };
        window.show("window_bg", !collapsed);
        window.show("side_bar_collapse", !collapsed);
        window.show("side_bar_expand", collapsed);
        window.arrange();
        let content: i32 =
            window.root.find("itemlist_buttons").map_or(0, |l| l.children.iter().filter(|c| c.visible).map(|c| c.rect.h).sum());
        for name in STRETCHED {
            if let Some(n) = window.node_mut(name) {
                n.rect.h = content;
                if name == "side_bar_expand" {
                    n.rect.y = 0;
                }
            }
        }
        for name in ARROWS {
            if let Some(n) = window.node_mut(name) {
                n.rect.y = content / 2 - n.rect.h / 2;
            }
        }
        window.root.rect.h = content;
        window.origin = (LEFT - window.root.rect.x, height - FROM_BOTTOM - content - window.root.rect.y);
    }

    fn right(&self) -> i32 {
        let Some(window) = self.window.as_ref() else { return 0 };
        let name = if self.collapsed { "side_bar_expand" } else { "window_bg" };
        window.rect_of(name).map_or(0, |r| r.x + r.w - RIGHT_INSET)
    }
}

impl Module<Client> for RoomTools {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if ctx.state.room.is_none() {
            return;
        }
        let Some(window) = self.window.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => window.hover(x as i32, y as i32, false),
            Event::Click { x, y } => {
                let Some(item) = window.hit(x as i32, y as i32).and_then(|p| p.last().cloned()) else { return };
                match item.as_str() {
                    "zoom_in_btn" => ctx.emit(Event::Zoom { level: (self.zoom + 1).min(MAX_ZOOM) }),
                    "zoom_out_btn" => ctx.emit(Event::Zoom { level: (self.zoom - 1).max(1) }),
                    "button_collapse" => self.collapsed = true,
                    "button_expand" => self.collapsed = false,
                    other => log::info!("room tools: {other} is not ported yet"),
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if ctx.state.room.is_none() {
            ctx.state.hud.room_tools_right = 0;
            return;
        }
        let ui = &boot.content.ui;
        if self.window.is_none() {
            let (window, caption) = Self::build(&ui.room_tools.root);
            self.window = Some(window);
            self.zoom_caption = caption;
        }
        self.zoom = zoom_level(ctx.state.screen.room_zoom);
        let caption = self.zoom_caption.replace("%zoom_level%", &self.zoom.to_string());
        if let Some(window) = self.window.as_mut() {
            window.caption("zoom_text", caption);
            window.enable("zoom_in_btn", self.zoom < MAX_ZOOM);
            window.enable("zoom_out_btn", self.zoom > 1);
        }
        self.layout(ctx.state.screen.height as i32);
        ctx.state.hud.room_tools_right = self.right();
        let state = &mut *ctx.state;
        let Some(window) = self.window.as_ref() else { return };
        if let Some(bg) = window.rect_of(if self.collapsed { "side_bar_expand" } else { "window_bg" }) {
            state.ui.claim_rect(bg, ui::window::Pointer::Arrow);
        }
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).paint(&window.root, window.origin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_level_follows_scale() {
        assert_eq!((zoom_level(1), zoom_level(2), zoom_level(4)), (1, 2, 3));
    }
}
