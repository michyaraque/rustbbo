use crate::html::{RunStyle, StyledRun};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LineMetrics {
    pub ascent: f64,
    pub descent: f64,
    pub line_gap: f64,
    pub line_height: f64,
    pub baseline: f64,
}

impl LineMetrics {
    pub fn combine(self, other: LineMetrics, leading: f64) -> LineMetrics {
        let ascent = self.ascent.max(other.ascent);
        let descent = self.descent.max(other.descent);
        let line_gap = self.line_gap.max(other.line_gap);
        LineMetrics { ascent, descent, line_gap, line_height: ascent + descent + line_gap + leading, baseline: ascent }
    }
}

pub trait Measure {
    fn width(&mut self, style: &RunStyle, text: &str) -> f64;
    fn metrics(&mut self, style: &RunStyle) -> LineMetrics;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fragment {
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub x: f64,
    pub width: f64,
    pub style: RunStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub start: usize,
    pub text: String,
    pub width: f64,
    pub height: f64,
    pub y: f64,
    pub metrics: LineMetrics,
    pub fragments: Vec<Fragment>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    pub start: usize,
    pub width: f64,
    pub height: f64,
    pub align_right: bool,
    pub hspace: f64,
    pub vspace: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedPicture {
    pub picture: Picture,
    pub x: f64,
    pub y: f64,
}

impl PlacedPicture {
    fn end(&self) -> f64 {
        self.y + self.picture.height + self.picture.vspace
    }

    fn right(&self) -> f64 {
        self.x + self.picture.width + self.picture.hspace
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub width: f64,
    pub wraps: bool,
    pub multiline: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RichLayout {
    pub pictures: Vec<PlacedPicture>,
    pub lines: Vec<Line>,
    pub text_width: f64,
    pub text_height: f64,
}

const TAB: &str = "\t";
const BLANK_TAB: &str = "    ";

fn same_style(a: &RunStyle, b: &RunStyle) -> bool {
    a.bold == b.bold
        && a.italic == b.italic
        && a.underline == b.underline
        && a.color == b.color
        && a.href == b.href
        && a.css_class == b.css_class
        && a.font_family == b.font_family
        && a.font_size == b.font_size
        && a.leading == b.leading
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

fn split_keeping<'a>(text: &'a str, separator: impl Fn(char) -> bool, out: &mut Vec<&'a str>) {
    out.clear();
    let mut at = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if !separator(c) {
            continue;
        }
        out.push(&text[at..i]);
        let mut end = i + c.len_utf8();
        while let Some(&(j, d)) = chars.peek() {
            if !separator(d) {
                break;
            }
            end = j + d.len_utf8();
            chars.next();
        }
        out.push(&text[i..end]);
        at = end;
    }
    out.push(&text[at..]);
}

fn split_breaks(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    for (i, c) in text.char_indices() {
        if c == '\n' || c == '\t' {
            out.push(&text[at..i]);
            out.push(&text[i..i + 1]);
            at = i + 1;
        }
    }
    out.push(&text[at..]);
    out
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

struct Builder<'m, M: Measure> {
    measure: &'m mut M,
    base: RunStyle,
    wrap: f64,
    lines: Vec<Line>,
    fragments: Vec<Fragment>,
    text: String,
    x: f64,
    leading: f64,
    metrics: LineMetrics,
    height: f64,
    y: f64,
    index: usize,
    line_start: usize,
    limit: f64,
    field: Field,
    tab_stops: &'m [f64],
    pictures: Vec<PlacedPicture>,
}

impl<M: Measure> Builder<'_, M> {
    fn start_line(&mut self) {
        self.x = 0.0;
        self.limit = self.wrap;
        if !self.field.multiline {
            return;
        }
        for placed in self.pictures.iter().filter(|placed| self.y < placed.end()) {
            if placed.picture.align_right {
                self.limit = self.limit.min(placed.x - placed.picture.hspace);
            } else {
                self.x = self.x.max(placed.right());
            }
        }
    }

    fn picture(&mut self, picture: Picture) {
        if !self.text.is_empty() {
            self.push_line();
        }
        let same_side = self.pictures.iter().filter(|placed| placed.picture.align_right == picture.align_right);
        let top = same_side.map(PlacedPicture::end).fold(self.y, f64::max);
        self.push_lines_to(top);
        let x = if picture.align_right { self.field.width - picture.width - picture.hspace } else { picture.hspace };
        let placed = PlacedPicture { picture, x, y: self.y + picture.vspace };
        self.pictures.push(placed);
        if !self.field.multiline {
            self.push_lines_to(placed.end());
        }
        self.start_line();
    }

    fn push_lines_to(&mut self, y: f64) {
        while self.y < y && self.height > 0.0 {
            self.push_line();
        }
    }

    fn close(&mut self) {
        let bottom = self.pictures.iter().map(PlacedPicture::end).fold(0.0, f64::max);
        while self.height > 0.0 && self.y + self.height < bottom {
            self.push_line();
        }
        if !self.fragments.is_empty() || self.lines.is_empty() || self.y < bottom {
            self.push_line();
        }
    }

    fn text(&mut self, text: &str, style: &RunStyle) {
        let mut words = Vec::new();
        for piece in split_breaks(text) {
            if piece == "\n" {
                self.add_style_metrics(style);
                self.push_line();
                self.index += 1;
                self.line_start = self.index;
                continue;
            }
            if piece == TAB && !self.tab_stops.is_empty() {
                self.tab(style);
                continue;
            }
            split_keeping(piece, is_space, &mut words);
            for word in words.iter().filter(|w| !w.is_empty()) {
                self.token(word, style);
            }
        }
    }

    fn tab(&mut self, style: &RunStyle) {
        self.add_style_metrics(style);
        let next = self.tab_stops.iter().copied().find(|stop| *stop > self.x);
        let end = next.unwrap_or_else(|| {
            let blank = self.measure.width(style, BLANK_TAB).max(1.0);
            ((self.x / blank).floor() + 1.0) * blank
        });
        self.fragments.push(Fragment {
            text: TAB.to_string(),
            start: self.index,
            end: self.index + 1,
            x: self.x,
            width: end - self.x,
            style: style.clone(),
        });
        self.text.push_str(TAB);
        self.x = end;
        self.index += 1;
    }

    fn push_line(&mut self) {
        self.lines.push(Line {
            start: self.line_start,
            text: std::mem::take(&mut self.text),
            width: self.x,
            height: self.height,
            y: self.y,
            metrics: self.metrics,
            fragments: std::mem::take(&mut self.fragments),
        });
        self.y += self.height;
        self.x = 0.0;
        self.leading = self.base.leading;
        self.metrics = self.measure.metrics(&self.base);
        self.height = self.metrics.line_height;
        self.line_start = self.index;
        self.start_line();
    }

    fn add_style_metrics(&mut self, style: &RunStyle) {
        let metrics = self.measure.metrics(style);
        if self.fragments.is_empty() && self.text.is_empty() {
            self.leading = style.leading;
            self.metrics = metrics;
        } else {
            self.metrics = self.metrics.combine(metrics, self.leading);
        }
        self.height = self.metrics.line_height;
    }

    fn mergeable(&self, style: &RunStyle) -> Option<usize> {
        let last = self.fragments.last()?;
        (same_style(&last.style, style) && last.end == self.index && last.text != TAB).then(|| self.fragments.len() - 1)
    }

    fn end_x(&mut self, text: &str, style: &RunStyle) -> f64 {
        match self.mergeable(style) {
            Some(i) => {
                let joined = format!("{}{text}", self.fragments[i].text);
                self.fragments[i].x + self.measure.width(style, &joined)
            }
            None => self.x + self.measure.width(style, text),
        }
    }

    fn append(&mut self, text: &str, style: &RunStyle) {
        if text.is_empty() {
            return;
        }
        self.add_style_metrics(style);
        let end_x = self.end_x(text, style);
        let len = utf16_len(text);
        match self.mergeable(style) {
            Some(i) => {
                let last = &mut self.fragments[i];
                last.text.push_str(text);
                last.end += len;
                last.width = end_x - last.x;
            }
            None => self.fragments.push(Fragment {
                text: text.to_string(),
                start: self.index,
                end: self.index + len,
                x: self.x,
                width: end_x - self.x,
                style: style.clone(),
            }),
        }
        self.text.push_str(text);
        self.x = end_x;
        self.index += len;
    }

    fn wraps(&self) -> bool {
        self.wrap.is_finite()
    }

    fn token(&mut self, token: &str, style: &RunStyle) {
        let space = token.chars().all(is_space);
        let first = token.chars().next().map(String::from).unwrap_or_default();
        while !space
            && self.text.is_empty()
            && (self.x >= self.limit || ((self.x > 0.0 || self.limit < self.wrap) && self.end_x(&first, style) > self.limit))
        {
            self.push_line();
        }
        if self.wraps() && !space && !self.text.is_empty() && self.end_x(token, style) > self.limit {
            self.push_line();
        }
        if space && self.text.is_empty() {
            self.index += utf16_len(token);
            self.line_start = self.index;
            return;
        }
        if self.wraps() && !space && self.end_x(token, style) > self.limit {
            let mut buf = [0u8; 4];
            for c in token.chars() {
                let c: &str = c.encode_utf8(&mut buf);
                if !self.text.is_empty() && self.end_x(c, style) > self.limit {
                    self.push_line();
                }
                while self.text.is_empty() && (self.x > 0.0 || self.limit < self.wrap) && self.end_x(c, style) > self.limit {
                    self.push_line();
                }
                self.append(c, style);
            }
            return;
        }
        self.append(token, style);
    }
}

fn split_at_utf16(text: &str, units: usize) -> (&str, &str) {
    let mut seen = 0;
    let at = text.char_indices().find(|(_, c)| {
        let reached = seen >= units;
        seen += c.len_utf16();
        reached
    });
    text.split_at(at.map_or(text.len(), |(at, _)| at))
}

pub fn layout(runs: &[StyledRun], base: &RunStyle, wrap_width: Option<f64>, measure: &mut impl Measure) -> RichLayout {
    layout_with_tab_stops(runs, base, wrap_width, &[], measure)
}

pub fn layout_with_tab_stops(
    runs: &[StyledRun],
    base: &RunStyle,
    wrap_width: Option<f64>,
    tab_stops: &[f64],
    measure: &mut impl Measure,
) -> RichLayout {
    let field = Field { width: wrap_width.unwrap_or(f64::INFINITY), wraps: wrap_width.is_some(), multiline: true };
    arrange(runs, (&[], tab_stops), base, field, measure)
}

pub fn layout_with_pictures(
    runs: &[StyledRun],
    pictures: &[Picture],
    base: &RunStyle,
    field: Field,
    measure: &mut impl Measure,
) -> RichLayout {
    arrange(runs, (pictures, &[]), base, field, measure)
}

fn arrange(
    runs: &[StyledRun],
    (pictures, tab_stops): (&[Picture], &[f64]),
    base: &RunStyle,
    field: Field,
    measure: &mut impl Measure,
) -> RichLayout {
    let metrics = measure.metrics(base);
    let wrap = if field.wraps { field.width } else { f64::INFINITY };
    let mut b = Builder {
        measure,
        base: base.clone(),
        wrap,
        lines: Vec::new(),
        fragments: Vec::new(),
        text: String::new(),
        x: 0.0,
        leading: base.leading,
        metrics,
        height: metrics.line_height,
        y: 0.0,
        index: 0,
        line_start: 0,
        limit: wrap,
        field,
        tab_stops,
        pictures: Vec::new(),
    };
    let mut pictures = pictures.iter().copied().peekable();
    for run in runs {
        let (mut start, mut rest) = (run.start, run.text.as_str());
        while let Some(picture) = pictures.next_if(|picture| picture.start <= run.end) {
            let (before, after) = split_at_utf16(rest, picture.start.saturating_sub(start));
            b.text(before, &run.style);
            b.picture(picture);
            start += utf16_len(before);
            rest = after;
        }
        b.text(rest, &run.style);
    }
    pictures.for_each(|picture| b.picture(picture));
    b.close();
    let text_width = b.lines.iter().map(|l| l.width).chain(b.pictures.iter().map(PlacedPicture::right)).fold(0.0, f64::max);
    let text_height =
        if b.pictures.is_empty() && runs.iter().all(|r| r.text.is_empty()) { 0.0 } else { b.lines.iter().map(|l| l.height).sum() };
    RichLayout { pictures: b.pictures, lines: b.lines, text_width, text_height }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollWindow {
    pub first: usize,
    pub end: usize,
    pub offset_y: f64,
    pub max_scroll_v: usize,
}

fn line_at_offset(lines: &[Line], offset: f64) -> usize {
    let mut index = 0;
    for (i, line) in lines.iter().enumerate().skip(1) {
        if line.y > offset {
            break;
        }
        index = i;
    }
    index
}

impl RichLayout {
    pub fn max_scroll_offset(&self, viewport: f64) -> f64 {
        (self.text_height - viewport).max(0.0)
    }

    pub fn max_scroll_v(&self, viewport: f64) -> usize {
        if self.lines.is_empty() {
            return 1;
        }
        line_at_offset(&self.lines, self.max_scroll_offset(viewport)) + 1
    }

    pub fn scroll_window(&self, scroll_v: usize, viewport: f64) -> ScrollWindow {
        if self.lines.is_empty() {
            return ScrollWindow { first: 0, end: 0, offset_y: 0.0, max_scroll_v: 1 };
        }
        let max = self.max_scroll_v(viewport);
        let first = scroll_v.saturating_sub(1).min(max - 1);
        let offset_y = if first == max - 1 { self.max_scroll_offset(viewport) } else { self.lines[first].y.max(0.0) };
        let bottom = offset_y + viewport;
        let mut end = first;
        while end < self.lines.len() && self.lines[end].y < bottom {
            end += 1;
        }
        if end == first {
            end = (first + 1).min(self.lines.len());
        }
        ScrollWindow { first, end, offset_y, max_scroll_v: max }
    }
}

#[cfg(test)]
mod tests;
