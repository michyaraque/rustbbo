mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::window::{Context, Window};

use super::own_unit;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::widgets::context_menu::anchor::{AVATAR_OFFSET, Anchor};
use crate::widgets::context_menu::buttons::{self, BUTTONS};
use crate::widgets::context_menu::locate;
use crate::windows::{WindowPainter, autosize};

const VIEW: &str = "own_avatar_decorating";
const STOP: &str = "decorate";

struct Bubble {
    window: Window,
    anchor: Anchor,
    mouse_over: bool,
}

#[derive(Default)]
pub struct Decorating {
    bubble: Option<Bubble>,
}

impl ModuleDef<Client> for Decorating {
    const MANIFEST: Manifest = Manifest::new("game_avatar_decorating")
        .views(views::VIEWS)
        .describe("Decorate mode: furni move with a plain press until the bubble over the own avatar ends it")
        .deps(&["game_avatar"])
        .layer(90);
}

impl Bubble {
    fn open(state: &mut State) -> Option<Self> {
        let mut window = Window::new(state.instantiate(VIEW)?).in_context(Context::Widgets);
        let boot = state.boot.as_ref()?;
        autosize(&mut window, &boot.content.ui, &mut state.text);
        buttons::paint_items(&mut window, BUTTONS);
        Some(Self { window, anchor: Anchor::default(), mouse_over: false })
    }

    fn follow(&mut self, state: &State) {
        let Some((rect, location)) = own_unit(state).and_then(|index| locate::unit(state, index)).filter(|_| !self.mouse_over) else {
            return;
        };
        let bounds = self.window.root.rect;
        let (x, y) = self.anchor.place(rect, location, (bounds.w, bounds.h), AVATAR_OFFSET);
        self.window.origin = (x - bounds.x, y - bounds.y);
    }
}

fn stops(path: &[String]) -> bool {
    path.iter().any(|name| name == STOP)
}

impl Module<Client> for Decorating {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(bubble) = self.bubble.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                bubble.mouse_over = bubble.window.accepts(&ctx.state.ui, x, y);
                bubble.window.hover(x, y, false);
                buttons::paint_items(&mut bubble.window, BUTTONS);
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let clicked = bubble.window.accepts(&ctx.state.ui, x, y).then(|| bubble.window.hit(x, y)).flatten();
                if clicked.is_some_and(|path| stops(&path))
                    && let Some(room) = ctx.state.room.as_mut()
                {
                    room.decorating = false;
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if !state.is_decorating() {
            self.bubble = None;
            return;
        }
        if self.bubble.is_none() {
            self.bubble = Bubble::open(state);
        }
        let Some(bubble) = self.bubble.as_mut() else { return };
        bubble.follow(state);
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut bubble.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_button_ends_the_mode() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert!(stops(&path(&["border", "buttons", "decorate", "button"])));
        assert!(!stops(&path(&["border", "buttons"])));
    }
}
