use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::syntax::{is_hashed, similarity};

const NEW: &str = "new ";
const BEFORE: usize = 260;
const AFTER: usize = 160;
const MOST_SITES: usize = 8;
const LONGEST_SHORT_NAME: usize = 4;
const KEYWORDS: [&str; 14] = ["new", "this", "if", "else", "null", "case", "void", "for", "let", "get", "set", "true", "in", "of"];
const LEAST_ALIKE: f64 = 0.8;
const LEAST_MARGIN: f64 = 0.03;

pub type Site = Vec<String>;

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

fn boundary(code: &str, mut at: usize) -> usize {
    while !code.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn normalized(word: &str, is_property: bool) -> &str {
    if is_hashed(word) {
        "#"
    } else if word.len() > LONGEST_SHORT_NAME || is_property || KEYWORDS.contains(&word) {
        word
    } else {
        "_"
    }
}

fn push_words(text: &str, site: &mut Site) {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < text.len() {
        let end = at + bytes[at..].iter().take_while(|&&byte| is_word(byte)).count();
        if end > at {
            site.push(normalized(&text[at..end], at > 0 && bytes[at - 1] == b'.').to_owned());
            at = end;
        } else {
            let length = text[at..].chars().next().map_or(1, char::len_utf8);
            site.push(text[at..at + length].to_owned());
            at += length;
        }
    }
}

pub fn creation_sites(code: &str, classes: &HashSet<&str>) -> HashMap<String, Vec<Site>> {
    let bytes = code.as_bytes();
    let mut found: HashMap<String, Vec<Site>> = HashMap::new();
    for (start, _) in code.match_indices(NEW) {
        let from = start + NEW.len();
        let end = from + bytes[from..].iter().take_while(|&&byte| is_word(byte)).count();
        let is_operator = start == 0 || !(is_word(bytes[start - 1]) || bytes[start - 1] == b'.');
        let Some(class) = classes.get(&code[from..end]).filter(|_| is_operator) else { continue };
        let sites = found.entry((*class).to_owned()).or_default();
        if sites.len() == MOST_SITES {
            continue;
        }
        let mut site = Site::new();
        push_words(&code[boundary(code, start.saturating_sub(BEFORE))..start], &mut site);
        site.push(NEW.to_owned());
        push_words(&code[end..boundary(code, (end + AFTER).min(code.len()))], &mut site);
        sites.push(site);
    }
    found
}

pub fn alike(left: &[Site], right: &[Site]) -> Option<f64> {
    let (few, many) = if left.len() <= right.len() { (left, right) } else { (right, left) };
    if few.is_empty() {
        return None;
    }
    let closest = |site: &Site| many.iter().map(|other| similarity(site, other)).fold(0.0, f64::max);
    Some(few.iter().map(closest).sum::<f64>() / few.len() as f64)
}

pub fn contradicts(left: &[Site], right: &[Site]) -> bool {
    alike(left, right).is_some_and(|value| value < LEAST_ALIKE)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    Usage,
    Order,
}

fn clear_winner(scores: impl Iterator<Item = Option<f64>>) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    let mut second = 0.0f64;
    for (index, score) in scores.enumerate() {
        let Some(score) = score else { continue };
        match best {
            Some((_, highest)) if score <= highest => second = second.max(score),
            _ => {
                second = second.max(best.map_or(0.0, |(_, highest)| highest));
                best = Some((index, score));
            }
        }
    }
    best.filter(|(_, score)| *score >= LEAST_ALIKE && score - second >= LEAST_MARGIN).map(|(index, _)| index)
}

pub fn pair_by_usage(old: &[&[Site]], new: &[&[Site]]) -> Vec<(usize, usize, Evidence)> {
    let scores: Vec<Vec<Option<f64>>> = old.iter().map(|left| new.iter().map(|right| alike(left, right)).collect()).collect();
    let mut pairs: Vec<(usize, usize, Evidence)> = (0..old.len())
        .filter_map(|left| {
            let right = clear_winner(scores[left].iter().copied())?;
            let is_mutual = clear_winner(scores.iter().map(|row| row[right])) == Some(left);
            is_mutual.then_some((left, right, Evidence::Usage))
        })
        .collect();
    if pairs.windows(2).any(|pair| pair[1].1 <= pair[0].1) {
        return Vec::new();
    }
    let mut starts = (0, 0);
    let mut ordered = Vec::new();
    for (left, right) in pairs.iter().map(|&(left, right, _)| (left, right)).chain([(old.len(), new.len())]) {
        let unused = |sites: &[&[Site]], range: Range<usize>| range.filter(|&index| sites[index].is_empty()).collect::<Vec<_>>();
        let (lefts, rights) = (unused(old, starts.0..left), unused(new, starts.1..right));
        if lefts.len() == rights.len() {
            ordered.extend(lefts.into_iter().zip(rights).map(|(left, right)| (left, right, Evidence::Order)));
        }
        starts = (left + 1, right + 1);
    }
    pairs.extend(ordered);
    pairs.sort_unstable_by_key(|(left, _, _)| *left);
    pairs
}
