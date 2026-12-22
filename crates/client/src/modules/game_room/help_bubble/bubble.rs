use ui::layout::Node;
use ui::skin::Rect;
use ui::window::{Context, Frame as Desktop, Window};

use super::placement::{Placement, around};
use super::script::{Step, Tip};
use crate::host::{Ctx, Frame};
use crate::scene::painter::multiply;
use crate::widgets::spotlight::{Lit, Source};
use crate::windows::panel::{clicked, has};
use crate::windows::{WindowPainter, text_height};

const VIEW: &str = "ui_help_bubble";
const SHADE_VIEW: &str = "ui_help_modal";
const SHADE: &str = "bitmap";
const SHADE_COLOR: u32 = 0xE0_0000;
const BUBBLE: &str = "bubble";
const TEXT: &str = "help_bubble_text";
const OK: &str = "help_bubble_btn_ok";
const CLOSE_KEY: &str = "alert.close.button";
const EXTRA_HEIGHT: i32 = 90;
const BUTTON_GAP: i32 = 30;

pub struct Bubble {
    pub element: String,
    pub target: String,
    pub step: Step,
    window: Window,
    shade: [Window; 4],
    button: Rect,
    raised: bool,
}

fn shade(piece: &Node) -> Window {
    let root = Node {
        color: Some(multiply(SHADE_COLOR, piece.color.unwrap_or(0xFF_FFFF))),
        background: true,
        blend: piece.blend,
        ..Node::default()
    };
    Window::new(root).in_context(Context::Modal)
}

impl Bubble {
    pub fn open(ctx: &mut Ctx, tip: &Tip, step: Step, lit: Lit) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?).in_context(Context::Modal);
        let piece = ctx.state.instantiate(SHADE_VIEW)?.take(SHADE)?;
        window.caption(TEXT, tip.text.as_str());
        let boot = ctx.state.boot.as_ref()?;
        let height = text_height(&boot.content.ui, &mut ctx.state.text, window.root.find(TEXT)?);
        let width = window.root.rect.w;
        window.root.resize(width, height + EXTRA_HEIGHT);
        if let Some(button) = window.node_mut(OK) {
            button.rect.y = height + BUTTON_GAP;
            if step == Step::Last {
                button.set_caption(&boot.gamedata.texts.get(CLOSE_KEY).unwrap_or_else(|| CLOSE_KEY.to_owned()));
            }
        }
        let shade = std::array::from_fn(|_| shade(&piece));
        let mut bubble = Self {
            element: tip.element.clone(),
            target: tip.target().to_owned(),
            step,
            window,
            shade,
            button: Rect::default(),
            raised: false,
        };
        bubble.place(lit, ctx.state.screen.size());
        Some(bubble)
    }

    pub fn place(&mut self, lit: Lit, screen: (i32, i32)) {
        let (width, height) = (self.window.root.rect.w, self.window.root.rect.h);
        let placement = match lit.source {
            Source::ChatInput => Placement::over_chat(lit.rect, height),
            _ => Placement::beside(lit.rect, (width, height), screen.0),
        };
        self.window.origin = placement.origin((width, height), screen);
        if let Some(bubble) = self.window.node_mut(BUBBLE) {
            for pointer in bubble.children.iter_mut().filter(|child| child.has_tag("_POINTER")) {
                pointer.visible = *pointer.name == *placement.pointer.name();
                if pointer.visible {
                    pointer.rect.x = placement.pointer_x(width);
                }
            }
        }
        for (window, rect) in self.shade.iter_mut().zip(around(lit.rect, screen)) {
            window.root.rect = rect;
        }
        self.button = lit.button;
    }

    pub fn is_dismissed_by(&self, ui: &Desktop, x: i32, y: i32) -> bool {
        match clicked(&self.window, ui, x, y) {
            Some(path) => has(&path, OK),
            None => self.button.contains(x, y) && !self.shade.iter().any(|window| window.accepts(ui, x, y)),
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.window.hover(x, y, false);
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        for window in self.shade.iter_mut().filter(|window| window.root.rect.w > 0 && window.root.rect.h > 0) {
            painter.window(window, &mut state.ui);
        }
        painter.window(&mut self.window, &mut state.ui);
        if !std::mem::replace(&mut self.raised, true) {
            state.ui.activate(self.window.id());
        }
    }
}
