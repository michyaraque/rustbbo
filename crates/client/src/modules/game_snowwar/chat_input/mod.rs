mod views;

use crate::content::localization::Params;
use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use super::SnowWarEvent;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;
use crate::windows::panel::{clicked, has};

const VIEW: &str = "chatinput_game_window";
const FRAME: [&str; 3] = ["bubblecont", "chat_input_container", "input_border"];
const INPUT: &str = "chat_input";
const BLOCK_TEXT: &str = "block_text";
const BLOCK_TIME: &str = "time";
const MAXIMUM_WIDTH: i32 = 260;
const MINIMUM_WIDTH: i32 = 90;
const MARGIN: i32 = 10;
const TEXT_MARGIN: i32 = 14;
const PLACEHOLDER_COLOR: &str = "0x999999";
const TYPED_COLOR: &str = "0x777777";

struct Bar {
    window: Window,
    placeholder: String,
    block_template: String,
    width: i32,
    blocked_for: Option<i32>,
}

#[derive(Default)]
pub struct ChatInput {
    bar: Option<Bar>,
    is_focused: bool,
}

impl ModuleDef<Client> for ChatInput {
    const MANIFEST: Manifest = Manifest::new("game_snowwar_chat_input")
        .views(views::VIEWS)
        .describe("Chat input of the snowball fight arena")
        .deps(&["game_snowwar"])
        .autoload(49)
        .layer(88);
}

impl Bar {
    fn open(state: &mut State) -> Option<Self> {
        let mut window = Window::new(state.instantiate(VIEW)?);
        window.anchored = true;
        let caption = |name: &str| window.root.find(name).map(|node| node.caption.clone()).unwrap_or_default();
        let (placeholder, block_template) = (caption(INPUT), caption(BLOCK_TEXT));
        Some(Self { window, placeholder, block_template, width: MAXIMUM_WIDTH, blocked_for: None })
    }

    fn fit(&mut self, (width, height): (i32, i32)) {
        let fitted = (width - 2 * MARGIN).clamp(MINIMUM_WIDTH, MAXIMUM_WIDTH);
        if std::mem::replace(&mut self.width, fitted) != fitted {
            self.window.root.rect.w = fitted;
            for name in FRAME {
                if let Some(node) = self.window.node_mut(name) {
                    node.rect.w = fitted;
                }
            }
            for name in [INPUT, BLOCK_TEXT] {
                if let Some(node) = self.window.node_mut(name) {
                    node.rect.w = fitted - TEXT_MARGIN;
                }
            }
        }
        self.window.origin = ((width - fitted) / 2, height - self.window.root.rect.h - MARGIN);
    }

    fn show_block(&mut self, seconds: Option<i32>) {
        if self.blocked_for == seconds {
            return;
        }
        self.blocked_for = seconds;
        self.window.show(INPUT, seconds.is_none());
        self.window.show(BLOCK_TEXT, seconds.is_some());
        if let Some(seconds) = seconds {
            self.window.caption(BLOCK_TEXT, self.block_template.fill_param(BLOCK_TIME, &seconds.to_string()));
        }
    }

    fn show_text(&mut self, typed: &str, is_focused: bool) {
        let Some(input) = self.window.node_mut(INPUT) else { return };
        let is_placeholder = !is_focused && typed.is_empty();
        let caption = if is_placeholder { self.placeholder.as_str() } else { typed };
        if input.caption != caption {
            input.caption = caption.to_owned();
        }
        let flag = |on: bool| if on { "true" } else { "false" };
        let color = if is_placeholder { PLACEHOLDER_COLOR } else { TYPED_COLOR };
        for (key, value) in [("text_color", color), ("italic", flag(is_placeholder)), ("caret", flag(is_focused))] {
            if input.var(key) != Some(value) {
                input.vars.insert(key.into(), value.into());
            }
        }
    }
}

impl Module<Client> for ChatInput {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::SnowWar(SnowWarEvent::ArenaEntered) => {
                ctx.state.input.clear();
                ctx.state.input_selection = Default::default();
                ctx.state.focus = None;
                self.bar = Bar::open(ctx.state);
                self.is_focused = false;
            }
            Event::SnowWar(SnowWarEvent::ArenaLeft) | Event::Disconnected { .. } => self.bar = None,
            Event::Click { x, y } => {
                let Some(bar) = &self.bar else { return };
                let path = clicked(&bar.window, &ctx.state.ui, x as i32, y as i32);
                self.is_focused = path.is_some_and(|path| has(&path, INPUT));
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(bar) = self.bar.as_mut().filter(|_| state.snow_war.shows_chat_input()) else { return };
        let Some(boot) = state.boot.as_ref() else { return };
        self.is_focused |= !state.input.is_empty();
        bar.fit(state.screen.size());
        bar.show_block(state.chat_block.remaining());
        bar.show_text(&state.input, self.is_focused && state.focus.is_none());
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut bar.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_shrinks_on_narrow_screens_and_stays_centred() {
        let mut root = crate::views::fixture("<div/>");
        (root.rect.w, root.rect.h) = (MAXIMUM_WIDTH, 28);
        let mut bar = Bar {
            window: Window::new(root),
            placeholder: String::new(),
            block_template: String::new(),
            width: MAXIMUM_WIDTH,
            blocked_for: None,
        };
        bar.fit((1000, 700));
        assert_eq!((bar.window.origin, bar.width), ((370, 662), MAXIMUM_WIDTH));
        bar.fit((200, 700));
        assert_eq!((bar.window.origin, bar.width), ((10, 662), 180));
    }
}
