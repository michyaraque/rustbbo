use ahash::AHashMap;

const MAX_CASE_CHANGES: u8 = 2;
const MAX_PUNCTUATION: u8 = 2;
const PUNCTUATION: &str = "_-=?!@:.,;";
const SMALL_PUNCTUATION: &str = ".,:";
const LETTERS: &str = "ÅÄÖåäöŞÇÜĞşçıüğ";
const CONFUSABLE: [&str; 9] = ["0OoÖö", "1lI!", ".,", ";:", "AÅÄaåä", "CÇcç", "GĞgğ", "SŞsş", "UÜuü"];

fn is_allowed(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || PUNCTUATION.contains(letter) || LETTERS.contains(letter)
}

fn is_letter(letter: char) -> bool {
    letter.is_ascii_alphabetic() || LETTERS.contains(letter)
}

fn differ_in_case(a: char, b: char) -> bool {
    is_letter(a) && is_letter(b) && a != b && a.to_lowercase().eq(b.to_lowercase()) && a.to_uppercase().eq(b.to_uppercase())
}

fn group_of(letter: char) -> Option<usize> {
    CONFUSABLE.iter().rposition(|group| group.contains(letter))
}

fn confusable(a: char, b: char) -> bool {
    a != b && group_of(a).is_some_and(|group| group_of(b) == Some(group))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Step {
    left: usize,
    right: usize,
    punctuation: u8,
    case_changes: u8,
}

struct Comparison {
    left: Vec<char>,
    right: Vec<char>,
    known: AHashMap<Step, bool>,
}

impl Comparison {
    fn matches(&mut self, step: Step) -> bool {
        if step.punctuation > MAX_PUNCTUATION || step.case_changes > MAX_CASE_CHANGES {
            return false;
        }
        if let Some(known) = self.known.get(&step) {
            return *known;
        }
        let found = self.follow(step);
        self.known.insert(step, found);
        found
    }

    fn follow(&mut self, step: Step) -> bool {
        let (left, right) = (self.left.get(step.left).copied(), self.right.get(step.right).copied());
        let both = Step { left: step.left + 1, right: step.right + 1, ..step };
        let matched = match (left, right) {
            (None, None) => true,
            (Some(a), Some(b)) if a == b => self.matches(both),
            (Some(a), Some(b)) if differ_in_case(a, b) => self.matches(Step { case_changes: step.case_changes + 1, ..both }),
            (Some(a), Some(b)) if confusable(a, b) => self.matches(both),
            _ => false,
        };
        let skips = |letter: Option<char>| letter.is_some_and(|letter| SMALL_PUNCTUATION.contains(letter));
        let punctuation = step.punctuation + 1;
        matched
            || (skips(left) && self.matches(Step { left: step.left + 1, punctuation, ..step }))
            || (skips(right) && self.matches(Step { right: step.right + 1, punctuation, ..step }))
    }
}

fn imitates(name: &str, known: &str) -> bool {
    if name.is_empty() || known.is_empty() || name == known || !name.chars().all(is_allowed) || !known.chars().all(is_allowed) {
        return false;
    }
    let mut comparison = Comparison { left: name.chars().collect(), right: known.chars().collect(), known: AHashMap::new() };
    comparison.matches(Step { left: 0, right: 0, punctuation: 0, case_changes: 0 })
}

pub fn similar<'a>(name: &str, others: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for other in others {
        if !found.iter().any(|known| known == other) && imitates(name, other) {
            found.push(other.to_string());
        }
    }
    found.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_alike_letters_are_noticed() {
        assert!(imitates("A1ma", "Alma") && imitates("AIma", "Alma") && imitates("P0lly", "Polly"));
        assert!(!imitates("Alma", "Alma") && !imitates("Alma", "Elma") && !imitates("", "Alma"));
        assert!(!imitates("Al ma", "Alma"));
    }

    #[test]
    fn a_few_dots_and_capitals_are_noticed_and_many_are_not() {
        assert!(imitates("Al.ma.", "Alma") && !imitates("A.l.m.a", "Alma"));
        assert!(imitates("tiNA", "tina") && !imitates("TEEN", "teen"));
    }

    #[test]
    fn every_name_is_listed_once() {
        let names = ["Alma", "Nico", "Alma", "A1ma"];
        assert_eq!(similar("AIma", names.into_iter()), ["A1ma", "Alma"]);
    }
}
