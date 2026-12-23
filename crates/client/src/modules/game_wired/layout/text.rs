use ui::layout::Node;

use super::super::form::{Text, TextMode, TextWidth};
use super::nodes::container;
use super::{Env, Layouter};

fn hex(color: u32) -> Box<str> {
    format!("0x{color:06x}").into()
}

impl<'a, E: Env> Layouter<'a, E> {
    pub(in crate::modules::game_wired) fn text(&mut self, t: &Text, caption: &str, width: i32) -> Node {
        let mut node = if t.html { self.style.element("text_html") } else { self.style.text(t.bold) };
        node.caption = caption.to_string();
        if t.selectable {
            node.vars.insert("selectable".into(), "true".into());
        }
        if let Some(size) = t.font_size {
            node.vars.insert("font_size".into(), size.to_string().into());
        }
        if let Some(color) = t.color {
            node.vars.insert("text_color".into(), hex(color));
        }
        if t.underline {
            node.vars.insert("underline".into(), "true".into());
        }
        match t.mode {
            TextMode::Multiline => {
                node.vars.insert("word_wrap".into(), "true".into());
                node.rect.w = width;
            }
            TextMode::Overflow => {
                node.vars.insert("overflow_replace".into(), "...".into());
                node.vars.insert("auto_size".into(), "none".into());
                node.rect.w = width;
            }
            TextMode::Stretch => {}
        }
        self.env.fit(&mut node);
        node.rect.x = 0;
        node.rect.y = t.y;
        if t.mode == TextMode::Overflow {
            node.rect.w = width;
        }
        if let Some(fixed) = self.text_width(t, node.rect.w) {
            node.vars.insert("auto_size".into(), "none".into());
            node.rect.w = fixed;
        }
        if t.half {
            node.blend = 0.5;
            node.tags.push("HALF_BLEND".into());
            node.tags.push("DO_NOT_DISABLE".into());
        }
        if let Some(lines) = t.lines {
            let h = self.env.font_size(&node) * lines;
            let w = node.rect.w;
            if t.html {
                node.rect.h = h;
            }
            return container(w, h, vec![node]);
        }
        node
    }

    fn text_width(&mut self, t: &Text, measured: i32) -> Option<i32> {
        match &t.width {
            TextWidth::Auto => None,
            TextWidth::AtLeast(min) => Some(measured.max(*min)),
            TextWidth::Exact(width) => Some(*width),
            TextWidth::Widest(captions) => {
                let plain = Text { width: TextWidth::Auto, ..t.clone() };
                let widest = captions.iter().map(|c| {
                    let caption = self.localize(c);
                    self.text(&plain, &caption, 0).rect.w
                });
                Some(widest.fold(measured, i32::max))
            }
        }
    }
}
