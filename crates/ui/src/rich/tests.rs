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

fn with_picture(html: &str, width: f64, picture: Picture) -> RichLayout {
    let parsed = parse(html, None);
    let field = Field { width, wraps: true, multiline: true };
    layout_with_pictures(&resolve(&parsed, &base(), None), &[picture], &base(), field, &mut Mono)
}

#[test]
fn text_flows_beside_a_picture_and_returns_to_the_edge_below_it() {
    let picture = Picture { start: 0, width: 20.0, height: 14.0, align_right: false, hspace: 2.0, vspace: 1.0 };
    let l = with_picture("aa bb cc dd", 60.0, picture);
    assert_eq!((l.pictures[0].x, l.pictures[0].y), (2.0, 1.0));
    assert_eq!(texts(&l), ["aa bb ", "cc dd"]);
    assert_eq!((l.lines[0].fragments[0].x, l.lines[1].fragments[0].x), (24.0, 24.0));
    let l = with_picture("aa bb cc dd ee ff gg", 60.0, picture);
    assert_eq!(l.lines[2].fragments[0].x, 0.0);
    let right = with_picture("aa bb cc dd", 60.0, Picture { align_right: true, ..picture });
    assert_eq!((right.pictures[0].x, right.lines[0].fragments[0].x), (38.0, 0.0));
    assert_eq!(texts(&right)[0], "aa bb ");
}

#[test]
fn blank_lines_stay_beside_a_picture_wider_than_the_field() {
    let picture = Picture { start: 0, width: 80.0, height: 40.0, align_right: false, hspace: 0.0, vspace: 0.0 };
    let page = "<p> </p><p> </p><p> </p><p>aa</p>";
    let (narrow, wide) = (with_picture(page, 60.0, picture), with_picture(page, 200.0, picture));
    assert_eq!(narrow.text_height, wide.text_height);
    let word = |layout: &RichLayout| layout.lines.iter().find(|line| line.text == "aa").map(|line| (line.y, line.fragments[0].x));
    assert_eq!(word(&narrow), Some((45.0, 0.0)));
}

#[test]
fn a_picture_inside_the_text_breaks_its_line_and_gives_the_layout_its_height() {
    let picture = Picture { start: 3, width: 20.0, height: 50.0, align_right: false, hspace: 0.0, vspace: 0.0 };
    let l = with_picture("aa bb", 200.0, picture);
    assert_eq!(texts(&l)[..2], ["aa ", "bb"]);
    assert_eq!((l.pictures[0].y, l.lines[1].fragments[0].x), (15.0, 20.0));
    assert!(l.text_height >= 65.0);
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
    let runs =
        vec![StyledRun { text: "a".into(), start: 0, end: 1, style: base() }, StyledRun { text: "b".into(), start: 1, end: 2, style: big }];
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

#[test]
fn tabs_move_to_the_next_stop_and_then_by_four_blanks() {
    let parsed = parse("a\tb\tc\nddddddd\te", None);
    let runs = resolve(&parsed, &base(), None);
    let l = layout_with_tab_stops(&runs, &base(), Some(500.0), &[30.0], &mut Mono);
    let at = |line: usize| -> Vec<f64> { l.lines[line].fragments.iter().filter(|f| f.text != TAB).map(|f| f.x).collect() };
    assert_eq!((at(0), at(1)), (vec![0.0, 30.0, 48.0], vec![0.0, 48.0]));
    assert_eq!(l.lines[0].text, "a\tb\tc");
}
