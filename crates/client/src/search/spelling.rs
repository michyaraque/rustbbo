use ahash::AHashMap;

use super::fuzzy::{Rows, fold, is_combining, nearest_start, starts_alike, typos_allowed};

struct Word {
    typed: String,
    folded: Vec<char>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !is_combining(c)).filter(|word| !word.is_empty())
}

fn slice(word: &str, start: usize, len: usize) -> String {
    let mut seen = 0;
    word.chars()
        .filter(|&c| {
            if !is_combining(c) {
                seen += 1;
            }
            (start + 1..=start + len).contains(&seen)
        })
        .collect()
}

fn closest(typed: &Word, name: &str, folded: &mut Vec<char>, rows: &mut Rows) -> Option<(usize, String)> {
    words(name)
        .filter_map(|word| {
            fold(word, folded);
            let len = typed.folded.len();
            if let Some(start) = folded.windows(len).position(|part| part == typed.folded) {
                return Some((0, slice(word, start, len)));
            }
            let allowed = typos_allowed(&typed.folded);
            if allowed == 0 || !starts_alike(&typed.folded, folded) {
                return None;
            }
            let (typos, end) = nearest_start(&typed.folded, folded, rows);
            (typos <= allowed).then(|| (typos, slice(word, 0, end)))
        })
        .min_by_key(|(typos, _)| *typos)
}

pub fn correct<'a>(typed: &str, names: impl Iterator<Item = &'a str>) -> Option<String> {
    let typed = typed.trim().to_lowercase();
    let wanted: Vec<Word> = words(&typed)
        .map(|word| {
            let mut folded = Vec::new();
            fold(word, &mut folded);
            Word { typed: word.to_string(), folded }
        })
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let (mut folded, mut rows) = (Vec::new(), Rows::default());
    let mut fewest = usize::MAX;
    let mut votes: AHashMap<String, usize> = AHashMap::new();
    for name in names {
        let name = name.to_lowercase();
        if name.contains(&typed) {
            return None;
        }
        let Some(found) = wanted.iter().map(|word| closest(word, &name, &mut folded, &mut rows)).collect::<Option<Vec<_>>>() else {
            continue;
        };
        let typos: usize = found.iter().map(|(typos, _)| typos).sum();
        if typos < fewest {
            fewest = typos;
            votes.clear();
        }
        if typos == fewest {
            let spelling: Vec<&str> = found.iter().map(|(_, word)| word.as_str()).collect();
            *votes.entry(spelling.join(" ")).or_default() += 1;
        }
    }
    let (best, _) = votes.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))?;
    let same = wanted.iter().map(|word| word.typed.as_str()).eq(best.split(' '));
    (!same).then_some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 6] = ["Black Chair", "Beige Chair", "Garden Chairs", "Sofá Rojo", "Dragonlamp", "Dining Table"];

    fn fixed(typed: &str) -> Option<String> {
        correct(typed, NAMES.into_iter())
    }

    #[test]
    fn a_mistyped_word_becomes_the_nearest_one_in_the_names() {
        assert_eq!(fixed("chiar").as_deref(), Some("chair"));
        assert_eq!(fixed("Blakc Chiar").as_deref(), Some("black chair"));
        assert_eq!(fixed("tabel").as_deref(), Some("table"));
        assert_eq!(fixed("drgon").as_deref(), Some("dragon"));
    }

    #[test]
    fn accents_are_restored_as_the_name_writes_them() {
        assert_eq!(fixed("sofa").as_deref(), Some("sofá"));
        assert_eq!(fixed("rojo sofa").as_deref(), Some("rojo sofá"));
    }

    #[test]
    fn correct_or_unknown_text_is_left_alone() {
        for typed in ["chair", "CHA", "beige chair", "chair black", "umbrella", "bde", " ", "?"] {
            assert_eq!(fixed(typed), None, "{typed}");
        }
    }
}
