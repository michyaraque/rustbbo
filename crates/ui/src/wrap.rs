pub fn paragraphs(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let s = rest?;
        match s.find(['\r', '\n']) {
            Some(i) => {
                let skip = if s[i..].starts_with("\r\n") { 2 } else { 1 };
                rest = Some(&s[i + skip..]);
                Some(&s[..i])
            }
            None => {
                rest = None;
                Some(s)
            }
        }
    })
}

pub fn single_line(text: &str) -> std::borrow::Cow<'_, str> {
    match text.contains(['\r', '\n']) {
        true => text.chars().filter(|c| !matches!(c, '\r' | '\n')).collect::<String>().into(),
        false => text.into(),
    }
}

/// What happens with the spaces between two words when the second one goes to the next line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spaces {
    /// They are part of the text: the ones that do not fit begin the next line, like in the reference.
    #[default]
    Kept,
    /// They stay at the end of the line, even when they do not fit.
    Hanging,
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

fn tokens(text: &str) -> impl Iterator<Item = (usize, usize, bool)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let first = text[at..].chars().next()?;
        let space = is_space(first);
        let len = text[at..].find(|c: char| is_space(c) != space).unwrap_or(text.len() - at);
        let token = (at, at + len, space);
        at += len;
        Some(token)
    })
}

fn char_offset(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i)
}

fn count_fitting(head: &str, tail: &str, width: f32, measure: &mut impl FnMut(&str) -> f32, buf: &mut String) -> usize {
    let (mut low, mut high) = (0, tail.chars().count());
    while low < high {
        let mid = (low + high).div_ceil(2);
        buf.clear();
        buf.push_str(head);
        buf.push_str(&tail[..char_offset(tail, mid)]);
        if measure(buf) <= width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

pub fn wrap_paragraph<'a>(text: &'a str, width: f32, spaces: Spaces, mut measure: impl FnMut(&str) -> f32, out: &mut Vec<&'a str>) {
    if text.is_empty() {
        out.push(text);
        return;
    }
    let pushed = out.len();
    let mut buf = String::new();
    let (mut start, mut end) = (0, 0);
    for (token_start, token_end, space) in tokens(text) {
        let mut p = token_start;
        while p < token_end {
            if measure(&text[start..token_end]) <= width {
                end = token_end;
                break;
            }
            if end > start {
                if space && spaces == Spaces::Hanging {
                    out.push(&text[start..end]);
                    (start, end) = (token_end, token_end);
                    break;
                }
                if space {
                    let fit = count_fitting(&text[start..end], &text[p..token_end], width, &mut measure, &mut buf);
                    if fit > 0 {
                        p += char_offset(&text[p..token_end], fit);
                        end = p;
                    }
                }
                out.push(&text[start..end]);
                start = end;
                continue;
            }
            let fit = count_fitting("", &text[p..token_end], width, &mut measure, &mut buf).max(1);
            p += char_offset(&text[p..token_end], fit);
            out.push(&text[start..p]);
            start = p;
            end = p;
        }
    }
    if end > start || out.len() == pushed {
        out.push(&text[start..end]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mono(s: &str) -> f32 {
        s.chars().count() as f32 * 6.0
    }

    fn wrap(text: &str, width: f32) -> Vec<&str> {
        let mut out = Vec::new();
        for p in paragraphs(text) {
            wrap_paragraph(p, width, Spaces::Kept, mono, &mut out);
        }
        out
    }

    #[test]
    fn paragraphs_split_on_every_flash_line_break() {
        assert_eq!(paragraphs("a\rb\r\nc\nd").collect::<Vec<_>>(), ["a", "b", "c", "d"]);
        assert_eq!(paragraphs("").collect::<Vec<_>>(), [""]);
        assert_eq!(paragraphs("a\r\r").collect::<Vec<_>>(), ["a", "", ""]);
    }

    #[test]
    fn words_move_to_the_next_line_keeping_their_spaces() {
        assert_eq!(wrap("aa bb cc", 24.0), ["aa ", "bb ", "cc"]);
        assert_eq!(wrap("aa bb cc", 36.0), ["aa bb ", "cc"]);
        assert_eq!(wrap("aa bb cc", 30.0), ["aa bb", " cc"]);
    }

    #[test]
    fn a_line_never_begins_with_a_space_that_hangs() {
        let wrap = |text| {
            let mut out = Vec::new();
            wrap_paragraph(text, 30.0, Spaces::Hanging, mono, &mut out);
            out
        };
        assert_eq!(wrap("aa bb cc"), ["aa bb", "cc"]);
        assert_eq!(wrap("aaaaa bbbbb  c"), ["aaaaa", "bbbbb", "c"]);
        assert_eq!(wrap("aaaaa "), ["aaaaa"]);
        assert_eq!(wrap("  a"), ["  a"]);
    }

    #[test]
    fn long_words_break_by_characters() {
        assert_eq!(wrap("abcdefghij", 24.0), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("x abcdefgh", 24.0), ["x ", "abcd", "efgh"]);
    }

    #[test]
    fn a_too_narrow_field_still_takes_one_character_per_line() {
        assert_eq!(wrap("abc", 1.0), ["a", "b", "c"]);
    }

    #[test]
    fn empty_paragraphs_keep_their_line() {
        assert_eq!(wrap("a\n\nb", 60.0), ["a", "", "b"]);
    }

    #[test]
    fn single_line_fields_drop_line_breaks() {
        assert_eq!(single_line("a\r\nb\rc"), "abc");
        assert!(matches!(single_line("abc"), std::borrow::Cow::Borrowed(_)));
    }
}
