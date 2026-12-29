use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    Widget(u32),
    Option(u32, u32),
    Slide(u32),
    Picture(u32),
    TabIcon(u32, u32),
    Field(u32),
    Rows(u32),
    View(u32),
    Held(u32),
}

const WIDGET: &str = "widget";
const OPTION: &str = "option";
const SLIDE: &str = "slide";
const PICTURE: &str = "picture";
const ICON: &str = "tab_icon";
const FIELD: &str = "field";
const ROWS: &str = "rows";
const VIEW: &str = "view";
const HELD: &str = "held";

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Widget(id) => write!(f, "{WIDGET}-{id}"),
            Self::Option(id, index) => write!(f, "{OPTION}-{id}-{index}"),
            Self::Slide(id) => write!(f, "{SLIDE}-{id}"),
            Self::Picture(id) => write!(f, "{PICTURE}-{id}"),
            Self::TabIcon(id, index) => write!(f, "{ICON}-{id}-{index}"),
            Self::Field(id) => write!(f, "{FIELD}-{id}"),
            Self::Rows(id) => write!(f, "{ROWS}-{id}"),
            Self::View(id) => write!(f, "{VIEW}-{id}"),
            Self::Held(id) => write!(f, "{HELD}-{id}"),
        }
    }
}

impl Name {
    fn parse(name: &str) -> Option<Self> {
        let mut words = name.split('-');
        let (kind, id) = (words.next()?, words.next()?.parse().ok()?);
        Some(match (kind, words.next()) {
            (OPTION, Some(index)) => Self::Option(id, index.parse().ok()?),
            (WIDGET, None) => Self::Widget(id),
            (SLIDE, None) => Self::Slide(id),
            (PICTURE, None) => Self::Picture(id),
            (FIELD, None) => Self::Field(id),
            (ROWS, None) => Self::Rows(id),
            (VIEW, None) => Self::View(id),
            (HELD, None) => Self::Held(id),
            _ => return None,
        })
    }

    pub fn touched(path: &[String]) -> Option<Self> {
        let mut names = path.iter().rev().filter_map(|name| Self::parse(name));
        names.find(|name| !matches!(name, Self::Rows(_) | Self::View(_) | Self::Held(_)))
    }

    pub fn rows(path: &[String]) -> Option<u32> {
        path.iter().rev().find_map(|name| if let Some(Self::Rows(id)) = Self::parse(name) { Some(id) } else { None })
    }

    pub fn held(path: &[String]) -> Option<u32> {
        path.iter().rev().find_map(|name| if let Some(Self::Held(id)) = Self::parse(name) { Some(id) } else { None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_says_which_widget_it_shows() {
        for name in [Name::Widget(7), Name::Option(9, 2), Name::Slide(1), Name::Field(u32::MAX), Name::Picture(4), Name::Rows(3), Name::Held(2)] {
            assert_eq!(Name::parse(&name.to_string()), Some(name));
        }
        let path = |names: &[&str]| -> Vec<String> { names.iter().map(|name| (*name).to_owned()).collect() };
        assert_eq!(Name::touched(&path(&["rows-3", "widget-7", "_BTN_TEXT"])), Some(Name::Widget(7)));
        assert_eq!(Name::touched(&path(&["rows-3", "widget-x", "option-1"])), None);
        let inside = path(&["held-8", "widget-7", "held-9", "text"]);
        assert_eq!((Name::touched(&inside), Name::held(&inside)), (Some(Name::Widget(7)), Some(9)));
    }
}
