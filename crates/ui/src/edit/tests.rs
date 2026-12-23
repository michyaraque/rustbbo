use super::*;

const ADVANCE: f32 = 6.0;

fn line_layout(lines: &[(usize, usize)]) -> FieldLayout {
    let mut layout = FieldLayout::default();
    layout.begin((0.0, 0.0, 200.0, 100.0));
    for (row, &(start, len)) in lines.iter().enumerate() {
        let stops: Vec<f32> = (0..=len).map(|i| i as f32 * ADVANCE).collect();
        layout.push_line(start, 2.0, 2.0 + row as f32 * 12.0, 12.0, &stops);
    }
    layout
}

struct Field {
    text: String,
    selection: Selection,
    rules: Rules,
    layout: FieldLayout,
}

impl Field {
    fn new(text: &str) -> Self {
        let len = text.chars().count();
        Self { text: text.into(), selection: Selection::at(len), rules: Rules::default(), layout: line_layout(&[(0, len)]) }
    }

    fn editor(&mut self) -> Editor<'_> {
        Editor { text: &mut self.text, selection: &mut self.selection, rules: &self.rules, layout: &self.layout }
    }

    fn key(&mut self, key: Key, shift: bool, ctrl: bool) -> Outcome {
        self.editor().key(key, Modifiers { shift, ctrl })
    }
}

#[test]
fn select_all_then_typing_replaces_everything() {
    let mut f = Field::new("hello world");
    f.key(Key::SelectAll, false, false);
    assert_eq!(f.selection, Selection::range(0, 11));
    assert!(f.editor().insert("x"));
    assert_eq!((f.text.as_str(), f.selection), ("x", Selection::at(1)));
}

#[test]
fn arrows_move_the_caret_and_insert_in_the_middle() {
    let mut f = Field::new("abcd");
    f.key(Key::Left, false, false);
    f.key(Key::Left, false, false);
    assert_eq!(f.selection, Selection::at(2));
    f.editor().insert("X");
    assert_eq!((f.text.as_str(), f.selection), ("abXcd", Selection::at(3)));
    f.key(Key::Home, false, false);
    assert_eq!(f.selection, Selection::at(0));
    f.key(Key::Left, false, false);
    assert_eq!(f.selection, Selection::at(0));
    f.key(Key::End, false, false);
    f.key(Key::Right, false, false);
    assert_eq!(f.selection, Selection::at(5));
}

#[test]
fn shift_extends_from_the_anchor_and_backspace_deletes_the_selection() {
    let mut f = Field::new("abcdef");
    f.key(Key::Left, true, false);
    f.key(Key::Left, true, false);
    assert_eq!(f.selection, Selection::range(6, 4));
    f.key(Key::Home, true, false);
    assert_eq!(f.selection, Selection::range(6, 0));
    f.key(Key::Right, true, false);
    assert_eq!(f.selection, Selection::range(6, 1));
    assert!(f.key(Key::Backspace, false, false).changed);
    assert_eq!((f.text.as_str(), f.selection), ("a", Selection::at(1)));
}

#[test]
fn backspace_and_delete_remove_one_char_or_a_word() {
    let mut f = Field::new("one two.three");
    assert!(f.key(Key::Backspace, false, true).changed);
    assert_eq!(f.text, "one two.");
    f.key(Key::Backspace, false, false);
    assert_eq!(f.text, "one two");
    f.key(Key::Home, false, false);
    assert!(f.key(Key::Delete, false, false).changed);
    assert_eq!((f.text.as_str(), f.selection), ("ne two", Selection::at(0)));
    f.key(Key::End, false, false);
    assert!(!f.key(Key::Delete, false, false).changed);
}

#[test]
fn ctrl_arrows_jump_over_words_and_separators() {
    let mut f = Field::new("say hi, (you)");
    f.key(Key::Left, false, true);
    assert_eq!(f.selection.caret, 9);
    f.key(Key::Left, false, true);
    assert_eq!(f.selection.caret, 4);
    f.key(Key::Left, false, true);
    assert_eq!(f.selection.caret, 0);
    f.key(Key::Right, false, true);
    assert_eq!(f.selection.caret, 3);
    f.key(Key::Right, false, true);
    assert_eq!(f.selection.caret, 6);
}

#[test]
fn copy_and_cut_hand_the_selection_to_the_clipboard() {
    let mut f = Field::new("copy me");
    assert_eq!(f.key(Key::Copy, false, false).clipboard, None);
    f.selection = Selection::range(5, 0);
    let copied = f.key(Key::Copy, false, false);
    assert_eq!((copied.clipboard.as_deref(), copied.changed), (Some("copy "), false));
    let cut = f.key(Key::Cut, false, false);
    assert_eq!((cut.clipboard.as_deref(), cut.changed, f.text.as_str()), (Some("copy "), true, "me"));
}

#[test]
fn pasted_text_follows_the_field_rules() {
    let mut f = Field::new("ab");
    f.rules.max_chars = 6;
    f.selection = Selection::at(1);
    assert!(f.editor().insert("line\none"));
    assert_eq!((f.text.as_str(), f.selection), ("alineb", Selection::at(5)));
    assert!(!f.editor().insert("z"));
    f.rules = Rules { multiline: true, ..Rules::default() };
    f.editor().insert("\r");
    assert_eq!(f.text, "aline\rb");
    f.rules = Rules { restrict: Restrict::parse("0-9"), ..Rules::default() };
    f.editor().select_all();
    f.editor().insert("a1b2");
    assert_eq!(f.text, "12");
    assert!(!f.editor().insert("x"));
}

#[test]
fn restrict_reads_ranges_and_escapes_like_a_character_class() {
    let r = Restrict::parse("0123456789\\-,.xba-fA-F").expect("restrict");
    assert!(r.allows('-') && r.allows('5') && r.allows('c') && r.allows('F') && r.allows(','));
    assert!(!r.allows('g') && !r.allows(' '));
    let dash = Restrict::parse("a-").expect("restrict");
    assert!(dash.allows('a') && dash.allows('-') && !dash.allows('b'));
}

#[test]
fn clicks_place_the_caret_at_the_nearest_glyph_edge() {
    let mut f = Field::new("abcdef");
    assert_eq!(f.editor().press(2.0 + 8.0, 5.0, 1, false), Unit::Character);
    assert_eq!(f.selection, Selection::at(1));
    f.editor().press(2.0 + 10.0, 5.0, 1, false);
    assert_eq!(f.selection, Selection::at(2));
    f.editor().press(500.0, 5.0, 1, false);
    assert_eq!(f.selection, Selection::at(6));
    f.editor().press(2.0 + 14.0, 5.0, 1, true);
    assert_eq!(f.selection, Selection::range(6, 2));
}

#[test]
fn double_and_triple_clicks_select_words_and_lines_and_drag_extends_them() {
    let mut f = Field::new("one two three");
    f.layout = line_layout(&[(0, 8), (8, 5)]);
    let x = |i: usize| 2.0 + i as f32 * ADVANCE + 1.0;
    let unit = f.editor().press(x(5), 5.0, 2, false);
    assert_eq!((f.selection, unit.clone()), (Selection::range(4, 7), Unit::Word(4..7)));
    f.editor().drag(x(1), 5.0, &unit);
    assert_eq!(f.selection, Selection::range(7, 0));
    f.editor().drag(x(2), 16.0, &unit);
    assert_eq!(f.selection, Selection::range(4, 13));
    let unit = f.editor().press(x(1), 16.0, 3, false);
    assert_eq!(f.selection, Selection::range(8, 13));
    f.editor().drag(x(1), 5.0, &unit);
    assert_eq!(f.selection, Selection::range(13, 0));
    let mut drag = Field::new("abcdef");
    let unit = drag.editor().press(x(1), 5.0, 1, false);
    drag.editor().drag(x(4), 5.0, &unit);
    assert_eq!(drag.selection, Selection::range(1, 4));
}

#[test]
fn a_double_click_on_a_placeholder_selects_it_whole() {
    let x = |i: usize| 2.0 + i as f32 * ADVANCE + 1.0;
    let mut f = Field::new("a $(my_x.y) b) $(z");
    for (at, selected) in [(2, 2..11), (3, 2..11), (5, 2..11), (10, 2..11), (12, 12..13), (0, 0..1), (17, 17..18)] {
        f.editor().press(x(at), 5.0, 2, false);
        assert_eq!(f.selection, Selection::range(selected.start, selected.end), "at {at}");
    }
}

#[test]
fn up_and_down_keep_the_column_on_multiline_fields_only() {
    let mut f = Field::new("abcdef\nxyz");
    f.layout = line_layout(&[(0, 6), (7, 3)]);
    f.selection = Selection::at(8);
    f.key(Key::Up, false, false);
    assert_eq!(f.selection, Selection::at(8));
    f.rules.multiline = true;
    f.key(Key::Up, false, false);
    assert_eq!(f.selection, Selection::at(1));
    f.key(Key::Up, false, false);
    assert_eq!(f.selection, Selection::at(0));
    f.selection = Selection::at(5);
    f.key(Key::Down, true, false);
    assert_eq!(f.selection, Selection::range(5, 10));
    f.selection = Selection::at(9);
    f.key(Key::Home, false, false);
    assert_eq!(f.selection, Selection::at(7));
    f.key(Key::End, false, false);
    assert_eq!(f.selection, Selection::at(10));
}

#[test]
fn selection_rects_cover_each_line_and_the_view_follows_the_caret() {
    let layout = line_layout(&[(0, 8), (8, 5)]);
    let mut rects = Vec::new();
    layout.selection_rects(6, 10, |r| rects.push(r));
    assert_eq!(rects, vec![
        SelectionRect { x: 38.0, y: 2.0, width: 12.0, height: 12.0 },
        SelectionRect { x: 2.0, y: 14.0, width: 12.0, height: 12.0 },
    ]);
    assert_eq!(layout.caret_rect(8), CaretRect { x: 2.0, y: 14.0, height: 12.0 });
    let mut long = FieldLayout::default();
    long.begin((0.0, 0.0, 40.0, 14.0));
    let stops: Vec<f32> = (0..=20).map(|i| i as f32 * ADVANCE).collect();
    long.push_line(0, 2.0, 2.0, 12.0, &stops);
    long.scroll_to(20);
    assert_eq!(long.scroll, 84.0);
    assert_eq!(long.caret_rect(20).x, 38.0);
    long.scroll_to(0);
    assert_eq!(long.scroll, 0.0);
}

#[test]
fn selections_clamp_after_outside_edits() {
    let s = Selection::range(9, 3).clamp(5);
    assert_eq!((s, s.begin(), s.end()), (Selection::range(5, 3), 3, 5));
    let mut f = Field::new("abc");
    f.selection = Selection::range(10, 12);
    f.key(Key::Left, false, false);
    assert_eq!(f.selection, Selection::at(2));
}

#[test]
fn multiline_fields_scroll_the_caret_line_into_view() {
    let mut layout = FieldLayout::default();
    layout.begin((0.0, 0.0, 200.0, 40.0));
    for row in 0..6 {
        let stops: Vec<f32> = (0..=4).map(|i| i as f32 * ADVANCE).collect();
        layout.push_line(row * 5, 2.0, 2.0 + row as f32 * 12.0, 12.0, &stops);
    }
    layout.scroll_to(0);
    assert_eq!((layout.first_visible_line(), layout.shows(0), layout.shows(20)), (0, true, false));
    layout.scroll_to(20);
    assert_eq!(layout.first_visible_line(), 3);
    assert!(layout.shows(20) && !layout.shows(0));
    assert_eq!(layout.caret_rect(20).y, 14.0);
    assert_eq!(layout.caret_index_at(2.0, 14.0), 20);
    layout.scroll_to(27);
    assert_eq!(layout.first_visible_line(), 3);
    layout.scroll_to(6);
    assert_eq!(layout.first_visible_line(), 1);
}

#[test]
fn multiline_fields_refuse_input_past_their_line_limit() {
    let mut f = Field::new("a\rb");
    f.rules = Rules { multiline: true, max_lines: 3, ..Rules::default() };
    assert!(f.editor().insert("\r"));
    assert_eq!(f.text, "a\rb\r");
    assert!(!f.editor().insert("\r"));
    assert!(!f.editor().insert("x\ry"));
    assert!(f.editor().insert("c"));
    assert_eq!(f.text, "a\rb\rc");
}

#[test]
fn filtered_fields_drop_emoji_from_input_and_keep_the_rest() {
    let mut f = Field::new("hi");
    f.rules = Rules { filter: Some(TextFilter::Emoji), ..Rules::default() };
    assert!(f.editor().insert(" 😀there"));
    assert_eq!((f.text.as_str(), f.selection), ("hi there", Selection::at(8)));
    assert!(!f.editor().insert("😀"));
    assert_eq!(f.text, "hi there");
}
