use std::rc::Rc;

use plugins::events::WordLook;
use render::{DrawList, Quad};
use ui::skin::Rect;

use super::choices::Read;
use super::spots::Surface;
use crate::engine::text::{Style, TextCache};

const LIGHT_ALPHA: u8 = 48;
const LIGHT_MARGIN: i32 = 1;

#[derive(Debug, Clone)]
pub struct Reader {
    pub surface: Surface,
    pub text: u64,
    pub read: Rc<Read>,
    pub seen: Option<Rect>,
    pub offset: (i32, i32),
}

impl Reader {
    pub fn line(&self, cache: &mut TextCache, out: &mut DrawList, style: Style, (x, y): (f32, f32), (text, start): (&str, usize)) {
        for (word, clickable) in self.read.clickable.iter().enumerate() {
            let (from, to) = (clickable.range.start.max(start), clickable.range.end.min(start + text.len()));
            if from >= to {
                continue;
            }
            let (Some(before), Some(whole)) = (text.get(..from - start), text.get(..to - start)) else { continue };
            let left = cache.width(style, before);
            let width = cache.width(style, whole) - left;
            let at = ((x + left).round() as i32 + self.offset.0, y.round() as i32 + self.offset.1);
            let size = (width.ceil() as i32 + 2 * LIGHT_MARGIN, cache.line_height(style).round() as i32);
            let own = Rect::new(at.0 - LIGHT_MARGIN, at.1, size.0, size.1);
            let rect = self.seen.map_or(own, |seen| seen.intersect(own));
            if rect.w <= 0 || rect.h <= 0 {
                continue;
            }
            let style = Style { color: clickable.color.unwrap_or(style.color), ..style };
            let is_lit = cache.words.spots.lights(self.surface, self.text, word);
            if is_lit {
                let at = ((rect.x - self.offset.0) as f32, (rect.y - self.offset.1) as f32);
                let light = Quad::sprite(cache.white, at.0, at.1, false).scaled(rect.w as f32, rect.h as f32);
                out.push(light.tint(style.color, LIGHT_ALPHA));
            }
            if is_lit || clickable.look == WordLook::Underlined {
                cache.underline(out, style, x + left, y, width);
            }
            cache.words.spots.add(rect, self.surface, self.text, (&self.read, word));
        }
    }
}
