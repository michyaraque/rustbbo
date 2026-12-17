use super::*;
use crate::html::{parse, resolve};

struct Mono;

impl Measure for Mono {
    fn width(&mut self, style: &RunStyle, text: &str) -> f64 {
        text.chars().count() as f64 * style.font_size / 2.0
    }

    fn metrics(&mut self, style: &RunStyle) -> LineMetrics {
        let (ascent, descent) = (style.font_size, style.font_size / 4.0);
        LineMetrics { ascent, descent, line_gap: 0.0, line_height: ascent + descent + style.leading, baseline: ascent }
    }
}

fn base() -> RunStyle {
    RunStyle {
        bold: false,
        italic: false,
        underline: false,
        color: 0,
        href: None,
        css_class: None,
        font_family: "Ubuntu".into(),
        font_size: 12.0,
        leading: 0.0,
    }
}

fn lay(html: &str, wrap: Option<f64>) -> RichLayout {
    let parsed = parse(html, None);
    layout(&resolve(&parsed, &base(), None), &base(), wrap, &mut Mono)
}

fn texts(layout: &RichLayout) -> Vec<&str> {
    layout.lines.iter().map(|l| l.text.as_str()).collect()
}

#[test]
fn words_wrap_and_keep_trailing_spaces_but_drop_leading_ones() {
    let l = lay("aa bb cc", Some(30.0));
    assert_eq!(texts(&l), ["aa bb ", "cc"]);
    assert_eq!(l.lines[1].y, 15.0);
    assert_eq!(l.text_height, 30.0);
}

#[test]
fn long_words_break_by_characters_and_line_breaks_start_new_lines() {
    let l = lay("abcdefgh<br>x", Some(18.0));
    assert_eq!(texts(&l), ["abc", "def", "gh", "x"]);
    assert_eq!(l.lines[3].start, 9);
}

#[test]
fn styled_fragments_merge_and_line_height_grows_with_the_tallest_run() {
    let l = lay("a<b>b</b><font color=\"#ff0000\">c</font>", None);
    let line = &l.lines[0];
    assert_eq!(line.fragments.len(), 3);
    assert_eq!(line.fragments[1].x, 6.0);
    let merged = lay("ab<b></b>cd", None);
    assert_eq!(merged.lines[0].fragments.len(), 1);
    assert_eq!(merged.lines[0].fragments[0].text, "abcd");
}

#[test]
fn mixed_sizes_combine_their_metrics_with_the_first_leading() {
    let big = RunStyle { font_size: 24.0, leading: 5.0, ..base() };
    let runs = vec![
        StyledRun { text: "a".into(), start: 0, end: 1, style: base() },
        StyledRun { text: "b".into(), start: 1, end: 2, style: big },
    ];
    let l = layout(&runs, &base(), None, &mut Mono);
    assert_eq!(l.lines[0].metrics.line_height, 24.0 + 6.0);
    assert_eq!(l.lines[0].metrics.baseline, 24.0);
}

#[test]
fn scrolling_snaps_to_lines_and_ends_at_the_bottom_of_the_text() {
    let l = lay("a<br>b<br>c<br>d<br>e", None);
    let viewport = 40.0;
    assert_eq!(l.max_scroll_v(viewport), 3);
    let top = l.scroll_window(1, viewport);
    assert_eq!((top.first, top.end, top.offset_y), (0, 3, 0.0));
    let bottom = l.scroll_window(9, viewport);
    assert_eq!((bottom.first, bottom.offset_y), (2, 35.0));
    assert_eq!(bottom.end, 5);
}
