use std::sync::LazyLock;

use regex_syntax::hir::{Class, HirKind};

const VARIATION_SELECTOR: char = '\u{FE0F}';
const TEXT_SELECTOR: char = '\u{FE0E}';
const KEYCAP: char = '\u{20E3}';
const JOINER: char = '\u{200D}';
const TAGS: std::ops::RangeInclusive<char> = '\u{E0020}'..='\u{E007F}';

struct Property(Vec<(char, char)>);

impl Property {
    fn load(name: &str) -> Self {
        let hir = regex_syntax::parse(&format!(r"\p{{{name}}}")).expect("unicode property");
        match hir.kind() {
            HirKind::Class(Class::Unicode(class)) => Self(class.ranges().iter().map(|r| (r.start(), r.end())).collect()),
            _ => Self(Vec::new()),
        }
    }

    fn has(&self, c: char) -> bool {
        self.0.binary_search_by(|&(lo, hi)| if hi < c { std::cmp::Ordering::Less } else if lo > c { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }).is_ok()
    }
}

struct Properties {
    emoji: Property,
    presentation: Property,
    modifier: Property,
    modifier_base: Property,
    pictographic: Property,
}

static PROPERTIES: LazyLock<Properties> = LazyLock::new(|| Properties {
    emoji: Property::load("Emoji"),
    presentation: Property::load("Emoji_Presentation"),
    modifier: Property::load("Emoji_Modifier"),
    modifier_base: Property::load("Emoji_Modifier_Base"),
    pictographic: Property::load("Extended_Pictographic"),
});

fn optional(chars: &[char], at: usize, test: impl Fn(char) -> bool) -> usize {
    usize::from(chars.get(at).is_some_and(|&c| test(c)))
}

fn zwj_sequence(p: &Properties, chars: &[char], start: usize) -> Option<usize> {
    let element = |at: usize| -> Option<usize> {
        if !chars.get(at).is_some_and(|&c| p.pictographic.has(c)) {
            return None;
        }
        let mut end = at + 1;
        end += optional(chars, end, |c| c == VARIATION_SELECTOR);
        end += optional(chars, end, |c| p.modifier.has(c));
        Some(end)
    };
    let mut end = element(start)?;
    let mut joined = false;
    while chars.get(end) == Some(&JOINER) {
        let Some(next) = element(end + 1) else { break };
        end = next;
        joined = true;
    }
    joined.then_some(end - start)
}

fn emoji(p: &Properties, chars: &[char], start: usize) -> Option<usize> {
    let c = *chars.get(start)?;
    let next = chars.get(start + 1).copied();
    if matches!(c, '#' | '*' | '0'..='9') {
        let selector = usize::from(next == Some(VARIATION_SELECTOR));
        if chars.get(start + 1 + selector) == Some(&KEYCAP) {
            return Some(2 + selector);
        }
    }
    let head = if p.emoji.has(c) && next == Some(VARIATION_SELECTOR) {
        Some(2)
    } else if (p.modifier_base.has(c) && next.is_some_and(|n| p.modifier.has(n))) || (p.presentation.has(c) && next != Some(TEXT_SELECTOR)) {
        Some(1)
    } else {
        None
    };
    if let Some(head) = head {
        let mut end = start + head;
        end += optional(chars, end, |c| p.modifier.has(c));
        while chars.get(end).is_some_and(|c| TAGS.contains(c)) {
            end += 1;
        }
        return Some(end - start);
    }
    matches!(c, VARIATION_SELECTOR | KEYCAP).then_some(1)
}

fn remove(chars: &[char], matcher: impl Fn(&[char], usize) -> Option<usize>) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut at = 0;
    while at < chars.len() {
        match matcher(chars, at) {
            Some(len) => at += len,
            None => {
                out.push(chars[at]);
                at += 1;
            }
        }
    }
    out
}

pub fn filter(text: &str) -> String {
    let p = &*PROPERTIES;
    let mut chars: Vec<char> = text.chars().collect();
    loop {
        let joined = remove(&chars, |c, at| zwj_sequence(p, c, at));
        let next = remove(&joined, |c, at| emoji(p, c, at));
        if next == chars {
            return next.into_iter().collect();
        }
        chars = next;
    }
}

#[cfg(test)]
mod tests {
    use super::filter;

    #[test]
    fn emoji_and_their_sequences_are_removed() {
        assert_eq!(filter("hola 😀 mundo"), "hola  mundo");
        assert_eq!(filter("👩\u{200D}💻 code"), " code");
        assert_eq!(filter("👍🏽ok"), "ok");
        assert_eq!(filter("1\u{FE0F}\u{20E3}x"), "x");
        assert_eq!(filter("\u{2764}\u{FE0F}love"), "love");
    }

    #[test]
    fn plain_text_digits_and_text_style_symbols_stay() {
        assert_eq!(filter("abc 123 #tag [b]x[/b]"), "abc 123 #tag [b]x[/b]");
        assert_eq!(filter("\u{2764}"), "\u{2764}");
        assert_eq!(filter("ñandú café"), "ñandú café");
    }
}
