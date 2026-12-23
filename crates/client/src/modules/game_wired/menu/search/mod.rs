mod texts;

use std::rc::Rc;

use ui::layout::Node;

use super::{set_caption, set_visible};
use crate::search::fuzzy::{Match, Query, keep_best};

pub const VIEW: &str = "variable_search";
pub const INPUT: &str = "variable_search_input";
pub const CLEAR: &str = "clear_variable_search";
const HINT: &str = "variable_search_hint";
const COUNT: &str = "variable_search_count";
const CARET: &str = "caret";
const GAP: i32 = 2;

pub type Marks = Rc<[String]>;

pub struct VariableSearch {
    typed: String,
    query: Query,
    marks: Marks,
    found: usize,
    total: usize,
}

impl Default for VariableSearch {
    fn default() -> Self {
        Self { typed: String::new(), query: Query::default(), marks: Rc::from([]), found: 0, total: 0 }
    }
}

fn marks(typed: &str) -> Marks {
    typed.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

impl VariableSearch {
    pub fn text(&self) -> &str {
        &self.typed
    }

    pub fn marks(&self) -> Marks {
        Rc::clone(&self.marks)
    }

    pub fn type_text(&mut self, text: &str) -> bool {
        if self.typed == text {
            return false;
        }
        self.typed = text.to_owned();
        self.query = Query::new(text);
        self.marks = marks(text);
        true
    }

    fn quality(&mut self, name: &str, value: &str) -> Option<Match> {
        let named = self.query.find(name);
        let valued = self.query.find(value).filter(|found| *found != Match::Typo);
        named.into_iter().chain(valued).min()
    }

    pub fn filter<T>(&mut self, rows: Vec<T>, words: impl Fn(&T) -> (String, String)) -> Vec<T> {
        self.total = rows.len();
        let rows = if self.query.is_empty() {
            rows
        } else {
            let mut found: Vec<(Match, T)> = Vec::new();
            for row in rows {
                let (name, value) = words(&row);
                if let Some(quality) = self.quality(&name, &value) {
                    found.push((quality, row));
                }
            }
            keep_best(&mut found);
            found.into_iter().map(|(_, row)| row).collect()
        };
        self.found = rows.len();
        rows
    }

    pub fn forget_rows(&mut self) {
        (self.found, self.total) = (0, 0);
    }

    pub fn write(&self, node: &mut Node, language: &str) {
        let texts = texts::of(language);
        let is_counted = !self.query.is_empty() && self.total > 0;
        set_caption(node, HINT, texts.hint);
        set_caption(node, INPUT, self.typed.as_str());
        set_caption(node, COUNT, texts.count(self.found, self.total));
        set_visible(node, HINT, self.typed.is_empty());
        set_visible(node, CLEAR, !self.typed.is_empty());
        set_visible(node, COUNT, is_counted);
        let (Some(hint), Some(count)) = (node.find(HINT).map(|hint| hint.rect), node.find(COUNT).map(|count| count.rect)) else { return };
        if let Some(input) = node.find_mut(INPUT) {
            input.rect.w = if is_counted { count.x - GAP - input.rect.x } else { hint.w };
        }
    }
}

pub fn show_caret(node: &mut Node) {
    if let Some(input) = node.find_mut(INPUT) {
        input.vars.insert(CARET.into(), "true".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: [(&str, &str); 6] = [
        ("player_score", "15031"),
        ("player_score.creation_time", "Hidden"),
        ("player_score.creation_time.day", "11"),
        ("pos_y", "61"),
        ("test2", "50 (00:50)"),
        ("time_to_promotion", "Hidden"),
    ];

    fn found(typed: &str) -> Vec<&'static str> {
        let mut search = VariableSearch::default();
        search.type_text(typed);
        search.filter(ROWS.to_vec(), |(name, value)| ((*name).to_owned(), (*value).to_owned())).into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn words_of_the_name_are_found_in_the_order_of_the_list() {
        assert_eq!(found("score time"), ["player_score.creation_time", "player_score.creation_time.day"]);
        assert_eq!(found("time"), ["player_score.creation_time", "player_score.creation_time.day", "time_to_promotion"]);
        assert_eq!(found("").len(), ROWS.len());
    }

    #[test]
    fn values_are_found_too() {
        assert_eq!(found("15031"), ["player_score"]);
        assert_eq!(found("00:50"), ["test2"]);
        assert_eq!(found("hidden"), ["player_score.creation_time", "time_to_promotion"]);
    }

    #[test]
    fn a_typo_is_forgiven_only_when_nothing_is_written_like_that() {
        assert_eq!(found("scroe"), ["player_score", "player_score.creation_time", "player_score.creation_time.day"]);
        assert_eq!(found("promotoin"), ["time_to_promotion"]);
        assert!(found("nothing like it").is_empty());
    }

    #[test]
    fn the_field_says_how_many_there_are_and_can_be_emptied() {
        let named = |name: &str, x: i32, w: i32| Node { name: name.into(), rect: ui::skin::Rect::new(x, 0, w, 15), ..Node::default() };
        let mut node = Node { children: vec![named(HINT, 21, 172), named(COUNT, 118, 62), named(INPUT, 21, 172), named(CLEAR, 180, 19)], ..Node::default() };
        let mut search = VariableSearch::default();
        search.type_text("score");
        search.filter(ROWS.to_vec(), |(name, value)| ((*name).to_owned(), (*value).to_owned()));
        search.write(&mut node, "es");
        assert_eq!(node.find(COUNT).map(|count| (count.visible, count.caption.as_str())), Some((true, "3 de 6")));
        assert_eq!(node.find(INPUT).map(|input| (input.rect.w, input.caption.as_str())), Some((95, "score")));
        assert!(node.find(CLEAR).is_some_and(|clear| clear.visible) && node.find(HINT).is_some_and(|hint| !hint.visible));
        search.type_text("");
        search.write(&mut node, "es");
        assert!(node.find(CLEAR).is_some_and(|clear| !clear.visible) && node.find(COUNT).is_some_and(|count| !count.visible));
        assert_eq!(node.find(INPUT).map(|input| input.rect.w), Some(172));
    }
}
