use ui::layout::Layout;
use ui::window::Window;

const BACKGROUNDS: [&str; 3] = ["trophy_bg_gold", "trophy_bg_silver", "trophy_bg_bronze"];
const HEADER_COLORS: [u32; 3] = [0xECC547, 0xC9BDCC, 0xB87834];
const UNTINTED: u32 = 0xFFFFFF;
const LINE_BREAK_ESCAPE: &str = "\\r";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metal {
    Gold,
    Silver,
    Bronze,
}

impl Metal {
    pub fn of_color(color_id: u16) -> Self {
        match color_id {
            2 => Self::Silver,
            3 => Self::Bronze,
            _ => Self::Gold,
        }
    }

    pub fn header_color(self) -> u32 {
        HEADER_COLORS[self as usize]
    }

    fn background(self) -> &'static str {
        BACKGROUNDS[self as usize]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Engraving {
    pub name: String,
    pub date: String,
    pub message: String,
}

impl Engraving {
    pub fn from_data(data: &str) -> Self {
        let field = |text: &str| -> (String, String) {
            match text.split_once('\t') {
                Some((field, rest)) => (field.into(), rest.into()),
                None => (String::new(), text.chars().skip(1).collect()),
            }
        };
        let (name, rest) = field(data);
        let (date, message) = field(&rest);
        Self { name, date, message }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub engraving: Engraving,
    pub title: String,
    pub metal: Metal,
    pub header: u32,
    pub tint: u32,
}

impl Card {
    pub fn new(engraving: Engraving, title: String, metal: Metal) -> Self {
        Self { engraving, title, metal, header: metal.header_color(), tint: UNTINTED }
    }

    pub fn build(&self, layout: &Layout) -> Window {
        let mut window = Window::new(layout.root.clone());
        if let Some(background) = window.node_mut("trophy_bg") {
            background.vars.insert("asset_uri".into(), self.metal.background().into());
            background.color = Some(self.tint);
        }
        if let Some(header) = window.node_mut("title_bg") {
            header.color = Some(self.header);
        }
        window.caption("title", self.title.as_str());
        window.caption("greeting", self.engraving.message.replace(LINE_BREAK_ESCAPE, "\n"));
        window.caption("date", self.engraving.date.as_str());
        window.caption("name", self.engraving.name.as_str());
        window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engraving(name: &str, date: &str, message: &str) -> Engraving {
        Engraving { name: name.into(), date: date.into(), message: message.into() }
    }

    #[test]
    fn trophy_data_splits_at_its_first_two_tabs() {
        assert_eq!(Engraving::from_data("Alma\t1-2-2026\tWell\tdone"), engraving("Alma", "1-2-2026", "Well\tdone"));
        assert_eq!(Engraving::from_data(""), engraving("", "", ""));
        assert_eq!(Engraving::from_data("plain"), engraving("", "", "ain"));
    }

    #[test]
    fn the_furni_colour_picks_the_metal() {
        assert_eq!([0, 1, 2, 3, 4].map(Metal::of_color), [Metal::Gold, Metal::Gold, Metal::Silver, Metal::Bronze, Metal::Gold]);
    }
}
