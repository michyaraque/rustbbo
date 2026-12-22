use ui::layout::Node;
use ui::window::Window;

use crate::widgets::counter;
use crate::host::Ctx;
use crate::windows;

const LEFT: i32 = 3;
const TOOLBAR_HEIGHT: i32 = 46;
const COUNTER_MARGIN: i32 = 5;
const FIELD_TEXT: &str = "field_text";
const HOVER_TEXT: &str = "0x21cff4";
const TEXT: &str = "0xffffff";

pub fn highlight(window: &mut Window, item: &str, on: bool) {
    window.show(&format!("{item}_icon_color"), on);
    window.show(&format!("{item}_icon_grey"), !on);
    if let Some(text) = window.node_mut(item).and_then(|n| n.find_mut(FIELD_TEXT)) {
        text.vars.insert("text_color".into(), if on { HOVER_TEXT } else { TEXT }.into());
    }
}

pub fn count(ctx: &mut Ctx, window: &mut Window, counts: &[(&str, i32)]) {
    let Some(boot) = ctx.state.boot.clone() else { return };
    let ui = &boot.content.ui;
    let template: &Node = &ui.unseen_counter.root;
    for &(item, count) in counts {
        if let Some(node) = window.node_mut(item) {
            counter::set(node, count, template, COUNTER_MARGIN);
        }
    }
    windows::autosize(window, ui, &mut ctx.state.text);
    counter::fit(&mut window.root, template, COUNTER_MARGIN);
}

pub fn place(window: &mut Window, screen_height: i32) {
    let b = window.root.rect;
    window.origin = (LEFT - b.x, screen_height - TOOLBAR_HEIGHT - b.h - b.y);
}
