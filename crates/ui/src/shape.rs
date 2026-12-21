use crate::layout::Node;
use crate::shade::shaded;
use crate::skin::Rect;

const DEFAULT_STROKE: u32 = 0xFF00_0000;
const DEFAULT_COLOR1: u32 = 0xFFFF_FFFF;
const DEFAULT_COLOR2: u32 = 0xFF00_0000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub rect: Rect,
    pub color: u32,
    pub alpha: f32,
}

fn argb(value: &str) -> Option<u32> {
    let v = value.trim();
    let v = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")).or_else(|| v.strip_prefix('#')).unwrap_or(v);
    u64::from_str_radix(v, 16).ok().map(|n| n as u32)
}

fn number(node: &Node, key: &str) -> f64 {
    node.var(key).and_then(|v| v.parse::<f64>().ok()).filter(|v| !v.is_nan()).unwrap_or(0.0).max(0.0)
}

fn alpha(color: u32) -> f32 {
    let a = color >> 24;
    if a == 0 { 1.0 } else { a as f32 / 255.0 }
}

fn corner_radius(radius: f64, w: i32, h: i32) -> i32 {
    if radius <= 0.0 || w <= 0 || h <= 0 {
        return 0;
    }
    (radius.round() as i32).min(w / 2).min(h / 2)
}

fn thickness(value: f64) -> i32 {
    if value <= 0.0 { 0 } else { (value.round() as i32).max(1) }
}

fn inset(row: i32, top: i32, bottom: i32, radius: i32) -> i32 {
    let (row, r) = (row as f64, radius as f64);
    let s = if row < (top + radius) as f64 {
        (top + radius) as f64 - row - 0.5
    } else if row >= (bottom - radius) as f64 {
        row + 0.5 - (bottom - radius) as f64
    } else {
        0.0
    };
    if s <= 0.0 { 0 } else { (r - (r * r - s * s).max(0.0).sqrt() - 0.5).ceil() as i32 }
}

struct Spans<'a> {
    out: &'a mut Vec<Span>,
    color: u32,
}

impl Spans<'_> {
    fn push(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        if right > left && bottom > top {
            self.out.push(Span { rect: Rect::new(left, top, right - left, bottom - top), color: self.color & 0xFF_FFFF, alpha: alpha(self.color) });
        }
    }
}

fn rect_stroke(spans: &mut Spans, l: i32, t: i32, r: i32, b: i32, th: i32) {
    if th <= 0 || r <= l || b <= t {
        return;
    }
    let (il, ir, it, ib) = ((l + th).min(r), (r - th).max((l + th).min(r)), (t + th).min(b), (b - th).max((t + th).min(b)));
    spans.push(l, t, r, it);
    spans.push(l, ib, r, b);
    spans.push(l, it, il, ib);
    spans.push(ir, it, r, ib);
}

fn round_fill(spans: &mut Spans, l: i32, t: i32, r: i32, b: i32, radius: i32) {
    if r <= l || b <= t {
        return;
    }
    let mut row = t;
    while row < b {
        let w = inset(row, t, b, radius);
        let next = if row >= t + radius && row < b - radius { b - radius } else { row + 1 };
        spans.push(l + w, row, r - w, next);
        row = next;
    }
}

fn round_stroke(spans: &mut Spans, l: i32, t: i32, r: i32, b: i32, radius: f64, th: i32) {
    let p = corner_radius(radius, r - l, b - t);
    if th <= 0 || r <= l || b <= t {
        return;
    }
    if p == 0 {
        rect_stroke(spans, l, t, r, b, th);
        return;
    }
    let (m, v, w, i) = (l + th, t + th, r - th, b - th);
    let c = corner_radius((radius - th as f64).max(0.0), w - m, i - v);
    let (k, s) = ((t + p).max(v + c), (b - p).min(i - c));
    let mut row = t;
    while row < b {
        let y = inset(row, t, b, p);
        let (x, e) = (l + y, r - y);
        let next = if row >= k && row < s { s } else { row + 1 };
        if m < w && row >= v && row < i {
            let te = inset(row, v, i, c);
            spans.push(x, row, e.min(m + te), next);
            spans.push(x.max(w - te), row, e, next);
        } else {
            spans.push(x, row, e, next);
        }
        row = next;
    }
}

fn rhombus_contains(px: i32, py: i32, l: i32, t: i32, r: i32, b: i32) -> bool {
    let (d, c) = ((r - l) as f64, (b - t) as f64);
    if px < l || py < t || px >= r || py >= b || d <= 0.0 || c <= 0.0 {
        return false;
    }
    ((px - l) as f64 + 0.5 - d / 2.0).abs() / (d / 2.0) + ((py - t) as f64 + 0.5 - c / 2.0).abs() / (c / 2.0) <= 1.0
}

fn rhombus(spans: &mut Spans, l: i32, t: i32, r: i32, b: i32, th: i32) {
    for y in t..b {
        let mut run: Option<i32> = None;
        for x in l..=r {
            let inside = x < r
                && rhombus_contains(x, y, l, t, r, b)
                && (th == 0 || !rhombus_contains(x, y, l + th, t + th, r - th, b - th));
            match (inside, run) {
                (true, None) => run = Some(x),
                (false, Some(start)) => {
                    spans.push(start, y, x, y + 1);
                    run = None;
                }
                _ => {}
            }
        }
    }
}

fn ellipse(rect: Rect, color: u32, out: &mut Vec<Span>) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let (half_width, half_height) = (f64::from(rect.w) / 2.0, f64::from(rect.h) / 2.0);
    let center = f64::from(rect.x) + half_width;
    for row in 0..rect.h {
        let offset = (f64::from(row) + 0.5 - half_height) / half_height;
        let reach = half_width * (1.0 - offset * offset).max(0.0).sqrt();
        let (left, right) = (center - reach, center + reach);
        let (inner_left, inner_right) = (left.ceil() as i32, right.floor() as i32);
        let mut push = |x: i32, w: i32, coverage: f64| {
            if w > 0 && coverage > 0.0 {
                out.push(Span { rect: Rect::new(x, rect.y + row, w, 1), color: color & 0xFF_FFFF, alpha: alpha(color) * coverage as f32 });
            }
        };
        push(inner_left - 1, 1, f64::from(inner_left) - left);
        push(inner_left, inner_right - inner_left, 1.0);
        push(inner_right, 1, right - f64::from(inner_right));
    }
}

pub fn shape(node: &Node, rect: Rect, color: u32, out: &mut Vec<Span>) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let th = thickness(number(node, "stroke_thickness"));
    let stroke = match node.var("stroke_hsv_shade").and_then(|v| v.parse::<f64>().ok()).filter(|shade| *shade != 0.0) {
        Some(shade) => shaded(color, shade),
        None => node.var("stroke_color").and_then(argb).unwrap_or(DEFAULT_STROKE),
    };
    let radius = number(node, "radius");
    let (l, t, r, b) = (rect.x, rect.y, rect.x + rect.w, rect.y + rect.h);
    match node.var("shape").unwrap_or("rectangle") {
        "round_rectangle" => {
            round_fill(&mut Spans { out, color }, l, t, r, b, corner_radius(radius, rect.w, rect.h));
            if th > 0 {
                round_stroke(&mut Spans { out, color: stroke }, l, t, r, b, radius, th);
            }
        }
        "ellipse" => {
            if th > 0 {
                ellipse(rect, stroke, out);
            }
            ellipse(Rect::new(l + th, t + th, rect.w - 2 * th, rect.h - 2 * th), color, out);
        }
        "rhombus" => {
            rhombus(&mut Spans { out, color }, l, t, r, b, 0);
            if th > 0 {
                rhombus(&mut Spans { out, color: stroke }, l, t, r, b, th);
            }
        }
        _ => {
            Spans { out, color }.push(l, t, r, b);
            if th > 0 {
                rect_stroke(&mut Spans { out, color: stroke }, l, t, r, b, th);
            }
        }
    }
}

pub fn gradient(node: &Node, rect: Rect, out: &mut Vec<Span>) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let from = node.var("color1").and_then(argb).unwrap_or(DEFAULT_COLOR1);
    let to = node.var("color2").and_then(argb).unwrap_or(DEFAULT_COLOR2);
    let mix = |a: u32, b: u32, shift: u32, t: f64| {
        let (a, b) = (((a >> shift) & 255) as f64, ((b >> shift) & 255) as f64);
        (a + (b - a) * t).round().clamp(0.0, 255.0) as u32
    };
    for row in 0..rect.h {
        let t = (row as f64 + 0.5) / rect.h as f64;
        let color = (mix(from, to, 16, t) << 16) | (mix(from, to, 8, t) << 8) | mix(from, to, 0, t);
        let a = alpha(from) as f64 + (alpha(to) as f64 - alpha(from) as f64) * t;
        out.push(Span { rect: Rect::new(rect.x, rect.y + row, rect.w, 1), color, alpha: a as f32 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(shape: &str, radius: &str, stroke: &str) -> Node {
        let mut n = Node::default();
        n.vars.insert("shape".into(), shape.into());
        n.vars.insert("radius".into(), radius.into());
        n.vars.insert("stroke_thickness".into(), stroke.into());
        n
    }

    #[test]
    fn rounded_rectangles_trim_their_corners() {
        let mut spans = Vec::new();
        shape(&node("round_rectangle", "6", "0"), Rect::new(0, 0, 20, 12), 0x54A8E8, &mut spans);
        assert_eq!(spans[0].rect, Rect::new(4, 0, 12, 1));
        let middle = spans.iter().find(|s| s.rect.x == 0).unwrap();
        assert_eq!(middle.rect.w, 20);
        let area: i32 = spans.iter().map(|s| s.rect.w * s.rect.h).sum();
        assert!(area < 240 && area > 200);
    }

    #[test]
    fn ellipses_curve_and_shaded_strokes_follow_the_fill() {
        let mut spans = Vec::new();
        let mut circle = node("ellipse", "0", "1");
        circle.vars.insert("stroke_hsv_shade".into(), "0.2".into());
        shape(&circle, Rect::new(0, 0, 10, 10), 0xFFFFFF, &mut spans);
        assert_eq!(spans[0].color, 0xCCCCCC);
        let area: f32 = spans.iter().filter(|s| s.color == 0xCCCCCC).map(|s| s.rect.w as f32 * s.alpha).sum();
        assert!((area - 78.5).abs() < 3.0, "area {area}");
        assert!(spans.iter().any(|s| s.color == 0xFFFFFF && s.rect == Rect::new(2, 5, 6, 1)));
    }

    #[test]
    fn strokes_default_to_opaque_black() {
        let mut spans = Vec::new();
        shape(&node("round_rectangle", "4", "1"), Rect::new(0, 0, 12, 12), 0xFFFFFF, &mut spans);
        assert!(spans.iter().any(|s| s.color == 0 && s.alpha == 1.0));
        let mut diamond = Vec::new();
        shape(&node("rhombus", "0", "0"), Rect::new(0, 0, 15, 15), 0xEFEFEF, &mut diamond);
        assert_eq!(diamond.iter().filter(|s| s.rect.y == 7).map(|s| s.rect.w).sum::<i32>(), 15);
        let mut fade = Vec::new();
        gradient(&Node::default(), Rect::new(0, 0, 4, 2), &mut fade);
        assert_eq!((fade[0].color, fade[1].color), (0xBFBFBF, 0x404040));
    }
}
