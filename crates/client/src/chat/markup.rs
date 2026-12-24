use std::borrow::Cow;

use ui::html::RunStyle;

const COLOURS: [(&str, u32); 8] = [
    ("red", 9115929),
    ("orange", 10238720),
    ("yellow", 7297792),
    ("green", 32768),
    ("cyan", 32639),
    ("blue", 19609),
    ("purple", 4980812),
    ("pink", 10228827),
];
const COLOURS_ON_WHITE: [(&str, u32); 8] = [
    ("red", 16745861),
    ("orange", 16751445),
    ("yellow", 16769126),
    ("green", 6738794),
    ("cyan", 5233370),
    ("blue", 7057151),
    ("purple", 12688127),
    ("pink", 16745919),
];
const WHITE: u32 = 0xFFFFFF;
const TAB_TOKEN: &str = "[a]";
const LITERAL_TAB: &str = "    ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String, Look),
    Break,
    Tab,
    MeasuredTab,
}

impl Piece {
    pub fn ends_cell(&self) -> bool {
        matches!(self, Self::Tab | Self::MeasuredTab)
    }
}

pub fn plain(pieces: &[Piece]) -> String {
    let said = |piece: &'_ Piece| match piece {
        Piece::Text(text, _) => text.clone(),
        Piece::Break => "\n".to_owned(),
        Piece::Tab | Piece::MeasuredTab => "\t".to_owned(),
    };
    pieces.iter().map(said).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    Literal,
    Html,
    Tags,
    TagsAndColumns,
}

fn palette(text_color: u32) -> &'static [(&'static str, u32); 8] {
    if text_color == WHITE { &COLOURS_ON_WHITE } else { &COLOURS }
}

fn colour(name: &str, text_color: u32) -> Option<u32> {
    palette(text_color).iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

fn tokenize(text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let (mut start, mut open) = (0, false);
    for (i, c) in text.char_indices() {
        if c == '[' {
            if i > start {
                tokens.push(&text[start..i]);
            }
            start = i;
            open = true;
        } else if c == ']' && open {
            tokens.push(&text[start..=i]);
            start = i + 1;
            open = false;
        }
    }
    if start < text.len() {
        tokens.push(&text[start..]);
    }
    tokens
}

fn is_markup(token: &str) -> bool {
    let bytes = token.as_bytes();
    bytes.first() == Some(&b'[') && bytes.last() == Some(&b']') && (bytes.get(1) == Some(&b'/') || (bytes.len() > 2 && bytes.len() <= 10))
}

#[derive(Clone, Copy)]
enum Tag {
    Bold,
    Italic,
    Underline,
    Colour(u32),
}

fn tag(name: &str, text_color: u32) -> Option<Tag> {
    match name {
        "b" => Some(Tag::Bold),
        "i" => Some(Tag::Italic),
        "u" => Some(Tag::Underline),
        other => colour(other, text_color).map(Tag::Colour),
    }
}

fn pair_tags(tokens: &[Cow<str>], text_color: u32) -> Vec<Option<Tag>> {
    let mut paired = vec![None; tokens.len()];
    let mut stack: Vec<(String, usize)> = Vec::new();
    for (i, token) in tokens.iter().enumerate().filter(|(_, t)| is_markup(t)) {
        let name = token[1..token.len() - 1].to_ascii_lowercase();
        if let Some(closing) = name.strip_prefix('/') {
            if stack.last().is_some_and(|(open, _)| open == closing) {
                let (open, at) = stack.pop().expect("checked");
                if let Some(t) = tag(&open, text_color) {
                    paired[at] = Some(t);
                    paired[i] = Some(t);
                }
            }
        } else if tag(&name, text_color).is_some() {
            stack.push((name, i));
        }
    }
    paired
}

fn push_text(out: &mut Vec<Piece>, text: &str, look: Look) {
    for (i, line) in text.split(['\r', '\n']).enumerate() {
        if i > 0 {
            out.push(Piece::Break);
        }
        if !line.is_empty() {
            out.push(Piece::Text(line.to_string(), look));
        }
    }
}

fn push_html(out: &mut Vec<Piece>, html: &str, color: u32, text_color: u32) {
    let base = RunStyle { color, ..RunStyle::default() };
    for run in ui::html::resolve(&ui::html::parse(html, None), &base, None) {
        let RunStyle { bold, italic, underline, color, .. } = run.style;
        push_text(out, &run.text, Look { bold, italic, underline, color: (color != text_color).then_some(color) });
    }
}

fn is_tab(token: &str) -> bool {
    token.eq_ignore_ascii_case(TAB_TOKEN)
}

fn tokens_with_columns(text: &str) -> Vec<Cow<'_, str>> {
    let blank = [' ', '\t'];
    let mut tokens: Vec<Cow<str>> = tokenize(text).into_iter().map(Cow::Borrowed).collect();
    if !tokens.iter().any(|t| is_tab(t)) {
        return tokens;
    }
    for i in 0..tokens.len() {
        if !is_tab(&tokens[i]) {
            continue;
        }
        if let Some(before) = i.checked_sub(1).and_then(|p| tokens.get_mut(p)) {
            *before = Cow::Owned(before.trim_end_matches(blank).to_string());
        }
        if let Some(after) = tokens.get_mut(i + 1) {
            *after = Cow::Owned(after.trim_start_matches(blank).to_string());
        }
    }
    tokens.into_iter().map(|t| Cow::Owned(t.replace('\t', LITERAL_TAB))).collect()
}

fn hide_terminal_tabs(mut pieces: Vec<Piece>) -> Vec<Piece> {
    for row in pieces.split_mut(|piece| *piece == Piece::Break) {
        let Some(at) = row.iter().rposition(|piece| *piece == Piece::Tab) else { continue };
        let is_visible = |piece: &Piece| matches!(piece, Piece::Text(text, _) if text.contains(|c| c != ' ' && c != '\t'));
        if !row[at..].iter().any(is_visible) {
            row[at] = Piece::MeasuredTab;
        }
    }
    pieces
}

pub fn parse(text: &str, markup: Markup, text_color: u32) -> Vec<Piece> {
    let (text, base) = leading_colour(text, text_color);
    let mut out = Vec::new();
    let tokens = match markup {
        Markup::Literal => {
            push_text(&mut out, text, base);
            return out;
        }
        Markup::Html => {
            push_html(&mut out, text, base.color.unwrap_or(text_color), text_color);
            return out;
        }
        Markup::Tags => tokenize(text).into_iter().map(Cow::Borrowed).collect(),
        Markup::TagsAndColumns => tokens_with_columns(text),
    };
    let paired = pair_tags(&tokens, text_color);
    let (mut bold, mut italic, mut underline, mut colours) = (0usize, 0usize, 0usize, Vec::new());
    for (token, pairing) in tokens.iter().zip(&paired) {
        let count = |depth: usize| if token.starts_with("[/") { depth.saturating_sub(1) } else { depth + 1 };
        match pairing {
            Some(Tag::Bold) => bold = count(bold),
            Some(Tag::Italic) => italic = count(italic),
            Some(Tag::Underline) => underline = count(underline),
            Some(Tag::Colour(_)) if token.starts_with("[/") => {
                colours.pop();
            }
            Some(Tag::Colour(c)) => colours.push(*c),
            None if markup == Markup::TagsAndColumns && is_tab(token) => out.push(Piece::Tab),
            None => {
                let look = Look {
                    bold: bold > 0,
                    italic: italic > 0,
                    underline: underline > 0,
                    color: colours.last().copied().or(base.color),
                };
                push_text(&mut out, token, look);
            }
        }
    }
    if markup == Markup::TagsAndColumns { hide_terminal_tabs(out) } else { out }
}

fn leading_colour(text: &str, text_color: u32) -> (&str, Look) {
    for (name, c) in palette(text_color) {
        if let Some(rest) = text.strip_prefix('@').and_then(|t| t.strip_prefix(name)).and_then(|t| t.strip_prefix('@')) {
            return (rest.strip_prefix(' ').unwrap_or(rest), Look { color: Some(*c), ..Look::default() });
        }
    }
    (text, Look::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str, bold: bool, color: Option<u32>) -> Piece {
        Piece::Text(s.into(), Look { bold, color, ..Look::default() })
    }

    #[test]
    fn notification_markup_becomes_bold_and_coloured_runs() {
        let pieces = parse("Hi [b]big[/b] [red]hot[/red]\rnext", Markup::Tags, 0);
        assert_eq!(
            pieces,
            vec![
                text("Hi ", false, None),
                text("big", true, None),
                text(" ", false, None),
                text("hot", false, Some(9115929)),
                Piece::Break,
                text("next", false, None)
            ]
        );
    }

    #[test]
    fn a_text_is_told_without_its_marks() {
        assert_eq!(plain(&parse("@red@ Hi [b]big[/b]\rone[a]two", Markup::TagsAndColumns, 0)), "Hi big\none\ttwo");
    }

    #[test]
    fn markup_is_literal_outside_notifications_and_unpaired_tags_stay() {
        assert_eq!(parse("[b]x[/b]", Markup::Literal, 0), vec![text("[b]x[/b]", false, None)]);
        assert_eq!(parse("[b]x", Markup::Tags, 0), vec![text("[b]", false, None), text("x", false, None)]);
        assert_eq!(parse("[blue]x[/blue]", Markup::Tags, WHITE), vec![text("x", false, Some(7057151))]);
    }

    #[test]
    fn the_plugins_know_every_colour() {
        assert!(palette(0).iter().map(|(name, _)| *name).eq(plugins::events::INKS));
    }

    #[test]
    fn html_tags_become_runs_and_never_show() {
        assert_eq!(parse("<b>6...  7...</b>", Markup::Html, 0), vec![text("6...  7...", true, None)]);
        assert_eq!(
            parse("Hi <font color=\"#336699\">you</font><br>a &lt; b", Markup::Html, 0),
            vec![text("Hi ", false, None), text("you", false, Some(0x336699)), Piece::Break, text("a < b", false, None)]
        );
        assert_eq!(parse("<b>x</b>", Markup::Literal, 0), vec![text("<b>x</b>", false, None)]);
    }

    #[test]
    fn leading_colour_tags_apply_to_every_style() {
        assert_eq!(parse("@green@ hola", Markup::Literal, 0), vec![text("hola", false, Some(32768))]);
    }

    #[test]
    fn italic_and_underlined_runs_nest_with_the_others() {
        let look = |italic, underline| Look { italic, underline, ..Look::default() };
        assert_eq!(
            parse("[i]a[u]b[/u][/i]c", Markup::Tags, 0),
            vec![Piece::Text("a".into(), look(true, false)), Piece::Text("b".into(), look(true, true)), text("c", false, None)]
        );
    }

    #[test]
    fn column_tags_lose_the_spaces_around_them() {
        let plain = |s: &str| text(s, false, None);
        assert_eq!(
            parse("Red [a] 3\nBlue\tteam[A]12", Markup::TagsAndColumns, 0),
            vec![plain("Red"), Piece::Tab, plain("3"), Piece::Break, plain("Blue    team"), Piece::Tab, plain("12")]
        );
        assert_eq!(parse("Red [a] 3", Markup::Tags, 0), vec![plain("Red "), plain("[a]"), plain(" 3")]);
        assert_eq!(parse("a\tb", Markup::TagsAndColumns, 0), vec![plain("a\tb")]);
    }

    #[test]
    fn a_column_without_content_at_the_end_of_a_row_is_only_measured() {
        let plain = |s: &str| text(s, false, None);
        assert_eq!(parse("a[a]b[a]", Markup::TagsAndColumns, 0), vec![plain("a"), Piece::Tab, plain("b"), Piece::MeasuredTab]);
        assert_eq!(parse("a[a]\n[a]b", Markup::TagsAndColumns, 0), vec![plain("a"), Piece::MeasuredTab, Piece::Break, Piece::Tab, plain("b")]);
    }
}
