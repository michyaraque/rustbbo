use std::borrow::Cow;

use markup::html::Element;
use plugins::ui::{Kind, Widget};

use super::coat::Coat;
use super::elements::{element, shape, sized, style, wide};
use super::letters::darken;
use super::markup::{BODY, FRAME, OWNER};
use super::measures::Measures;
use super::names::Name;
use super::slot::{SLOT, SLOT_GAP};
use super::style::{CARD_STYLE, STYLE};
use crate::windows::text_within;

pub const GRIP: &str = "plugin_grip";
pub const BAR: &str = "plugin_bar";
pub const EAR: &str = "plugin_ear";
pub const FOLD: &str = "plugin_fold";
pub const TURN: &str = "plugin_turn";
pub const ASIDE: &str = "plugin_aside";
pub const PADDING: i32 = 6;
const GAP: i32 = 3;
const GRIP_WIDTH: i32 = 14;
pub const BUTTON: i32 = 18;
const BUTTON_GAP: i32 = 4;
const BUTTONS: i32 = 2 * BUTTON + BUTTON_GAP;
const ICON: i32 = 20;
const FOLDED_PADDING: i32 = 4;
const DOTS_HEIGHT: i32 = 18;
const MARK_AT: i32 = 3;
pub const FIXED_CELLS: usize = 2;
pub const PILE: i32 = PADDING + GRIP_WIDTH + GAP + BUTTON + GAP;
pub const SHINE_INSET: i32 = 4;
pub const FOLDED: (i32, i32) = (GRIP_WIDTH + ICON + BUTTON + 2 * (GAP + PADDING), ICON + 2 * FOLDED_PADDING);
const DIVIDER: i32 = 7;
pub const EAR_HEIGHT: i32 = 22;
const EAR_PADDING: i32 = 8;
const EAR_OVERLAP: i32 = PADDING;
const TAB_PADDING: i32 = 7;
const TAB_GAP: i32 = 2;
const TAB_DROP: i32 = 3;
const LEAST_TAB: i32 = 20;
const WIDEST_ASIDE: i32 = 90;
const ASIDE_HEIGHT: i32 = 19;
const ASIDE_TOP: i32 = EAR_HEIGHT + CURVE + 2;
const ASIDE_OVERLAP: i32 = 4;
pub const CURVE: i32 = 8;
const POPUP_PADDING: i32 = 8;
const TITLE_HEIGHT: i32 = 24;
const TITLE_PADDING: i32 = 20;

const STRIP_STYLE: &str = "
.strip { flex-direction: row; align-items: center; gap: 3px; }
.plate-back { position: absolute; --color: #3a3a3a00; }
.tab-back { position: absolute; --color: #26262600; }
.tab-fill { position: absolute; background-color: #262626ff; }
.tab-name { color: #b8b8b8; }
.shine { position: absolute; left: 4px; top: 1px; height: 1px; background-color: #5c5c5cff; }
.grip-dot { position: absolute; width: 2px; height: 2px; background-color: #787878ff; }
.upright { flex-direction: column; align-items: center; gap: 3px; }
.beside { flex-direction: row; align-items: center; justify-content: center; gap: 3px; }
.level { position: absolute; background-color: #6b6b6bff; }
.paired { flex-direction: row; justify-content: center; gap: 4px; }
.key-edge { position: absolute; background-color: #141414ff; }
.key-corner { position: absolute; background-color: #303030ff; }
.key-shine { position: absolute; background-color: #848484ff; }
.mark-ink { position: absolute; background-color: #e2e2e2ff; }
.mark-dim { position: absolute; background-color: #969696ff; }
.mark-blue { position: absolute; background-color: #84bfffff; }
.over { position: absolute; }
.fill { position: absolute; background-color: #3a3a3aff; }
.edge-ink { position: absolute; background-color: #0d0d0dff; }
";

fn line(class: &str) -> Element {
    element("div", class)
}

fn at(element: Element, left: i32, top: i32) -> Element {
    element.with("style", format!("left: {left}px; top: {top}px"))
}

fn plate(size: (i32, i32), inside: Element) -> Element {
    let back = sized(shape("plate", "plate-back skin-3", "4", "0xff0d0d0d", "1"), size);
    let shine = line("shine").with("style", format!("width: {}px", size.0 - 2 * SHINE_INSET));
    sized(line("tight"), size).holding([back, shine, inside])
}

fn placed(class: &str, (left, top, width, height): (i32, i32, i32, i32)) -> Element {
    line(class).with("style", format!("left: {left}px; top: {top}px; width: {width}px; height: {height}px"))
}

fn bar((width, height): (i32, i32), (left, top): (i32, i32), inside: Element) -> Element {
    placed("over", (left, top, width, height)).with("id", BAR).holding([plate((width, height), inside)])
}

fn curve_at(row: i32) -> i32 {
    let (radius, down) = (f64::from(CURVE), f64::from(CURVE - row) - 0.5);
    (radius - (radius * radius - down * down).max(0.0).sqrt()).round() as i32
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Left,
    Right,
}

fn curve(way: Way, start: i32, bottom: i32) -> impl Iterator<Item = Element> {
    curved(way, start, move |row| bottom - 1 - row)
}

fn curve_below(way: Way, start: i32, top: i32) -> impl Iterator<Item = Element> {
    curved(way, start, move |row| top + 1 + row)
}

fn curved(way: Way, start: i32, top_of: impl Fn(i32) -> i32) -> impl Iterator<Item = Element> {
    (0..CURVE).flat_map(move |row| {
        let (filled, top) = (curve_at(row), top_of(row));
        let end = if row == 0 { CURVE } else { curve_at(row - 1).max(filled + 1) };
        let left = |from: i32, to: i32| if way == Way::Right { start + from } else { start - to + 1 };
        [placed("fill", (left(0, filled), top, filled, 1)), placed("edge-ink", (left(filled, end), top, end - filled, 1))]
    })
}

#[derive(Clone, Copy)]
struct Seat {
    left: i32,
    is_last: bool,
}

fn ear(name: String, width: i32, Seat { left, is_last }: Seat, inside: Vec<Element>) -> Element {
    let back = sized(shape("ear", "plate-back skin-3", "4", "0xff0d0d0d", "1"), (width, EAR_HEIGHT + EAR_OVERLAP));
    let shine = line("shine").with("style", format!("width: {}px", width - 2 * SHINE_INSET));
    let mut joined = vec![placed("fill", (0, EAR_HEIGHT + 1, width, EAR_OVERLAP - 1)), placed("fill", (1, EAR_HEIGHT, width - 2, 1))];
    if left == 0 {
        joined.push(placed("edge-ink", (0, EAR_HEIGHT, 1, EAR_OVERLAP)));
    }
    if is_last {
        joined.push(placed("fill", (width - 1, EAR_HEIGHT, CURVE, 2)));
        joined.extend(curve(Way::Right, width - 1, EAR_HEIGHT));
    }
    let row = line("strip").with("style", format!("padding: 0px {EAR_PADDING}px; height: {}px", EAR_HEIGHT + 2)).holding(inside);
    let room = if is_last { width + CURVE } else { width };
    placed("over", (left, 0, room, EAR_HEIGHT + EAR_OVERLAP)).with("id", name).holding([back, shine]).holding(joined).holding([row])
}

fn tab(widget: &Widget, name: &str, place: (i32, i32, i32, i32), padding: i32) -> Element {
    let (left, top, width, height) = place;
    let back = sized(shape("tab", "tab-back skin-3", "4", "0xff0d0d0d", "1"), (width, height));
    let words = element("span", "words tab-name").saying(name).with("params", "");
    let row = line("strip").with("style", format!("padding: 0px {padding}px; height: {height}px")).holding([words]);
    let region = element("ui-region", "over").with("style", format!("left: {left}px; top: {top}px; width: {width}px; height: {height}px"));
    let region = region.with("id", Name::Widget(widget.id).to_string());
    let region = if widget.tip.is_empty() { region.with("title", name_of(widget)) } else { region.with("title", widget.tip.as_str()) };
    region.holding([back, row])
}

fn tab_over_the_bar(widget: &Widget, name: &str, left: i32, width: i32) -> Element {
    let height = EAR_HEIGHT - TAB_DROP;
    let foot = height - 4;
    let square =
        [placed("tab-fill", (1, foot, width - 2, 4)), placed("edge-ink", (0, foot, 1, 4)), placed("edge-ink", (width - 1, foot, 1, 4))];
    tab(widget, name, (left, TAB_DROP, width, height), TAB_PADDING).holding(square)
}

fn name_of(tab: &Widget) -> &str {
    let texts = tab.kind.inside().iter();
    texts.filter_map(|widget| if let Kind::Text { text, .. } | Kind::ItalicText { text, .. } = &widget.kind { Some(text.as_str()) } else { None }).next().unwrap_or_default()
}

fn narrowed(wanted: &[i32], room: i32) -> Vec<i32> {
    let fits = |most: i32| wanted.iter().map(|&width| width.min(most)).sum::<i32>() <= room;
    let widest = wanted.iter().copied().max().unwrap_or_default();
    let most = (LEAST_TAB..=widest).rev().find(|&most| fits(most)).unwrap_or(LEAST_TAB);
    wanted.iter().map(|&width| width.min(most)).collect()
}

fn upright_ear(name: String, (whole, width): (i32, i32), lean: Lean, inside: Vec<Element>) -> Element {
    let back = sized(shape("ear", "plate-back skin-3", "4", "0xff0d0d0d", "1"), (whole, EAR_HEIGHT));
    let shine = line("shine").with("style", format!("width: {}px", whole - 2 * SHINE_INSET));
    let (left, edge) = match lean {
        Lean::Right => (0, 0),
        Lean::Left => (whole - width, whole - 1),
    };
    let last = EAR_HEIGHT - 1;
    let joined = [
        placed("fill", (left + 1, last - 1, width - 2, EAR_OVERLAP + 2)),
        placed("edge-ink", (edge, last - EAR_OVERLAP, 1, 2 * EAR_OVERLAP + 1)),
    ];
    let (way, start, opening) = match lean {
        Lean::Right => (Way::Right, width - 1, width - 1),
        Lean::Left => (Way::Left, left, left - CURVE + 2),
    };
    let row = line("strip").with("style", format!("padding: 0px {EAR_PADDING}px; height: {EAR_HEIGHT}px")).holding(inside);
    let left = if lean == Lean::Left { left + width - whole } else { 0 };
    placed("over", (left.max(0), 0, whole, EAR_HEIGHT + CURVE))
        .with("id", name)
        .holding([back, shine])
        .holding(joined)
        .holding([placed("fill", (opening, last, CURVE - 1, 1))])
        .holding(curve_below(way, start, last))
        .holding([row])
}

fn joined_popup((width, height): (i32, i32), left: i32, inside: Element) -> Element {
    let place = format!("left: {left}px; width: {width}px; height: {}px", height + EAR_OVERLAP);
    let back = shape("popup", "plate-back skin-3", "4", "0xff0d0d0d", "1").with("style", place);
    let shine = line("shine").with("style", format!("left: {}px; width: {}px", left + SHINE_INSET, width - 2 * SHINE_INSET));
    let joined = [placed("fill", (left, height, width, EAR_OVERLAP)), placed("fill", (1, height, left + width + CURVE - 2, 2))];
    let side: Vec<Element> = match left {
        0 => vec![placed("edge-ink", (0, height, 1, EAR_OVERLAP))],
        _ => curve(Way::Left, left, height).collect(),
    };
    sized(line("tight"), (left + width + CURVE, height + EAR_OVERLAP))
        .holding([back, shine])
        .holding(joined)
        .holding(side)
        .holding(curve(Way::Right, left + width - 1, height))
        .holding([placed("over", (left, 0, width, height)).holding([inside])])
}

fn level_grip(width: i32) -> Element {
    let left = (width - DOTS_HEIGHT) / 2;
    let dots = (0..2).flat_map(|down| (0..5).map(move |across| at(line("grip-dot"), left + across * 4, 4 + down * 4)));
    sized(element("ui-region", "grip").with("id", GRIP), (width, GRIP_WIDTH)).holding(dots)
}

fn grip(height: i32) -> Element {
    let top = (height - DOTS_HEIGHT) / 2;
    let dots = (0..5).flat_map(|down| (0..2).map(move |across| at(line("grip-dot"), 1 + across * 4, top + down * 4)));
    sized(element("ui-region", "grip").with("id", GRIP), (GRIP_WIDTH, height)).holding(dots)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    Flush,
    Joined,
    Loose,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lean {
    Left,
    #[default]
    Right,
}

#[derive(Clone, Copy)]
enum Control {
    Fold,
    Unfold,
    Raise,
    Lay,
}

const FOLD_MARK: [&str; 10] = [
    "            ",
    "            ",
    "            ",
    "            ",
    "            ",
    "            ",
    "            ",
    "            ",
    "  ########  ",
    "  ########  ",
];
const UNFOLD_MARK: [&str; 11] = [
    "            ",
    " ########## ",
    " ########## ",
    " #        # ",
    " #        # ",
    " #        # ",
    " #        # ",
    " #        # ",
    " #        # ",
    " #        # ",
    " ########## ",
];
const RAISE_MARK: [&str; 11] = [
    "ooo         ",
    "o o   b     ",
    "o o  bb     ",
    "o o bbbbbb  ",
    "o o  bb  bb ",
    "o o   b   b ",
    "ooo       b ",
    "            ",
    "   #########",
    "   #########",
    "   #########",
];
const LAY_MARK: [&str; 11] = [
    "###         ",
    "### bbb     ",
    "###   bb    ",
    "###    b    ",
    "###  bbbbb  ",
    "###   bbb   ",
    "###    b    ",
    "            ",
    "  oooooooooo",
    "  o        o",
    "  oooooooooo",
];

fn drawn(mark: &[&str]) -> Vec<Element> {
    let mut lines = Vec::new();
    for (row, top) in mark.iter().zip(MARK_AT..) {
        let mut left = MARK_AT;
        for run in row.as_bytes().chunk_by(|one, next| one == next) {
            let width = run.len() as i32;
            let class = match run[0] {
                b'#' => Some("mark-ink"),
                b'o' => Some("mark-dim"),
                b'b' => Some("mark-blue"),
                _ => None,
            };
            lines.extend(class.map(|class| placed(class, (left, top, width, 1)).with("tags", "#icon")));
            left += width;
        }
    }
    lines
}

fn key_ground(coat: Coat) -> impl Iterator<Item = Element> {
    let last = BUTTON - 1;
    let edges = [(1, 0, last - 1, 1), (1, last, last - 1, 1), (0, 1, 1, last - 1), (last, 1, 1, last - 1)];
    let fades = (2..last).map(move |top| {
        let shade = coat.tone((0x62 - (top * 0x18) / last) as u8).number();
        let place =
            format!("left: 1px; top: {top}px; width: {}px; height: 1px; background-color: #{shade:06x}ff", last - 1);
        line("over").with("style", place)
    });
    let corners = [(1, 1), (last - 1, 1), (1, last - 1), (last - 1, last - 1)];
    let edges = edges.into_iter().map(|place| placed("key-edge", place));
    let corners = corners.into_iter().map(|(left, top)| placed("key-corner", (left, top, 1, 1)));
    fades.chain(edges).chain([placed("key-shine", (1, 1, last - 1, 1))]).chain(corners)
}

fn control(control: Control, tip: &str, coat: Coat) -> Element {
    let (name, mark): (&str, &[&str]) = match control {
        Control::Fold => (FOLD, &FOLD_MARK),
        Control::Unfold => (FOLD, &UNFOLD_MARK),
        Control::Raise => (TURN, &RAISE_MARK),
        Control::Lay => (TURN, &LAY_MARK),
    };
    let region = element("ui-region", "dynamic-brightness-and-shadow-under").with("id", name).with("title", tip);
    sized(region, (BUTTON, BUTTON)).holding(key_ground(coat)).holding(drawn(mark))
}

fn controls(tips: Tips, height: i32, coat: Coat) -> Element {
    let top = (height - BUTTONS) / 2;
    let at = |top: i32, inside: Element| placed("over", (0, top, BUTTON, BUTTON)).holding([inside]);
    let pair = [at(top, control(Control::Fold, tips.fold, coat)), at(top + BUTTON + BUTTON_GAP, control(Control::Raise, tips.turn, coat))];
    sized(line("tight"), (BUTTON, height)).holding(pair)
}

pub fn title_of(widgets: &[Widget]) -> Option<&str> {
    widgets.iter().find_map(|widget| if let Kind::Title(title) = &widget.kind { Some(title.as_str()) } else { None })
}

#[derive(Clone, Copy)]
pub struct Tips<'t> {
    pub fold: &'t str,
    pub turn: &'t str,
}

fn rows_of(count: usize, columns: u32) -> i32 {
    count.div_ceil(columns.max(1) as usize) as i32
}

fn is_of_slots(cells: &[Widget]) -> bool {
    !cells.is_empty() && cells.iter().all(|cell| matches!(cell.kind, Kind::Slot(_)))
}

fn height_of(widget: &Widget) -> i32 {
    match &widget.kind {
        Kind::Grid { columns, cells } if is_of_slots(cells) => (SLOT + SLOT_GAP) * rows_of(cells.len(), *columns) - SLOT_GAP,
        _ => SLOT,
    }
}

fn turned(widget: &Widget) -> Cow<'_, Widget> {
    let Kind::Grid { columns, cells } = &widget.kind else { return Cow::Borrowed(widget) };
    if !is_of_slots(cells) {
        return Cow::Borrowed(widget);
    }
    let (across, rows) = (*columns as usize, rows_of(cells.len(), *columns));
    let cells = (0..across).flat_map(|column| cells.iter().skip(column).step_by(across).cloned()).collect();
    Cow::Owned(Widget { kind: Kind::Grid { columns: rows as u32, cells }, ..widget.clone() })
}

fn parted(widgets: &[Widget]) -> (Vec<&Widget>, Vec<&Widget>) {
    let shown = widgets.iter().filter(|widget| !matches!(widget.kind, Kind::Title(_)));
    shown.partition(|widget| matches!(widget.kind, Kind::Group { .. }))
}

struct Tabs<'w> {
    front: u32,
    inside: Vec<&'w Widget>,
    behind: Vec<&'w Widget>,
    before: usize,
}

impl<'w> Tabs<'w> {
    fn of(tabs: &[&'w Widget]) -> Option<Self> {
        let before = tabs.iter().position(|tab| !tab.is_whole)?;
        let (behind, open): (Vec<&Widget>, Vec<&Widget>) = tabs.iter().copied().partition(|tab| tab.is_whole);
        let inside: Vec<&Widget> = open.iter().flat_map(|tab| tab.kind.inside()).collect();
        (!inside.is_empty()).then_some(Self { front: tabs[before].id, inside, behind, before })
    }
}

impl Measures<'_> {
    fn cells(&mut self, widgets: &[&Widget], height: i32) -> (Vec<Element>, i32) {
        let mut width = 0;
        let mut cells = Vec::with_capacity(widgets.len());
        for widget in widgets {
            if matches!(widget.kind, Kind::Separator) {
                width += DIVIDER + GAP;
                let divider = placed("level", (DIVIDER / 2, 4, 1, height - 8));
                cells.push(sized(line("tight"), (DIVIDER, height)).holding([divider]));
                continue;
            }
            let room = self.snug(widget);
            width += room + GAP;
            cells.push(wide(line("tight"), room).holding([self.widget(widget, room)]));
        }
        (cells, width)
    }

    fn upright_need(&mut self, widget: &Widget) -> i32 {
        match &widget.kind {
            Kind::Separator => 0,
            Kind::Column(inside) if !widget.is_whole => {
                inside.iter().map(|widget| self.snug(widget) + GAP).sum::<i32>() - GAP
            }
            _ => self.snug(widget),
        }
    }

    fn upright_cell(&mut self, widget: &Widget, width: i32) -> Element {
        let inside = match &widget.kind {
            Kind::Separator => {
                return sized(line("tight"), (width, DIVIDER)).holding([placed("level", (4, DIVIDER / 2, width - 8, 1))]);
            }
            Kind::Column(inside) if !widget.is_whole => inside.as_slice(),
            _ => std::slice::from_ref(widget),
        };
        let inside = inside.iter().map(|widget| {
            let room = self.snug(widget);
            wide(line("tight"), room).holding([self.widget(widget, room)])
        });
        let inside: Vec<Element> = inside.collect();
        wide(line("beside"), width).holding(inside)
    }

    fn upright_column(&mut self, widgets: &[Widget], tips: Tips) -> Element {
        let (_, shown) = parted(widgets);
        let shown: Vec<Cow<Widget>> = shown.into_iter().map(turned).collect();
        let width = shown.iter().map(|widget| self.upright_need(widget)).max().unwrap_or_default().max(SLOT);
        let controls = [control(Control::Fold, tips.fold, self.coat), control(Control::Lay, tips.turn, self.coat)];
        let cells: Vec<Element> = shown.iter().map(|widget| self.upright_cell(widget, width)).collect();
        let column = line("upright").with("style", format!("padding: {PADDING}px"));
        column.holding([level_grip(width), wide(line("paired"), width).holding(controls)]).holding(cells)
    }

    pub fn loose_upright_bar(&mut self, widgets: &[Widget], tips: Tips) -> Vec<Element> {
        let column = self.upright_column(widgets, tips);
        self.dressed(column)
    }

    pub fn upright_bar(&mut self, widgets: &[Widget], tips: Tips, size: (i32, i32), lean: Lean) -> Vec<Element> {
        let column = self.upright_column(widgets, tips);
        let (tabs, _) = parted(widgets);
        let Some(Tabs { front, inside, behind, .. }) = Tabs::of(&tabs) else {
            return self.dressed(sized(line("tight"), size).holding([bar(size, (0, 0), column)]));
        };
        let (inside, room) = self.bare_cells(&inside);
        let ear = (room - GAP + 2 * EAR_PADDING).max(size.0 + CURVE + SHINE_INSET);
        let names: Vec<(&Widget, String, i32)> = behind.into_iter().map(|tab| self.name_aside(tab)).collect();
        let aside = names.iter().map(|(.., width)| *width).max().unwrap_or_default();
        let whole = ear.max(size.0 + aside);
        let bar_left = if lean == Lean::Left { whole - size.0 } else { 0 };
        let tabs = names.iter().zip(0..).map(|((widget, name, width), at)| {
            let left = if lean == Lean::Left { bar_left - width } else { size.0 - ASIDE_OVERLAP };
            let place = (left, at * (ASIDE_HEIGHT + TAB_GAP), width + ASIDE_OVERLAP, ASIDE_HEIGHT);
            tab(widget, name, place, if lean == Lean::Left { TAB_PADDING } else { TAB_PADDING + ASIDE_OVERLAP })
        });
        let tabs: Vec<Element> = tabs.collect();
        let long = tabs.len() as i32 * (ASIDE_HEIGHT + TAB_GAP);
        let aside = placed("over", (0, ASIDE_TOP, whole, long)).with("id", ASIDE).holding(tabs);
        let front = Name::Held(front).to_string();
        let ear_left = whole - ear;
        let ear = upright_ear(front, (ear, size.0), lean, inside);
        let ear = placed("over", (if lean == Lean::Left { ear_left } else { 0 }, 0, whole, EAR_HEIGHT + CURVE)).with("id", EAR).holding([ear]);
        let shown = [aside, bar(size, (bar_left, EAR_HEIGHT - 1), column), ear];
        self.dressed(sized(line("tight"), (whole, size.1 + EAR_HEIGHT - 1)).holding(shown))
    }

    fn bare_cells(&mut self, widgets: &[&Widget]) -> (Vec<Element>, i32) {
        self.is_bare = true;
        let cells = self.cells(widgets, SLOT);
        self.is_bare = false;
        cells
    }

    fn name_width(&mut self, name: &str) -> i32 {
        self.width_of(name, "9", false) + 2 * TAB_PADDING + 2
    }

    fn cut_name(&mut self, name: &str, width: i32) -> String {
        let words = self.ground.words(name, "9", false);
        text_within(self.ui, self.text, &words, width - 2 * TAB_PADDING)
    }

    fn name_aside<'w>(&mut self, tab: &'w Widget) -> (&'w Widget, String, i32) {
        let name = name_of(tab);
        let width = self.name_width(name);
        if width <= WIDEST_ASIDE { (tab, name.to_owned(), width) } else { (tab, self.cut_name(name, WIDEST_ASIDE), WIDEST_ASIDE) }
    }

    fn tabs_over(&mut self, tabs: Tabs, bar_width: i32) -> (Element, i32) {
        let Tabs { front, inside, behind, before } = tabs;
        let (inside, room) = self.bare_cells(&inside);
        let front_width = room - GAP + 2 * EAR_PADDING;
        let wanted: Vec<i32> = behind.iter().map(|tab| self.name_width(name_of(tab))).collect();
        let widths = narrowed(&wanted, bar_width - CURVE - front_width - TAB_GAP * behind.len() as i32);
        let (mut left, mut shown, mut inside) = (0, Vec::with_capacity(behind.len() + 1), Some(inside));
        let is_last = before == behind.len();
        for (at, ((tab, width), wanted)) in behind.iter().zip(widths).zip(wanted).enumerate() {
            if at == before && let Some(inside) = inside.take() {
                shown.push(ear(Name::Held(front).to_string(), front_width, Seat { left, is_last }, inside));
                left += front_width + TAB_GAP;
            }
            let name = name_of(tab);
            let name = if width < wanted { self.cut_name(name, width) } else { name.to_owned() };
            shown.push(tab_over_the_bar(tab, &name, left, width));
            left += width + TAB_GAP;
        }
        if let Some(inside) = inside {
            shown.push(ear(Name::Held(front).to_string(), front_width, Seat { left, is_last }, inside));
            left += front_width + TAB_GAP;
        }
        let whole = left - TAB_GAP + if is_last { CURVE } else { 0 };
        (placed("over", (0, 0, whole, EAR_HEIGHT + EAR_OVERLAP)).with("id", EAR).holding(shown), whole)
    }

    pub fn quick_bar(&mut self, widgets: &[Widget], tips: Tips) -> Vec<Element> {
        let (ears, shown) = parted(widgets);
        let height = shown.iter().map(|widget| height_of(widget)).max().unwrap_or(SLOT);
        let mut cells = vec![grip(height), controls(tips, height, self.coat)];
        let (own, room) = self.cells(&shown, height);
        cells.extend(own);
        let size = (GRIP_WIDTH + GAP + BUTTON + 2 * PADDING + room, height + 2 * PADDING);
        let row = line("strip").with("style", format!("padding: {PADDING}px")).holding(cells);
        let Some(tabs) = Tabs::of(&ears) else {
            return self.dressed(sized(line("tight"), size).holding([bar(size, (0, 0), row)]));
        };
        let (ears, width) = self.tabs_over(tabs, size.0);
        let whole = (size.0.max(width), size.1 + EAR_HEIGHT);
        self.dressed(sized(line("tight"), whole).holding([bar(size, (0, EAR_HEIGHT), row), ears]))
    }

    pub fn folded_bar(&mut self, title: &str) -> Vec<Element> {
        let owner = element("canvas", "badge").with("id", OWNER).with("params", "");
        let row = line("strip").with("style", format!("padding: {FOLDED_PADDING}px {PADDING}px"));
        let row = row.holding([grip(ICON), owner, control(Control::Unfold, title, self.coat)]);
        self.dressed(sized(line("tight"), FOLDED).holding([bar(FOLDED, (0, 0), row)]))
    }

    pub fn title_above(&mut self, title: &str) -> Vec<Element> {
        let width = self.width_of(title, "9", false) + TITLE_PADDING;
        let words = element("span", "words").saying(title).with("params", "");
        let row = line("strip").with("style", format!("padding: 5px {}px", TITLE_PADDING / 2)).holding([words]);
        self.dressed(plate((width, TITLE_HEIGHT), row))
    }

    pub fn popup(&mut self, widgets: &[Widget], shape: Option<((i32, i32), Joint)>) -> Vec<Element> {
        let room = self.snug_of(widgets);
        let inside = wide(element("div", "stack").with("id", BODY), room).holding(self.all(widgets, room));
        let inside = line("tight").with("style", format!("padding: {POPUP_PADDING}px")).holding([inside]);
        match shape {
            None => self.dressed(inside),
            Some((size, Joint::Loose)) => self.dressed(plate(size, inside)),
            Some((size, Joint::Flush)) => self.dressed(joined_popup(size, 0, inside)),
            Some((size, Joint::Joined)) => self.dressed(joined_popup(size, CURVE, inside)),
        }
    }

    fn dressed(&self, plate: Element) -> Vec<Element> {
        let mut root = plate.with("id", FRAME).with("theme", "classic");
        darken(&mut root);
        let styles = [STYLE, CARD_STYLE, STRIP_STYLE].map(|css| style(&self.coat.dye(css)));
        [root].into_iter().chain(styles).collect()
    }
}

#[cfg(test)]
mod tests {
    use plugins::ui::SlotLook;

    use super::*;

    #[test]
    fn only_the_longest_names_of_the_tabs_are_cut() {
        assert_eq!(narrowed(&[40, 60, 90], 200), [40, 60, 90]);
        assert_eq!(narrowed(&[40, 60, 90], 160), [40, 60, 60]);
        assert_eq!(narrowed(&[40, 60, 90], 30), [LEAST_TAB; 3], "they are always seen");
    }

    #[test]
    fn the_open_tab_is_the_one_that_is_not_clicked_whole() {
        let tab = |id, is_whole| {
            let inside = vec![Widget::new(id + 10, Kind::Separator)];
            Widget { is_whole, ..Widget::new(id, Kind::Group { title: String::new(), inside }) }
        };
        let all = [tab(1, true), tab(2, false), tab(3, true)];
        let tabs = Tabs::of(&all.iter().collect::<Vec<_>>()).expect("one is open");
        assert_eq!((tabs.front, tabs.before, tabs.behind.len(), tabs.inside[0].id), (2, 1, 2, 12));
    }

    #[test]
    fn the_rows_of_slots_are_columns_in_an_upright_bar() {
        let slot = |id| Widget::new(id, Kind::Slot(SlotLook::default()));
        let grid = Widget::new(9, Kind::Grid { columns: 3, cells: (0..6).map(slot).collect() });
        assert_eq!((height_of(&grid), height_of(&slot(0))), (2 * SLOT + SLOT_GAP, SLOT));
        let Kind::Grid { columns, cells } = &turned(&grid).kind else { panic!("it is still a grid") };
        assert_eq!((*columns, cells.iter().map(|cell| cell.id).collect::<Vec<_>>()), (2, vec![0, 3, 1, 4, 2, 5]));
    }
}
