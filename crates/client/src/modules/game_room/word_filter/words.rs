const SELECTED: u32 = 0x9A_B8_D9;
const HOVERED: u32 = 0xB6_D9_FF;
const ODD: u32 = 0xFF_FF_FF;
const EVEN: u32 = 0xE9_E9_E1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub word: String,
    pub removed: bool,
    pub color: u32,
}

#[derive(Debug, Default)]
pub struct Words {
    known: Vec<String>,
    rows: Vec<Row>,
    selected: Option<usize>,
}

impl Words {
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    fn color(&self, row: usize) -> u32 {
        match row {
            _ if self.selected == Some(row) => SELECTED,
            _ if row.is_multiple_of(2) => EVEN,
            _ => ODD,
        }
    }

    pub fn learn(&mut self, words: Vec<String>) {
        for word in words {
            if !self.known.contains(&word) {
                self.known.push(word);
            }
        }
        self.rows =
            self.known.iter().enumerate().map(|(row, word)| Row { word: word.clone(), removed: false, color: self.color(row) }).collect();
    }

    pub fn select(&mut self, row: usize) {
        self.selected = Some(row);
        for index in 0..self.known.len().min(self.rows.len()) {
            self.rows[index].color = self.color(index);
        }
    }

    pub fn enter(&mut self, row: usize) {
        if let Some(row) = self.rows.get_mut(row) {
            row.color = HOVERED;
        }
    }

    pub fn leave(&mut self, row: usize) {
        let color = self.color(row);
        if let Some(row) = self.rows.get_mut(row) {
            row.color = color;
        }
    }

    pub fn remove_selected(&mut self) -> Option<String> {
        let row = self.rows.get_mut(self.selected?)?;
        row.removed = true;
        let word = row.word.clone();
        if let Some(at) = self.known.iter().position(|known| *known == word) {
            self.known.remove(at);
        }
        Some(word)
    }

    pub fn forget(&mut self) {
        self.known.clear();
        self.rows.clear();
        self.selected = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn new_words_join_the_known_ones() {
        let mut filter = Words::default();
        filter.learn(words(&["plum", "fig"]));
        filter.learn(words(&["fig", "pear"]));
        let shown: Vec<&str> = filter.rows().iter().map(|row| row.word.as_str()).collect();
        assert_eq!(shown, ["plum", "fig", "pear"]);
        assert_eq!((filter.rows()[0].color, filter.rows()[1].color), (EVEN, ODD));
    }

    #[test]
    fn the_selected_word_is_removed_and_stays_hidden() {
        let mut filter = Words::default();
        filter.learn(words(&["plum", "fig"]));
        assert_eq!(filter.remove_selected(), None);
        filter.select(1);
        assert_eq!(filter.rows()[1].color, SELECTED);
        assert_eq!(filter.remove_selected().as_deref(), Some("fig"));
        assert!(filter.rows()[1].removed);
        filter.learn(Vec::new());
        assert_eq!(filter.rows().len(), 1);
    }

    #[test]
    fn hovering_has_its_own_colour_and_nothing_stays_selected_after_forgetting() {
        let mut filter = Words::default();
        filter.learn(words(&["plum", "fig"]));
        filter.enter(0);
        assert_eq!(filter.rows()[0].color, HOVERED);
        filter.leave(0);
        filter.select(1);
        filter.enter(0);
        assert_eq!((filter.rows()[0].color, filter.rows()[1].color), (HOVERED, SELECTED));
        filter.forget();
        filter.learn(words(&["pear"]));
        assert_eq!((filter.rows().len(), filter.remove_selected()), (1, None));
    }
}
