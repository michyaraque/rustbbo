use ui::edit::{Selection, TextFilter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub selection: Selection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_chars: usize,
    pub filter: Option<TextFilter>,
}

impl Limits {
    fn filtered(self, text: &str) -> String {
        self.filter.map_or_else(|| text.to_string(), |f| f.apply(text))
    }

    fn fits(self, length: usize) -> bool {
        self.max_chars == 0 || length <= self.max_chars
    }

    fn accepts(self, text: &str) -> bool {
        self.filtered(text) == text
    }
}

fn split(message: &Message) -> (String, String, String) {
    let chars: Vec<char> = message.text.chars().collect();
    let selection = message.selection.clamp(chars.len());
    let part = |range: std::ops::Range<usize>| chars[range].iter().collect();
    (part(0..selection.begin()), part(selection.begin()..selection.end()), part(selection.end()..chars.len()))
}

fn length(text: &str) -> usize {
    text.chars().count()
}

pub fn insert(message: &Message, inserted: &str, limits: Limits) -> Option<Message> {
    let filtered = limits.filtered(inserted);
    if filtered.is_empty() && !inserted.is_empty() {
        return None;
    }
    let (before, _, after) = split(message);
    let caret = length(&before) + length(&filtered);
    let text = format!("{before}{filtered}{after}");
    (limits.fits(length(&text)) && limits.accepts(&text)).then(|| Message { text, selection: Selection::at(caret) })
}

pub fn wrap(message: &Message, tag: &str, limits: Limits) -> Option<Message> {
    let (open, close) = (format!("[{tag}]"), format!("[/{tag}]"));
    let (before, selected, after) = split(message);
    let (text, start) = match (before.strip_suffix(open.as_str()), after.strip_prefix(close.as_str())) {
        (Some(before), Some(after)) => (format!("{before}{selected}{after}"), length(before)),
        _ => {
            let text = format!("{before}{open}{selected}{close}{after}");
            if !limits.fits(length(&text)) {
                return None;
            }
            (text, length(&before) + length(&open))
        }
    };
    limits.accepts(&text).then(|| Message { selection: Selection::range(start, start + length(&selected)), text })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Limits = Limits { max_chars: 0, filter: None };

    fn message(text: &str, begin: usize, end: usize) -> Message {
        Message { text: text.into(), selection: Selection::range(begin, end) }
    }

    #[test]
    fn a_tag_wraps_the_selection_and_keeps_it_selected() {
        assert_eq!(wrap(&message("say hello now", 4, 9), "b", FREE), Some(message("say [b]hello[/b] now", 7, 12)));
        assert_eq!(wrap(&message("caf\u{e9} au lait", 0, 4), "red", FREE), Some(message("[red]caf\u{e9}[/red] au lait", 5, 9)));
    }

    #[test]
    fn wrapping_twice_removes_the_tag() {
        let wrapped = wrap(&message("say hello", 4, 9), "i", FREE).unwrap();
        assert_eq!(wrap(&wrapped, "i", FREE), Some(message("say hello", 4, 9)));
        assert_eq!(wrap(&wrapped, "u", FREE), Some(message("say [i][u]hello[/u][/i]", 10, 15)));
    }

    #[test]
    fn an_empty_selection_gets_an_empty_tag_around_the_caret() {
        assert_eq!(wrap(&message("ab", 1, 1), "b", FREE), Some(message("a[b][/b]b", 4, 4)));
    }

    #[test]
    fn a_backwards_selection_wraps_the_same_text() {
        assert_eq!(wrap(&message("abc", 3, 1), "b", FREE), Some(message("a[b]bc[/b]", 4, 6)));
    }

    #[test]
    fn tags_that_do_not_fit_change_nothing_but_can_still_be_removed() {
        let limits = Limits { max_chars: 10, filter: None };
        assert_eq!(wrap(&message("abcd", 0, 4), "b", limits), None);
        assert_eq!(wrap(&message("[b]abcd[/b]", 3, 7), "b", limits), Some(message("abcd", 0, 4)));
    }

    #[test]
    fn inserted_text_replaces_the_selection() {
        assert_eq!(insert(&message("a word b", 2, 6), "$(name)", FREE), Some(message("a $(name) b", 9, 9)));
        assert_eq!(insert(&message("abcdef", 6, 6), "[a]", Limits { max_chars: 8, filter: None }), None);
    }

    #[test]
    fn filtered_characters_are_never_inserted() {
        let limits = Limits { max_chars: 0, filter: Some(TextFilter::Emoji) };
        assert_eq!(insert(&message("hi", 2, 2), "\u{1F600}", limits), None);
        assert_eq!(insert(&message("hi", 2, 2), "!", limits), Some(message("hi!", 3, 3)));
    }
}
