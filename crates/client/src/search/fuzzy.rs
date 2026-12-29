const SHORT_WORD: usize = 4;
const LONG_WORD: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Match {
    Phrase,
    Words,
    Typo,
}

pub(super) type Rows = [Vec<usize>; 3];

#[derive(Debug, Default)]
pub struct Query {
    phrase: Vec<char>,
    joined: Vec<char>,
    words: Vec<Vec<char>>,
    text: Vec<char>,
    compact: Vec<char>,
    rows: Rows,
}

fn plain(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'ş' | 'š' | 'ș' => 's',
        'ť' | 'ţ' | 'ț' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        _ => c,
    }
}

pub(super) fn is_combining(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

pub(super) fn fold(text: &str, out: &mut Vec<char>) {
    out.clear();
    for c in text.chars().flat_map(char::to_lowercase).filter(|&c| !is_combining(c)) {
        let c = plain(c);
        if c.is_alphanumeric() {
            out.push(c);
        } else if out.last().is_some_and(|&last| last != ' ') {
            out.push(' ');
        }
    }
    if out.last() == Some(&' ') {
        out.pop();
    }
}

fn contains(text: &[char], part: &[char]) -> bool {
    part.is_empty() || text.windows(part.len()).any(|window| window == part)
}

pub(super) fn typos_allowed(word: &[char]) -> usize {
    match word.len() {
        0..SHORT_WORD => 0,
        SHORT_WORD..LONG_WORD => 1,
        _ => 2,
    }
}

pub(super) fn starts_alike(typed: &[char], word: &[char]) -> bool {
    typed.first() == word.first() || (typed.len() > 1 && word.len() > 1 && typed[0] == word[1] && typed[1] == word[0])
}

pub(super) fn nearest_start(typed: &[char], word: &[char], rows: &mut Rows) -> (usize, usize) {
    let [older, previous, current] = rows;
    older.clear();
    previous.clear();
    previous.extend(0..=word.len());
    for (i, &a) in typed.iter().enumerate() {
        current.clear();
        current.push(i + 1);
        for (j, &b) in word.iter().enumerate() {
            let mut cost = (previous[j] + usize::from(a != b)).min(previous[j + 1] + 1).min(current[j] + 1);
            if i > 0 && j > 0 && a == word[j - 1] && typed[i - 1] == b {
                cost = cost.min(older[j - 1] + 1);
            }
            current.push(cost);
        }
        std::mem::swap(older, previous);
        std::mem::swap(previous, current);
    }
    let ends = previous.iter().enumerate().map(|(end, &typos)| (typos, end));
    ends.min_by_key(|&(typos, end)| (typos, end.abs_diff(typed.len()))).unwrap_or((typed.len(), 0))
}

impl Query {
    pub fn new(typed: &str) -> Self {
        let mut phrase = Vec::new();
        fold(typed, &mut phrase);
        let words: Vec<Vec<char>> = phrase.split(|&c| c == ' ').filter(|w| !w.is_empty()).map(<[char]>::to_vec).collect();
        Self { joined: words.concat(), phrase, words, ..Self::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn find(&mut self, text: &str) -> Option<Match> {
        fold(text, &mut self.text);
        if contains(&self.text, &self.phrase) {
            return Some(Match::Phrase);
        }
        self.compact.clear();
        self.compact.extend(self.text.iter().filter(|&&c| c != ' '));
        if contains(&self.compact, &self.joined) {
            return Some(Match::Words);
        }
        let mut found = Match::Words;
        for typed in &self.words {
            if contains(&self.text, typed) {
                continue;
            }
            let allowed = typos_allowed(typed);
            let rows = &mut self.rows;
            let close = allowed > 0
                && self.text.split(|&c| c == ' ').any(|word| starts_alike(typed, word) && nearest_start(typed, word, rows).0 <= allowed);
            if !close {
                return None;
            }
            found = Match::Typo;
        }
        Some(found)
    }

    pub fn find_in<'a>(&mut self, names: impl IntoIterator<Item = &'a str>, details: impl IntoIterator<Item = &'a str>) -> Option<Match> {
        let named = names.into_iter().filter_map(|name| self.find(name)).min();
        let exact = |found: &Match| *found != Match::Typo;
        named.filter(exact).or_else(|| details.into_iter().filter_map(|text| self.find(text)).filter(exact).min()).or(named)
    }
}

pub fn matching(items: &[String], typed: &str) -> Vec<usize> {
    let mut query = Query::new(typed);
    if query.is_empty() {
        return (0..items.len()).collect();
    }
    let mut found: Vec<_> = items.iter().enumerate().filter_map(|(i, item)| query.find(item).map(|quality| (quality, i))).collect();
    found.sort();
    found.into_iter().map(|(_, i)| i).collect()
}

pub fn keep_best<T>(found: &mut Vec<(Match, T)>) {
    if found.iter().any(|(rank, _)| *rank != Match::Typo) {
        found.retain(|(rank, _)| *rank != Match::Typo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(typed: &str, text: &str) -> Option<Match> {
        Query::new(typed).find(text)
    }

    #[test]
    fn options_are_found_in_any_case_without_accents_and_the_closest_first() {
        let groups: Vec<String> = ["Other World", "[OT] Maestría", "Cafetería", "Test", "Wired Test Zone"].map(String::from).to_vec();
        assert_eq!(matching(&groups, ""), [0, 1, 2, 3, 4]);
        assert_eq!(matching(&groups, "MAESTRIA"), [1]);
        assert_eq!(matching(&groups, "test"), [3, 4]);
        assert_eq!(matching(&groups, "zone wired"), [4]);
        assert!(matching(&groups, "qqqq").is_empty());
    }

    #[test]
    fn accents_case_and_punctuation_do_not_matter() {
        assert_eq!(find("sofa", "Sofá Rojo"), Some(Match::Phrase));
        assert_eq!(find("SOFÁ", "sofa rojo"), Some(Match::Phrase));
        assert_eq!(find("muneco", "Muñeco de nieve"), Some(Match::Phrase));
        assert_eq!(find("n\u{303}u", "Ñu"), Some(Match::Phrase));
        assert_eq!(find("t shirt", "T-Shirt"), Some(Match::Phrase));
    }

    #[test]
    fn words_match_in_any_order_and_without_spaces() {
        assert_eq!(find("rojo sofa", "Sofá de cuero rojo"), Some(Match::Words));
        assert_eq!(find("dragonlamp", "Dragon Lamp"), Some(Match::Words));
        assert_eq!(find("rojo mesa", "Sofá de cuero rojo"), None);
    }

    #[test]
    fn small_typos_are_forgiven_by_the_length_of_the_word() {
        for typed in ["chiar", "chaer", "chairr", "cair", "hcair"] {
            assert_eq!(find(typed, "Black Chair"), Some(Match::Typo), "{typed}");
        }
        assert_eq!(find("dargonlmap", "Dragonlamp"), Some(Match::Typo));
        assert_eq!(find("bed", "Bad"), None);
        assert_eq!(find("table", "Black Chair"), None);
        assert_eq!(find("stair", "Black Chair"), None);
    }

    #[test]
    fn an_unfinished_word_still_forgives_a_typo() {
        assert_eq!(find("drgon", "Dragonlamp"), Some(Match::Typo));
        assert_eq!(find("black chiar", "Black Chairs"), Some(Match::Typo));
    }

    #[test]
    fn details_only_count_when_they_are_spelt_right() {
        let mut query = Query::new("chair");
        assert_eq!(query.find_in(["Lamp"], ["Goes with a chair"]), Some(Match::Phrase));
        assert_eq!(query.find_in(["Chiar"], ["Goes with a chair"]), Some(Match::Phrase));
        assert_eq!(query.find_in(["Lamp"], ["Goes with a chiar"]), None);
        assert_eq!(query.find_in(["Chiar"], [""]), Some(Match::Typo));
    }

    #[test]
    fn an_empty_query_matches_everything() {
        assert!(Query::new(" - ").is_empty());
        assert_eq!(find("", "Anything"), Some(Match::Phrase));
    }

    #[test]
    fn typos_only_count_when_nothing_matches_better() {
        let mut found = vec![(Match::Typo, 1), (Match::Words, 2), (Match::Phrase, 3)];
        keep_best(&mut found);
        assert_eq!(found, [(Match::Words, 2), (Match::Phrase, 3)]);
        let mut found = vec![(Match::Typo, 1)];
        keep_best(&mut found);
        assert_eq!(found.len(), 1);
    }
}
