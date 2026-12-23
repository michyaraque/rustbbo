use markup::html::Element;

use super::click::Click;
use super::gallery::Stage;

pub const OWN_SETTINGS: &str = "own_settings";
const PASSIVE: &str = "use_parent_graphic_context";

/// How a line is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Calm,
    News,
    Worry,
}

impl Mood {
    fn class(self) -> &'static str {
        match self {
            Self::Calm => "calm",
            Self::News => "news",
            Self::Worry => "worry",
        }
    }
}

/// How much a button is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Push {
    /// What most players come for.
    Main,
    Other,
}

fn part(tag: &str, attributes: &[(&str, &str)], inside: Vec<Element>) -> Element {
    attributes.iter().fold(Element::new(tag), |part, &(name, value)| part.with(name, value)).holding(inside)
}

fn plain(tag: &str, class: &str, inside: Vec<Element>) -> Element {
    part(tag, &[("class", class), ("params", PASSIVE)], inside)
}

fn line(class: &str, text: &str) -> Element {
    plain("p", &format!("{class} skin-3 wrap"), Vec::new()).saying(text)
}

/// What is written beside the controls of a row. The lines with nothing to say are left out.
#[derive(Debug, Default)]
pub struct Words {
    lines: Vec<Element>,
}

impl Words {
    pub fn titled(title: &str) -> Self {
        Self { lines: vec![line("name weight-bold", title)] }
    }

    fn with(mut self, class: &str, text: &str) -> Self {
        if !text.trim().is_empty() {
            self.lines.push(line(class, text));
        }
        self
    }

    pub fn detail(self, text: &str) -> Self {
        self.with("detail", text)
    }

    pub fn note(self, text: &str, mood: Mood) -> Self {
        self.with(mood.class(), text)
    }

    fn element(self) -> Element {
        plain("div", "words", self.lines)
    }
}

fn beside(words: Words, controls: Vec<Element>) -> Vec<Element> {
    let mut inside = vec![words.element()];
    if !controls.is_empty() {
        inside.push(plain("div", "controls", controls));
    }
    inside
}

pub fn section(title: &str) -> Element {
    part("plugin-section", &[("title", title)], Vec::new())
}

pub fn row(words: Words, controls: Vec<Element>) -> Element {
    plain("ui-border", "row skin-15", beside(words, controls))
}

/// A plugin in a list. It can be clicked whole.
pub fn card(click: &Click, icon: &str, words: Words, controls: Vec<Element>) -> Element {
    part("plugin-card", &[("id", &click.name()), ("icon", icon)], beside(words, controls))
}

/// Something a plugin asks for, in our words, which are always there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub text: String,
    pub mood: Mood,
    /// Why, in the words of its author, which say whose they are.
    pub why: Option<String>,
}

/// Everything a plugin asks for in one box. The words of its author are under ours, smaller and apart.
pub fn asks(asks: &[Ask]) -> Element {
    let said = |ask: &Ask| {
        let class = if ask.mood == Mood::Calm { "item".to_owned() } else { format!("item {}", ask.mood.class()) };
        let mut inside = vec![line(&class, &ask.text)];
        inside.extend(ask.why.as_deref().map(|why| plain("div", "apart", vec![line("why", why)])));
        plain("div", "ask", inside)
    };
    plain("ui-border", "box skin-15", asks.iter().map(said).collect())
}

/// The paragraphs of a text: an empty line separates them, and a line that begins with a dash is one of a list.
fn paragraphs(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut goes_on = false;
    for line in text.lines().map(str::trim) {
        match (line.strip_prefix("- "), found.last_mut()) {
            _ if line.is_empty() => goes_on = false,
            (Some(item), _) => {
                found.push(format!("· {}", item.trim()));
                goes_on = true;
            }
            (None, Some(last)) if goes_on => {
                last.push(' ');
                last.push_str(line);
            }
            _ => {
                found.push(line.to_owned());
                goes_on = true;
            }
        }
    }
    found
}

pub fn paragraph(text: &str) -> Element {
    line("about", text)
}

pub fn title(text: &str) -> Element {
    line("name weight-bold", text)
}

pub fn text(text: &str) -> Element {
    plain("div", "text", paragraphs(text).iter().map(|paragraph| line("about", paragraph)).collect())
}

pub fn button(click: &Click, label: &str, push: Push) -> Element {
    let look = if push == Push::Main { "skin-6" } else { "skin-3" };
    part("plugin-button", &[("id", &click.name()), ("label", label), ("look", look)], Vec::new())
}

/// What is said in the place of a button when there is nothing to do.
pub fn mark(label: &str) -> Element {
    line("mark", label)
}

pub fn switch(click: &Click) -> Element {
    part("plugin-switch", &[("id", &click.name())], Vec::new())
}

pub fn key(click: &Click, label: &str, look: &str) -> Element {
    part("plugin-key", &[("id", &click.name()), ("label", label), ("look", look)], Vec::new())
}

/// Where a plugin draws its own settings.
pub fn own_settings() -> Element {
    part("plugin-settings", &[("id", OWN_SETTINGS)], Vec::new())
}

/// Where the player writes what is looked for and, when there are several, chooses among the categories.
pub fn search(label: &str, categories: &[&str]) -> Element {
    let option = |name: &&str| Element::new("option").saying(*name);
    let menu = || {
        let name = Click::Categories.name();
        let attributes =
            [("id", name.as_str()), ("class", "categories skin-100"), ("params", "input_event_processor use_parent_graphic_context")];
        part("select", &attributes, categories.iter().map(option).collect())
    };
    part("plugin-search", &[("label", label)], (!categories.is_empty()).then(menu).into_iter().collect())
}

pub fn empty(title: &str, detail: &str, buttons: Vec<Element>) -> Element {
    let mut inside = Words::titled(title).detail(detail).lines;
    if !buttons.is_empty() {
        inside.push(plain("div", "buttons", buttons));
    }
    plain("div", "empty", inside)
}

/// The picture that is chosen, with its place kept while it is on its way.
pub fn gallery(stage: &Stage, tip: &str, lost: &str) -> Element {
    let style = format!("width: {}px; height: {}px", stage.size.0, stage.size.1);
    let picture = |asset: &str| {
        part(
            "img",
            &[("src", asset), ("style", &style), ("stretched_x", "false"), ("stretched_y", "false"), ("params", PASSIVE)],
            Vec::new(),
        )
    };
    let larger = |picture| {
        let name = Click::Enlarge.name();
        let attributes =
            [("id", &*name), ("style", &style), ("title", tip), ("params", "input_event_processor use_parent_graphic_context")];
        part("ui-region", &attributes, vec![picture])
    };
    let shown = match &stage.asset {
        Some(asset) if stage.is_reduced => larger(picture(asset)),
        Some(asset) => picture(asset),
        None => line("calm", if stage.is_lost { lost } else { "" }),
    };
    let room = format!("height: {}px", stage.height + 16);
    let board = part("ui-border", &[("class", "stage skin-15"), ("style", &room), ("params", PASSIVE)], vec![shown]);
    if stage.count < 2 {
        return board;
    }
    let turn = |click: Click, label: &str| part("plugin-turn", &[("id", &click.name()), ("label", label)], Vec::new());
    let count = line("count", &format!("{} / {}", stage.at + 1, stage.count));
    let under = plain("div", "turner", vec![turn(Click::PreviousPicture, "<"), count, turn(Click::NextPicture, ">")]);
    plain("div", "gallery", vec![board, under])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_read_in_paragraphs_however_its_lines_are_cut() {
        let text = "It counts\nthe minutes.\n\nIt can:\n- ring\n- write in\n  the chat\n\nThe end.";
        assert_eq!(paragraphs(text), ["It counts the minutes.", "It can:", "· ring", "· write in the chat", "The end."]);
        assert!(paragraphs(" \n ").is_empty());
    }

    #[test]
    fn a_line_with_nothing_to_say_is_left_out() {
        assert_eq!(Words::titled("Bell").detail("").note(" ", Mood::News).lines.len(), 1);
    }
}
