use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::BotData;

pub const MAX_DEFAULT: usize = 150;

pub struct Bot {
    pub data: BotData,
    pub figure: Vec<FigureEntry>,
    pub slot: String,
}

#[derive(Default)]
pub struct Bots {
    pub bots: Vec<Bot>,
    pub loaded: bool,
    pub selected: Option<i32>,
    pub pressed: Option<i32>,
}

impl Bots {
    pub fn set(&mut self, list: Vec<BotData>) {
        self.bots.retain(|b| list.iter().any(|n| n.id == b.data.id));
        for data in list {
            if !self.bots.iter().any(|b| b.data.id == data.id) {
                self.push(data);
            }
        }
        self.loaded = true;
        self.fix_selection();
    }

    fn push(&mut self, data: BotData) {
        let figure = parse_figure(&data.figure);
        let slot = format!("{}icon_{}", super::view::BOT_PREFIX, data.id);
        self.bots.push(Bot { data, figure, slot });
    }

    pub fn add(&mut self, data: BotData, max: usize) {
        if self.bots.len() >= max || self.bots.iter().any(|b| b.data.id == data.id) {
            return;
        }
        self.push(data);
        self.fix_selection();
    }

    pub fn remove(&mut self, id: i32) {
        self.bots.retain(|b| b.data.id != id);
        self.fix_selection();
    }

    pub fn get(&self, id: i32) -> Option<&Bot> {
        self.bots.iter().find(|b| b.data.id == id)
    }

    pub fn selected_bot(&self) -> Option<&Bot> {
        self.selected.and_then(|id| self.get(id))
    }

    fn fix_selection(&mut self) {
        if self.selected.is_none_or(|id| self.get(id).is_none()) {
            self.selected = self.bots.first().map(|b| b.data.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(id: i32) -> BotData {
        BotData { id, name: format!("Bot {id}"), motto: String::new(), gender: "M".into(), figure: "hd-180-1".into() }
    }

    #[test]
    fn replaces_list_and_keeps_selection_valid() {
        let mut bots = Bots::default();
        bots.set(vec![bot(1), bot(2)]);
        assert_eq!(bots.selected, Some(1));
        bots.selected = Some(2);
        bots.set(vec![bot(3)]);
        assert_eq!(bots.selected, Some(3));
        bots.add(bot(4), 2);
        bots.add(bot(5), 2);
        assert_eq!(bots.bots.len(), 2);
        bots.remove(3);
        assert_eq!(bots.selected, Some(4));
    }
}
