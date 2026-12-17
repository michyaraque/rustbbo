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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub bold: bool,
    pub color: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String, Look),
    Break,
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
    Plain,
    Colour(u32),
}

fn tag(name: &str, text_color: u32) -> Option<Tag> {
    match name {
        "b" => Some(Tag::Bold),
        "i" | "u" => Some(Tag::Plain),
        other => colour(other, text_color).map(Tag::Colour),
    }
}

fn pair_tags(tokens: &[&str], text_color: u32) -> Vec<Option<Tag>> {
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

pub fn parse(text: &str, notification: bool, text_color: u32) -> Vec<Piece> {
    let (text, base) = leading_colour(text, text_color);
    let mut out = Vec::new();
    if !notification {
        push_text(&mut out, text, base);
        return out;
    }
    let tokens = tokenize(text);
    let paired = pair_tags(&tokens, text_color);
    let (mut bold, mut colours) = (0usize, Vec::new());
    for (token, pairing) in tokens.iter().zip(&paired) {
        let closing = token.starts_with("[/");
        match pairing {
            Some(Tag::Bold) if closing => bold = bold.saturating_sub(1),
            Some(Tag::Bold) => bold += 1,
            Some(Tag::Colour(_)) if closing => {
                colours.pop();
            }
            Some(Tag::Colour(c)) => colours.push(*c),
            Some(Tag::Plain) => {}
            None => {
                let look = Look { bold: base.bold || bold > 0, color: colours.last().copied().or(base.color) };
                push_text(&mut out, token, look);
            }
        }
    }
    out
}

fn leading_colour(text: &str, text_color: u32) -> (&str, Look) {
    for (name, c) in palette(text_color) {
        if let Some(rest) = text.strip_prefix('@').and_then(|t| t.strip_prefix(name)).and_then(|t| t.strip_prefix('@')) {
            return (rest.strip_prefix(' ').unwrap_or(rest), Look { bold: false, color: Some(*c) });
        }
    }
    (text, Look::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str, bold: bool, color: Option<u32>) -> Piece {
        Piece::Text(s.into(), Look { bold, color })
    }

    #[test]
    fn notification_markup_becomes_bold_and_coloured_runs() {
        let pieces = parse("Hi [b]big[/b] [red]hot[/red]\rnext", true, 0);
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
    fn markup_is_literal_outside_notifications_and_unpaired_tags_stay() {
        assert_eq!(parse("[b]x[/b]", false, 0), vec![text("[b]x[/b]", false, None)]);
        assert_eq!(parse("[b]x", true, 0), vec![text("[b]", false, None), text("x", false, None)]);
        assert_eq!(parse("[blue]x[/blue]", true, WHITE), vec![text("x", false, Some(7057151))]);
    }

    #[test]
    fn leading_colour_tags_apply_to_every_style() {
        assert_eq!(parse("@green@ hola", false, 0), vec![text("hola", false, Some(32768))]);
    }
}
