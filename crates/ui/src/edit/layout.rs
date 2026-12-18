use std::ops::Range;

const GUTTER_LEFT: f32 = 2.0;
const GUTTER_RIGHT: f32 = 2.0;
const GUTTER_TOP: f32 = 2.0;
const GUTTER_BOTTOM: f32 = 2.0;

fn viewport_height(field_height: f32) -> f32 {
    (field_height - (GUTTER_TOP + GUTTER_BOTTOM)).max(1.0)
}

pub fn line_fits(y: f32, line_height: f32, field_height: f32) -> bool {
    let height = viewport_height(field_height);
    let shown = ((y + line_height).min(height) - y.max(0.0)).max(0.0);
    shown >= (line_height.min(height) - 0.5).max(1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LineBox {
    start: usize,
    len: usize,
    stops: usize,
    left: f32,
    top: f32,
    height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretRect {
    pub x: f32,
    pub y: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectionRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldLayout {
    lines: Vec<LineBox>,
    stops: Vec<f32>,
    field_left: f32,
    field_top: f32,
    field_width: f32,
    field_height: f32,
    pub scroll: f32,
    pub scroll_v: usize,
}

impl FieldLayout {
    pub fn begin(&mut self, field: (f32, f32, f32, f32)) {
        self.lines.clear();
        self.stops.clear();
        (self.field_left, self.field_top, self.field_width, self.field_height) = field;
    }

    pub fn push_line(&mut self, start: usize, left: f32, top: f32, height: f32, stops: &[f32]) {
        let len = stops.len().saturating_sub(1);
        self.lines.push(LineBox { start, len, stops: self.stops.len(), left, top, height });
        self.stops.extend_from_slice(stops);
        if stops.is_empty() {
            self.stops.push(0.0);
        }
    }

    pub fn single(len: usize) -> Self {
        let mut layout = Self::default();
        let stops: Vec<f32> = (0..=len).map(|i| i as f32).collect();
        layout.push_line(0, 0.0, 0.0, 1.0, &stops);
        layout
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.field_left && y >= self.field_top && x < self.field_left + self.field_width && y < self.field_top + self.field_height
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    fn stop(&self, line: &LineBox, offset: usize) -> f32 {
        self.stops[line.stops + offset.min(line.len)]
    }

    fn line_number(&self, index: usize) -> usize {
        for (i, line) in self.lines.iter().enumerate() {
            let end = line.start + line.len;
            if index < line.start || index < end {
                return i;
            }
            if index == end {
                if self.lines.get(i + 1).is_some_and(|next| next.start == index) {
                    continue;
                }
                return i;
            }
        }
        self.lines.len().saturating_sub(1)
    }

    fn line_of(&self, index: usize) -> Option<&LineBox> {
        self.lines.get(self.line_number(index))
    }

    pub fn line_start(&self, index: usize) -> usize {
        self.line_of(index).map_or(0, |l| l.start)
    }

    pub fn line_end(&self, index: usize, len: usize) -> usize {
        self.line_of(index).map_or(len, |l| l.start + l.len)
    }

    fn line_at(&self, y: f32) -> Option<&LineBox> {
        self.lines.iter().find(|l| y >= l.top && y < l.top + l.height)
    }

    fn line_at_or_nearest(&self, y: f32) -> Option<&LineBox> {
        self.line_at(y).or_else(|| match self.lines.first() {
            Some(first) if y < first.top => Some(first),
            _ => self.lines.last(),
        })
    }

    fn caret_in_line(&self, line: &LineBox, x: f32) -> usize {
        if line.len == 0 {
            return line.start;
        }
        let a = x - line.left;
        for o in 0..line.len {
            let d = self.stop(line, o);
            let c = (d + 1.0).max(self.stop(line, o + 1));
            if a < d + (c - d) / 2.0 {
                return line.start + o;
            }
        }
        line.start + line.len
    }

    pub fn caret_index_at(&self, x: f32, y: f32) -> usize {
        self.line_at_or_nearest(y + self.offset_y()).map_or(0, |line| self.caret_in_line(line, x + self.scroll))
    }

    pub fn char_index_at(&self, x: f32, y: f32) -> Option<usize> {
        let line = self.line_at(y + self.offset_y())?;
        let x = x + self.scroll;
        for f in 0..line.len {
            let left = line.left + self.stop(line, f);
            let right = line.left + (self.stop(line, f) + 1.0).max(self.stop(line, f + 1));
            if x >= left && x < right {
                return Some(line.start + f);
            }
        }
        Some(line.start + line.len.saturating_sub(1))
    }

    pub fn line_range_at(&self, y: f32) -> Range<usize> {
        self.line_at_or_nearest(y + self.offset_y()).map_or(0..0, |l| l.start..l.start + l.len)
    }

    fn caret_layout_x(&self, index: usize) -> Option<(f32, &LineBox)> {
        let line = self.line_of(index)?;
        let offset = index.saturating_sub(line.start).min(line.len);
        Some(((line.left + self.stop(line, offset)).round(), line))
    }

    pub fn caret_rect(&self, index: usize) -> CaretRect {
        match self.caret_layout_x(index) {
            Some((x, line)) => CaretRect { x: (x - self.scroll).round(), y: (line.top - self.offset_y()).round(), height: line.height },
            None => CaretRect { x: self.field_left + GUTTER_LEFT, y: self.field_top + GUTTER_TOP, height: 1.0 },
        }
    }

    pub fn index_up(&self, index: usize) -> usize {
        let number = self.line_number(index);
        if number == 0 {
            return self.line_start(index);
        }
        let x = self.caret_rect(index).x + self.scroll;
        self.caret_in_line(&self.lines[number - 1], x)
    }

    pub fn index_down(&self, index: usize, len: usize) -> usize {
        let number = self.line_number(index);
        if number + 1 >= self.lines.len() {
            return self.line_end(index, len);
        }
        let x = self.caret_rect(index).x + self.scroll;
        self.caret_in_line(&self.lines[number + 1], x)
    }

    pub fn selection_rects(&self, begin: usize, end: usize, mut out: impl FnMut(SelectionRect)) {
        if begin >= end {
            return;
        }
        let offset = self.offset_y();
        for line in &self.lines[self.visible_lines()] {
            let (from, to) = (begin.max(line.start), end.min(line.start + line.len));
            if from >= to {
                continue;
            }
            let u = line.left + self.stop(line, from - line.start) - self.scroll;
            let p = line.left + self.stop(line, to - line.start) - self.scroll;
            out(SelectionRect { x: u.round(), y: (line.top - offset).round(), width: (p - u).round().max(1.0), height: line.height });
        }
    }

    fn text_width(&self) -> f32 {
        self.lines.iter().map(|l| self.stop(l, l.len)).fold(0.0, f32::max)
    }

    pub fn scroll_to(&mut self, index: usize) {
        let Some((x, _)) = self.caret_layout_x(index) else { return };
        let x = x - self.field_left;
        let visible = (self.field_width - (GUTTER_LEFT + GUTTER_RIGHT)).max(1.0);
        let right = GUTTER_LEFT + visible - 1.0;
        let low = (x - right).ceil().max(0.0);
        let high = (x - GUTTER_LEFT).floor().max(0.0);
        let mut scroll = self.scroll;
        if scroll < low {
            scroll = low;
        } else if scroll > high {
            scroll = high;
        }
        let max = (self.text_width() - visible).max(0.0).ceil();
        self.scroll = scroll.clamp(0.0, max).trunc();
        self.scroll_v_to(index);
    }

    fn line_y(&self, line: &LineBox) -> f32 {
        line.top - self.lines.first().map_or(line.top, |first| first.top)
    }

    fn line_visible(&self, line: &LineBox, offset: f32) -> bool {
        line_fits(self.line_y(line) - offset, line.height, self.field_height)
    }

    fn max_scroll_v(&self) -> usize {
        let fitting = self.lines.iter().take_while(|l| self.line_visible(l, 0.0)).count().max(1);
        self.lines.len().saturating_sub(fitting)
    }

    fn first_line(&self) -> usize {
        self.scroll_v.min(self.max_scroll_v())
    }

    fn offset_y(&self) -> f32 {
        self.lines.get(self.first_line()).map_or(0.0, |l| self.line_y(l))
    }

    fn visible_lines(&self) -> Range<usize> {
        let first = self.first_line();
        let offset = self.offset_y();
        let end = first + self.lines[first.min(self.lines.len())..].iter().take_while(|l| self.line_visible(l, offset)).count();
        first..end.max((first + 1).min(self.lines.len()))
    }

    pub fn shows(&self, index: usize) -> bool {
        self.lines.is_empty() || self.visible_lines().contains(&self.line_number(index))
    }

    pub fn first_visible_line(&self) -> usize {
        self.visible_lines().start
    }

    fn scroll_v_to(&mut self, index: usize) {
        if self.lines.is_empty() {
            self.scroll_v = 0;
            return;
        }
        let max = self.max_scroll_v();
        self.scroll_v = self.scroll_v.min(max);
        let number = self.line_number(index);
        if number < self.scroll_v || !self.line_visible(&self.lines[number], self.offset_y()) {
            self.scroll_v = number.min(max);
        }
    }
}
