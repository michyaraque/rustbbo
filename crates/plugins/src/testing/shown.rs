//! What there is in a window, in the order it is read, and what is together in a row.

use crate::color::Color;
use crate::keys::Shortcut;
use crate::looks::LookPart;
use crate::ui::{CanvasLook, Kind, Part, PartValue, Shape, SlotLook, TableLook, Widget};

/// What can be done with something of a window.
#[derive(Debug, Clone, PartialEq)]
pub enum Use {
    Click { question: String },
    /// A click on one of the parts of something: the title of a column or a row of a table.
    ClickPart { index: u32 },
    Toggle { is_on: bool },
    Write { value: String },
    Slide { value: f64, least: f64, most: f64 },
    Count { value: f64, least: f64, most: f64, decimals: u32 },
    Pick { options: Vec<String>, chosen: Option<u32> },
    Paint { value: Color },
    Slot { look: SlotLook },
    Canvas { look: CanvasLook },
}

impl Use {
    fn name(&self) -> &'static str {
        match self {
            Self::Click { .. } | Self::ClickPart { .. } => "button",
            Self::Toggle { .. } => "switch",
            Self::Write { .. } => "field",
            Self::Slide { .. } => "slider",
            Self::Count { .. } => "number",
            Self::Pick { .. } => "menu",
            Self::Paint { .. } => "color",
            Self::Slot { .. } => "slot",
            Self::Canvas { .. } => "canvas",
        }
    }
}

const ROW: &str = "row";
const NAMELESS: [&str; 4] = ["button", "link", "picture", "avatar"];

const ON_THEIR_OWN: [&str; 2] = ["button", "link"];

#[derive(Debug, Clone, PartialEq)]
pub struct Thing {
    pub id: u32,
    /// What it is, for whoever reads the list.
    pub what: &'static str,
    pub label: String,
    /// What a field says while it is empty, or over a number, which names it when it has nothing written beside it.
    pub hint: String,
    pub is_enabled: bool,
    pub does: Use,
}

impl Thing {
    fn is_called(&self, name: &str) -> bool {
        self.label == name || (self.label.is_empty() && self.hint == name)
    }

    fn told(&self) -> String {
        match (self.label.as_str(), self.hint.as_str()) {
            ("", "") => format!("{} without a name", self.what),
            ("", hint) => format!("{} \"{hint}\"", self.what),
            (label, _) => format!("{} \"{label}\"", self.what),
        }
    }

    /// What names the row where it is.
    fn names_a_row(&self) -> Option<&str> {
        let name = if self.label.is_empty() { &self.hint } else { &self.label };
        (!NAMELESS.contains(&self.what) && !name.is_empty()).then_some(name)
    }
}

fn click() -> Use {
    Use::Click { question: String::new() }
}

fn thing_of(widget: &Widget) -> Option<Thing> {
    let (label, does) = match &widget.kind {
        Kind::Button { label, question } | Kind::DressedButton { label, question, .. } => (label, Use::Click { question: question.clone() }),
        Kind::Link(label) => (label, click()),
        Kind::Toggle { label, is_on } => (label, Use::Toggle { is_on: *is_on }),
        Kind::Input { label, value, .. } => (label, Use::Write { value: value.clone() }),
        Kind::Slider { label, value, least, most, .. } => (label, Use::Slide { value: *value, least: *least, most: *most }),
        Kind::Number { label, value, least, most, decimals, .. } => {
            (label, Use::Count { value: *value, least: *least, most: *most, decimals: *decimals })
        }
        Kind::Choice { label, options, chosen } | Kind::Radio { label, options, chosen } | Kind::Segments { label, options, chosen } => {
            (label, Use::Pick { options: options.clone(), chosen: *chosen })
        }
        Kind::Color { label, value } => (label, Use::Paint { value: *value }),
        Kind::Badge { code } => (code, click()),
        Kind::Fold { title, .. } => (title, click()),
        Kind::Alert { button, .. } if !button.is_empty() => (button, click()),
        Kind::Slot(look) => {
            let label = look.number.to_string();
            return Some(Thing { label, ..thing(widget.id, widget.is_enabled, Use::Slot { look: look.clone() }) });
        }
        Kind::Canvas(look) => {
            let hint = widget.tip.clone();
            return Some(Thing { hint, ..thing(widget.id, widget.is_enabled, Use::Canvas { look: look.clone() }) });
        }
        Kind::Furni { name } | Kind::FurniView { name, .. } => (name, click()),
        Kind::Avatar { figure, .. } | Kind::PosedAvatar { figure, .. } | Kind::Face { figure } => (figure, click()),
        Kind::Image(image) => {
            let label = image.file().to_owned();
            return Some(Thing { what: "picture", label, ..thing(widget.id, widget.is_enabled, click()) });
        }
        Kind::Item { look, .. } if widget.is_whole => {
            return Some(Thing { what: ROW, label: look.title.clone(), ..thing(widget.id, widget.is_enabled, click()) });
        }
        Kind::Row(_) | Kind::Column(_) | Kind::Group { .. } | Kind::Box { .. } if widget.is_whole => {
            let label = Shown::of(widget.kind.inside()).texts().next().unwrap_or_default().to_owned();
            return Some(Thing { what: ROW, label, ..thing(widget.id, widget.is_enabled, click()) });
        }
        _ => return None,
    };
    let hint = match &widget.kind {
        Kind::Input { placeholder, .. } => placeholder.clone(),
        Kind::Number { .. } => widget.tip.clone(),
        Kind::Button { .. } | Kind::DressedButton { .. } if label.is_empty() => widget.tip.clone(),
        _ => String::new(),
    };
    let thing = thing(widget.id, widget.is_enabled, does);
    Some(Thing { what: what(&widget.kind).unwrap_or(thing.what), label: label.clone(), hint, ..thing })
}

fn what(kind: &Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Link(_) => "link",
        Kind::Badge { .. } => "badge",
        Kind::Furni { .. } | Kind::FurniView { .. } => "furni",
        Kind::Avatar { .. } | Kind::PosedAvatar { .. } | Kind::Face { .. } => "avatar",
        _ => return None,
    })
}

fn thing(id: u32, is_enabled: bool, does: Use) -> Thing {
    Thing { id, what: does.name(), label: String::new(), hint: String::new(), is_enabled, does }
}

fn thing_of_part(part: &Part) -> Thing {
    let does = match &part.value {
        PartValue::Field(value) => Use::Write { value: value.clone() },
        PartValue::IsOn(is_on) => Use::Toggle { is_on: *is_on },
        PartValue::Picked { options, chosen } => Use::Pick { options: options.clone(), chosen: *chosen },
        PartValue::Canvas(look) => Use::Canvas { look: look.clone() },
        PartValue::AsWritten | PartValue::Text(_) | PartValue::Image(_) | PartValue::Button { .. } => click(),
    };
    Thing { label: part.name.to_string(), ..thing(part.id, part.is_enabled, does) }
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Thing(Thing),
    Text(String),
}

#[derive(Debug, Clone)]
struct Entry {
    what: What,
    row: Option<usize>,
}

#[derive(Debug, Default)]
struct Row {
    /// What can be read in it, also in the ones inside of it.
    names: Vec<String>,
    around: Option<usize>,
    /// Whether it is a column that only puts things one below another in a row.
    is_cell: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Spot {
    row: Option<usize>,
    /// Whether they are side by side.
    is_line: bool,
}

/// What a right click where this is read touches: the closest thing around it that is asked for one.
pub fn right_click_on(widgets: &[Widget], text: &str) -> Option<u32> {
    let inside = widgets.iter().find_map(|widget| right_click_on(widget.kind.inside(), text));
    inside.or_else(|| {
        let mut pairs = widgets.windows(2);
        let is_asked = |pair: &&[Widget]| matches!(pair[1].kind, Kind::RightClick) && Shown::of(&pair[..1]).says(text);
        pairs.find(is_asked).map(|pair| pair[1].id)
    })
}

/// The list the player can put in order that has a row where this is read, and the place of that row.
pub fn row_to_move(widgets: &[Widget], text: &str) -> Option<(u32, u32, u32)> {
    widgets.iter().find_map(|widget| {
        let inside = widget.kind.inside();
        let found = if let Kind::Sortable(rows) = &widget.kind {
            rows.iter().position(|row| Shown::of(std::slice::from_ref(row)).says(text))
        } else {
            None
        };
        found.map(|from| (widget.id, from as u32, inside.len() as u32)).or_else(|| row_to_move(inside, text))
    })
}

/// Whether a field is told when the user presses Enter in it.
pub fn takes_enter(widgets: &[Widget], id: u32) -> bool {
    widgets.iter().any(|widget| (widget.id == id && matches!(widget.kind, Kind::Submits(_))) || takes_enter(widget.kind.inside(), id))
}

/// The clothes of a part, or their colours, when they can be used.
pub fn clothes_of(widgets: &[Widget], part: LookPart) -> Option<u32> {
    widgets.iter().find_map(|widget| match &widget.kind {
        Kind::Garments { part: known, .. } | Kind::GarmentColors { part: known, .. } if *known == part && widget.is_enabled => {
            Some(widget.id)
        }
        kind => clothes_of(kind.inside(), part),
    })
}

/// What a key of the window touches, when it can be used.
pub fn key_of(widgets: &[Widget], shortcut: Shortcut) -> Option<u32> {
    widgets.iter().find_map(|widget| match &widget.kind {
        Kind::Key(known) if *known == shortcut && widget.is_enabled => Some(widget.id),
        kind => key_of(kind.inside(), shortcut),
    })
}

/// What a window shows.
#[derive(Default)]
pub struct Shown {
    entries: Vec<Entry>,
    rows: Vec<Row>,
    pub tabs: Vec<(u32, Vec<String>)>,
}

impl Shown {
    pub fn of(widgets: &[Widget]) -> Self {
        let mut shown = Self::default();
        shown.add(widgets, Spot::default());
        shown
    }

    fn name(&mut self, mut row: Option<usize>, name: &str) {
        while let Some(at) = row {
            self.rows[at].names.push(name.to_owned());
            row = self.rows[at].around;
        }
    }

    fn text(&mut self, text: &str, row: Option<usize>) {
        self.name(row, text);
        self.entries.push(Entry { what: What::Text(text.to_owned()), row });
    }

    fn thing(&mut self, thing: Thing, row: Option<usize>) {
        if let Some(name) = thing.names_a_row() {
            self.name(row, name);
        }
        self.entries.push(Entry { what: What::Thing(thing), row });
    }

    fn begin(&mut self, around: Option<usize>, is_cell: bool) -> Option<usize> {
        self.rows.push(Row { names: Vec::new(), around, is_cell });
        Some(self.rows.len() - 1)
    }

    fn table(&mut self, id: u32, is_enabled: bool, look: &TableLook, around: Option<usize>) {
        let part = |what, label: &str, index| Thing { what, label: label.to_owned(), ..thing(id, is_enabled, Use::ClickPart { index }) };
        let heads = self.begin(around, false);
        for (index, column) in (0..).zip(&look.columns) {
            self.thing(part("button", &column.title, index), heads);
        }
        for (index, line) in (look.columns.len() as u32..).zip(&look.rows) {
            let row = self.begin(around, false);
            if let Some(first) = line.first().filter(|_| look.is_clickable) {
                self.entries.push(Entry { what: What::Thing(part(ROW, &first.text, index)), row });
            }
            line.iter().for_each(|cell| self.text(&cell.text, row));
        }
    }

    fn add(&mut self, widgets: &[Widget], Spot { row: around, is_line }: Spot) {
        for widget in widgets {
            let is_together = matches!(widget.kind, Kind::Row(_) | Kind::Column(_) | Kind::Group { .. } | Kind::Item { .. } | Kind::Box { .. });
            let row = if is_together { self.begin(around, is_line && matches!(widget.kind, Kind::Column(_))) } else { around };
            if let Some(thing) = thing_of(widget) {
                if thing.what == ROW {
                    self.entries.push(Entry { what: What::Thing(thing), row });
                } else {
                    self.thing(thing, row);
                }
            }
            match &widget.kind {
                Kind::Text { text, .. } | Kind::ItalicText { text, .. } | Kind::Title(text) | Kind::Code(text) | Kind::Group { title: text, .. } | Kind::Header { title: text, .. } => self.text(text, row),
                Kind::Canvas(look) => {
                    for figure in &look.figures() {
                        if let Shape::Text { text, .. } = &figure.shape {
                            self.text(text, row);
                        }
                    }
                }
                Kind::Item { look, .. } => {
                    [&look.title, &look.detail].into_iter().filter(|text| !text.is_empty()).for_each(|text| self.text(text, row));
                }
                Kind::Alert { text, .. } => self.text(text, row),
                Kind::Noted { look, .. } => self.text(&look.text, row),
                Kind::Rich(pieces) => {
                    self.text(&pieces.iter().map(|piece| piece.text.as_str()).collect::<String>(), row);
                    for (index, piece) in (0..).zip(pieces).filter(|(_, piece)| piece.is_link) {
                        let does = Use::ClickPart { index };
                        self.thing(Thing { what: "link", label: piece.text.clone(), ..thing(widget.id, widget.is_enabled, does) }, row);
                    }
                }
                Kind::Table(look) => self.table(widget.id, widget.is_enabled, look, around),
                Kind::Progress { label, .. } => self.text(label, row),
                Kind::Tabs { heads, .. } => self.tabs.push((widget.id, heads.iter().map(|head| head.title.clone()).collect())),
                Kind::View { parts, .. } => {
                    for part in parts.iter().filter(|part| part.is_shown) {
                        self.thing(thing_of_part(part), row);
                        if let PartValue::Text(text) | PartValue::Button { text: Some(text), .. } = &part.value {
                            self.text(text, row);
                        }
                    }
                }
                Kind::Grid { columns, cells } => {
                    for line in cells.chunks(*columns as usize) {
                        let row = self.begin(around, false);
                        self.add(line, Spot { row, is_line: true });
                    }
                    continue;
                }
                _ => {}
            }
            self.add(widget.kind.inside(), Spot { row, is_line: matches!(widget.kind, Kind::Row(_) | Kind::Item { .. }) });
        }
    }

    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().filter_map(|entry| if let What::Text(text) = &entry.what { Some(text.as_str()) } else { None })
    }

    pub fn canvases(&self) -> impl Iterator<Item = &Thing> {
        self.things().map(|(thing, _)| thing).filter(|thing| matches!(thing.does, Use::Canvas { .. }))
    }

    fn things(&self) -> impl Iterator<Item = (&Thing, &Entry)> {
        self.entries.iter().filter_map(|entry| if let What::Thing(thing) = &entry.what { Some((thing, entry)) } else { None })
    }

    /// Whether this is written somewhere, as a text or beside something.
    pub fn says(&self, text: &str) -> bool {
        self.texts().chain(self.things().flat_map(|(thing, _)| [thing.label.as_str(), &thing.hint])).any(|known| known.contains(text))
    }

    /// The closest row around something that says what it is about.
    fn company(&self, entry: &Entry) -> Option<usize> {
        let is_text = matches!(entry.what, What::Text(_));
        let mut row = entry.row;
        while let Some(at) = row.filter(|&at| self.rows[at].names.is_empty() || (is_text && self.rows[at].is_cell)) {
            row = self.rows[at].around;
        }
        row
    }

    fn is_inside(&self, mut row: Option<usize>, whole: Option<usize>) -> bool {
        while row.is_some() && row != whole {
            row = row.and_then(|at| self.rows[at].around);
        }
        row.is_some()
    }

    /// Leaves only what is in the rows where this is read: whole, or else as a part of something.
    pub fn keep_row(&mut self, name: &str) {
        let is_whole = self.rows.iter().any(|row| row.names.iter().any(|known| known == name));
        let has_it = |row: &Row| row.names.iter().any(|known| if is_whole { known == name } else { known.contains(name) });
        let is_there: Vec<bool> = self.entries.iter().map(|entry| self.company(entry).is_some_and(|at| has_it(&self.rows[at]))).collect();
        let mut is_there = is_there.into_iter();
        self.entries.retain(|_| is_there.next().unwrap_or_default());
        self.tabs.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The only thing with this name that can be used so.
    ///
    /// # Errors
    /// When there is none, or several, and what to write to choose one of them.
    pub fn only(&self, what: &str, name: &str, fits: impl Fn(&Use) -> bool) -> Result<Thing, String> {
        let named: Vec<_> = self.things().filter(|(thing, _)| thing.is_called(name) && fits(&thing.does)).collect();
        let is_whole = |entry: &Entry| named.iter().any(|(thing, whole)| thing.what == ROW && self.is_inside(entry.row, whole.row));
        let has_its_own =
            |whole: &Entry| named.iter().any(|(thing, entry)| ON_THEIR_OWN.contains(&thing.what) && self.is_inside(entry.row, whole.row));
        let found: Vec<_> = named
            .iter()
            .filter(|(thing, entry)| match thing.what {
                ROW => !has_its_own(entry),
                what => ON_THEIR_OWN.contains(&what) || !is_whole(entry),
            })
            .collect();
        match found.as_slice() {
            [] => Err(format!("there is no {what} \"{name}\"")),
            [(thing, _)] => Ok((*thing).clone()),
            several => {
                let count = several.len();
                let named = several.iter().find_map(|(_, entry)| self.rows[self.company(entry)?].names.first());
                let help = named.map_or_else(
                    || "put each one in a `ui.row` with a text of its own, and choose it with `.row(\"that text\")`".to_owned(),
                    |text| format!("say in which row, by something that is read in it: `.row(\"{text}\")` before this"),
                );
                Err(format!("there are {count} called \"{name}\": {help}"))
            }
        }
    }

    /// Everything there is, with what is in the same row in the same line.
    pub fn story(&self) -> String {
        let mut lines: Vec<(Option<usize>, String)> = Vec::new();
        for entry in &self.entries {
            let told = match &entry.what {
                What::Thing(thing) => thing.told(),
                What::Text(text) => format!("text \"{text}\""),
            };
            let row = self.company(entry);
            match lines.last_mut() {
                Some((last, line)) if row.is_some() && *last == row => *line = format!("{line}, {told}"),
                _ => lines.push((row, told)),
            }
        }
        let tabs = self.tabs.iter().map(|(_, titles)| format!("tabs \"{}\": the others open with `.tab(…)`", titles.join("\", \"")));
        let lines = lines.into_iter().map(|(row, line)| if row.is_some() { format!("together: {line}") } else { line });
        let lines: Vec<String> = tabs.chain(lines).collect();
        if lines.is_empty() { "The window is empty".to_owned() } else { format!("The window has:\n  {}", lines.join("\n  ")) }
    }
}
