use std::collections::{BTreeMap, BTreeSet};

use plugins::limits::LONGEST_CANVAS;
use plugins::ui::{BarButtons, CellLook, Kind, Style, PartValue, Scrollbar, SlotPicture, TableLook, Widget};

const MOST_WIDGETS: usize = 1_500;
const MOST_VIEWS: usize = 20;
const MOST_COLUMNS: usize = 12;
const MOST_CELLS: usize = 3_000;
const MOST_CLOTHES: usize = 12;
const MOST_OPTIONS: usize = 300;
const MOST_OPTIONS_TOGETHER: usize = 6_000;
const LONGEST_TEXT: usize = 10_000;
const MOST_LETTERS: usize = 200_000;
const TALLEST: u32 = 2_000;
const MOST_SPACE: u32 = 400;
const MOST_COLORS: usize = 16;
const LONGEST_RADIUS: u32 = 100;
const FARTHEST_SHADOW: i32 = 100;
const MOST_DECIMALS: u32 = 6;
const MOST_LINES: u32 = 100;

struct Room {
    widgets: usize,
    views: usize,
    options: usize,
    letters: usize,
    cells: usize,
    clothes: usize,
}

fn finite(number: &mut f64) {
    if !number.is_finite() {
        *number = 0.0;
    }
}

fn tidy_style(style: &mut Style) {
    for look in style.told_mut() {
        look.colors.truncate(MOST_COLORS);
        look.radii.iter_mut().for_each(|radius| *radius = (*radius).min(LONGEST_RADIUS));
        look.borders.iter_mut().flatten().for_each(|(_, pixels)| *pixels = (*pixels).min(MOST_SPACE));
        look.insets.iter_mut().for_each(|pixels| *pixels = (*pixels).min(MOST_SPACE));
        if let Some((_, right, down)) = &mut look.shadow {
            [right, down].into_iter().for_each(|by| *by = (*by).clamp(-FARTHEST_SHADOW, FARTHEST_SHADOW));
        }
    }
}

fn tidy_bar(bar: &mut Scrollbar) {
    bar.styles_mut().for_each(tidy_style);
    [&mut bar.ends.0, &mut bar.ends.1].into_iter().chain(&mut bar.gap).for_each(|pixels| *pixels = (*pixels).min(MOST_SPACE));
    bar.thumb_length.iter_mut().chain(&mut bar.least_thumb).for_each(|pixels| *pixels = (*pixels).clamp(1, TALLEST));
    if let BarButtons::Painted { length, .. } = &mut bar.buttons {
        *length = (*length).min(MOST_SPACE);
    }
}

pub fn tidy(widgets: &mut Vec<Widget>) {
    trim(widgets, &mut Room { widgets: MOST_WIDGETS, views: MOST_VIEWS, options: MOST_OPTIONS_TOGETHER, letters: MOST_LETTERS, cells: MOST_CELLS, clothes: MOST_CLOTHES });
}

pub fn touch_pictures(widgets: &mut [Widget]) {
    for widget in widgets {
        widget.is_whole |= matches!(widget.kind, Kind::Image(_) | Kind::Avatar { .. } | Kind::PosedAvatar { .. } | Kind::Face { .. } | Kind::Furni { .. } | Kind::FurniView { .. } | Kind::Badge { .. });
        if let Some(inside) = widget.kind.inside_mut() {
            touch_pictures(inside);
        }
    }
}

pub fn take_styles(widgets: &mut [Widget]) -> BTreeMap<u32, Style> {
    let mut found = BTreeMap::new();
    for widget in widgets {
        while let Kind::Styled { style, inside } = &mut widget.kind
            && let Some(inner) = inside.pop()
        {
            found.entry(inner.id).or_insert_with(|| std::mem::take(&mut **style));
            *widget = inner;
        }
        if let Some(inside) = widget.kind.inside_mut() {
            found.extend(take_styles(inside));
        }
    }
    found
}

pub fn take_submits(widgets: &mut [Widget]) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    for widget in widgets {
        if let Kind::Submits(inside) = &mut widget.kind
            && let Some(field) = inside.pop()
        {
            found.insert(field.id);
            *widget = field;
        }
        if let Some(inside) = widget.kind.inside_mut() {
            found.extend(take_submits(inside));
        }
    }
    found
}

pub fn shorten(text: &mut String, most: usize) {
    if text.len() > most {
        text.truncate(text.floor_char_boundary(most));
    }
}

impl Room {
    fn text(&mut self, text: &mut String) {
        shorten(text, LONGEST_TEXT.min(self.letters));
        self.letters -= text.len();
    }

    fn options(&mut self, options: &mut Vec<String>) {
        options.truncate(MOST_OPTIONS.min(self.options));
        self.options -= options.len();
        options.iter_mut().for_each(|option| self.text(option));
    }

    fn table(&mut self, look: &mut TableLook) {
        look.columns.truncate(MOST_COLUMNS.min(self.widgets));
        self.widgets -= look.columns.len();
        let count = look.columns.len();
        look.rows.truncate(self.cells.checked_div(count).unwrap_or_default());
        self.cells -= look.rows.len() * count;
        look.columns.iter_mut().for_each(|column| self.text(&mut column.title));
        for row in &mut look.rows {
            row.resize_with(count, CellLook::default);
            row.iter_mut().for_each(|cell| self.text(&mut cell.text));
        }
        if let Some(height) = &mut look.height {
            *height = (*height).min(TALLEST);
        }
    }

    fn words(&mut self, kind: &mut Kind) {
        match kind {
            Kind::Text { text, .. } | Kind::ItalicText { text, .. } | Kind::Title(text) | Kind::Link(text) | Kind::Code(text) => self.text(text),
            Kind::Button { label, question } | Kind::DressedButton { label, question, .. } => [label, question].into_iter().for_each(|text| self.text(text)),
            Kind::Input { label, value, placeholder, .. } => [label, value, placeholder].into_iter().for_each(|text| self.text(text)),
            Kind::Choice { label, options, .. } | Kind::Radio { label, options, .. } | Kind::Segments { label, options, .. } => {
                self.text(label);
                self.options(options);
            }
            Kind::Tabs { heads, .. } => {
                heads.truncate(MOST_OPTIONS.min(self.options));
                self.options -= heads.len();
                heads.iter_mut().flat_map(|head| [&mut head.title, &mut head.tip]).for_each(|text| self.text(text));
            }
            Kind::Toggle { label, .. }
            | Kind::Slider { label, .. }
            | Kind::Number { label, .. }
            | Kind::Color { label, .. }
            | Kind::Progress { label, .. } => {
                self.text(label)
            }
            Kind::Header { title, style, .. } => {
                self.text(title);
                style.iter_mut().for_each(|style| tidy_style(style));
            }
            Kind::Group { title, .. } | Kind::Fold { title, .. } => self.text(title),
            Kind::Box { look, .. } => {
                tidy_style(&mut look.style);
                look.padding = look.padding.min(MOST_SPACE);
                [&mut look.width, &mut look.height].into_iter().flatten().for_each(|side| *side = (*side).clamp(1, TALLEST));
            }
            Kind::Scrollbar(bar) | Kind::Barred { bar, .. } => tidy_bar(bar),
            Kind::Styled { style, .. } | Kind::TabStyle(style) => tidy_style(style),
            Kind::Item { look, .. } => [&mut look.title, &mut look.detail].into_iter().for_each(|text| self.text(text)),
            Kind::Noted { look, .. } => self.text(&mut look.text),
            Kind::Alert { text, button, .. } => [text, button].into_iter().for_each(|text| self.text(text)),
            Kind::Table(look) => self.table(look),
            Kind::Rich(pieces) => {
                pieces.truncate(MOST_OPTIONS.min(self.options));
                self.options -= pieces.len();
                pieces.iter_mut().for_each(|piece| self.text(&mut piece.text));
            }
            Kind::Avatar { figure, .. } | Kind::PosedAvatar { figure, .. } | Kind::Face { figure } => self.text(figure),
            Kind::Garments { .. } | Kind::GarmentColors { .. } if self.clothes == 0 => *kind = Kind::Separator,
            Kind::Garments { look, height, .. } | Kind::GarmentColors { look, height, .. } => {
                self.clothes -= 1;
                *height = (*height).min(TALLEST);
                self.text(&mut look.figure);
            }
            Kind::Furni { name } | Kind::FurniView { name, .. } => self.text(name),
            Kind::Badge { code } => self.text(code),
            Kind::Canvas(look) => (look.width, look.height) = (look.width.clamp(1, LONGEST_CANVAS), look.height.clamp(1, LONGEST_CANVAS)),
            Kind::Slot(look) => {
                self.text(&mut look.label);
                if let Some(SlotPicture::Furni(text) | SlotPicture::Badge(text) | SlotPicture::Head(text) | SlotPicture::FurniView(text, _)) = &mut look.picture {
                    self.text(text);
                }
            }
            Kind::View { .. } if self.views == 0 => *kind = Kind::Separator,
            Kind::View { parts, .. } => {
                self.views -= 1;
                parts.truncate(self.widgets);
                self.widgets -= parts.len();
                for part in parts {
                    match &mut part.value {
                        PartValue::Text(text) | PartValue::Field(text) => self.text(text),
                        PartValue::Picked { options, .. } => self.options(options),
                        PartValue::Button { text, .. } => text.iter_mut().for_each(|text| self.text(text)),
                        PartValue::AsWritten | PartValue::IsOn(_) | PartValue::Image(_) | PartValue::Canvas(_) => {}
                    }
                }
            }
            Kind::Separator
            | Kind::Frame(_)
            | Kind::Accent(_)
            | Kind::Across(_)
            | Kind::Fade(_)
            | Kind::Key(_)
            | Kind::Space(_)
            | Kind::Image(_)
            | Kind::Row(_)
            | Kind::Column(_)
            | Kind::Grid { .. }
            | Kind::List { .. }
            | Kind::ListFromBottom { .. }
            | Kind::ListFill { .. }
            | Kind::Popup(_)
            | Kind::Sortable(_)
            | Kind::Submits(_)
            | Kind::RightClick => {}
        }
    }
}

fn trim(widgets: &mut Vec<Widget>, room: &mut Room) {
    widgets.truncate(room.widgets);
    room.widgets -= widgets.len();
    for widget in widgets {
        room.text(&mut widget.tip);
        room.words(&mut widget.kind);
        match &mut widget.kind {
            Kind::Slider { value, least, most, step, .. } => {
                [&mut *value, &mut *least, &mut *most, &mut *step].into_iter().for_each(finite);
                *most = most.max(*least);
                *value = value.clamp(*least, *most);
            }
            Kind::Number { value, least, most, decimals, step, .. } => {
                [&mut *value, &mut *least, &mut *most, &mut *step].into_iter().for_each(finite);
                *most = most.max(*least);
                *decimals = (*decimals).min(MOST_DECIMALS);
            }
            Kind::Space(pixels) => *pixels = (*pixels).min(MOST_SPACE),
            Kind::Input { lines, .. } => *lines = (*lines).min(MOST_LINES),
            Kind::List { height, .. } | Kind::ListFromBottom { height, .. } | Kind::ListFill { height, .. } => *height = (*height).min(TALLEST),
            Kind::Progress { part, .. } => *part = if part.is_finite() { part.clamp(0.0, 1.0) } else { 0.0 },
            _ => {}
        }
        if let Some(inside) = widget.kind.inside_mut() {
            trim(inside, room);
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::color::Color;
    use plugins::ui::BoxLook;

    use super::*;

    fn widget(kind: Kind) -> Widget {
        Widget::new(0, kind)
    }

    #[test]
    fn too_many_widgets_are_left_out_wherever_they_are() {
        let row = widget(Kind::Row(vec![widget(Kind::Separator); MOST_WIDGETS]));
        let mut widgets = vec![row.clone(), row];
        tidy(&mut widgets);
        let inside: Vec<usize> = widgets.iter().map(|widget| widget.kind.inside().len()).collect();
        assert_eq!(inside, [MOST_WIDGETS - 2, 0]);
    }

    #[test]
    fn neither_the_words_nor_the_options_of_a_view_have_no_end() {
        let long = "ñ".repeat(LONGEST_TEXT);
        let choice = Kind::Choice { label: String::new(), options: vec![long.clone(); 400], chosen: None };
        let mut widgets = vec![widget(Kind::Title(long)), widget(Kind::Space(u32::MAX))];
        widgets.extend(std::iter::repeat_n(widget(choice), 60));
        tidy(&mut widgets);
        let options = |widget: &Widget| if let Kind::Choice { options, .. } = &widget.kind { options.clone() } else { Vec::new() };
        let options: Vec<String> = widgets.iter().flat_map(options).collect();
        assert!(options.len() <= MOST_OPTIONS_TOGETHER && options.iter().map(String::len).sum::<usize>() <= MOST_LETTERS);
        assert!(matches!(&widgets[0].kind, Kind::Title(title) if title.len() == LONGEST_TEXT));
        assert_eq!(widgets[1].kind, Kind::Space(MOST_SPACE));
    }

    #[test]
    fn a_style_is_taken_from_around_its_control() {
        let button = Widget::new(7, Kind::Button { label: "Go".into(), question: String::new() });
        let around = |inner: Widget, color| Widget::new(7, Kind::Styled { style: Box::new(Style::from(color)), inside: vec![inner] });
        let row = Widget::new(1, Kind::Row(vec![around(around(button.clone(), Color::RED), Color::BLUE)]));
        let mut widgets = vec![row];
        let styles = take_styles(&mut widgets);
        assert_eq!(styles.into_iter().collect::<Vec<_>>(), [(7, Style::from(Color::BLUE))], "the last one that was said");
        assert_eq!(widgets[0].kind.inside(), [button]);
    }

    #[test]
    fn a_box_without_end_is_made_smaller() {
        let style = Style::from(Color::BLUE).round(u32::MAX).hovered(|style| style.inset(u32::MAX));
        let without_end = BoxLook { style, padding: u32::MAX, width: Some(u32::MAX), height: Some(0), is_in_the_middle: false };
        let mut widgets = vec![widget(Kind::Box { look: Box::new(without_end), inside: Vec::new() })];
        tidy(&mut widgets);
        let Kind::Box { look, .. } = &widgets[0].kind else { panic!("it is still a box") };
        assert_eq!((look.padding, look.width, look.height), (MOST_SPACE, Some(TALLEST), Some(1)));
        assert!(look.style.told().all(|state| state.radii == [LONGEST_RADIUS; 4]));
        assert_eq!(look.style.looks().hovered.insets, [MOST_SPACE; 4]);
    }

    #[test]
    fn every_picture_of_an_older_plugin_can_be_clicked() {
        let badge = widget(Kind::Badge { code: "ADM".into() });
        let mut widgets = vec![badge.clone(), widget(Kind::Row(vec![badge, widget(Kind::Separator)]))];
        touch_pictures(&mut widgets);
        let inside = widgets[1].kind.inside();
        assert_eq!([widgets[0].is_whole, widgets[1].is_whole, inside[0].is_whole, inside[1].is_whole], [true, false, true, false]);
    }

    #[test]
    fn the_parts_of_a_view_count_as_widgets() {
        let part = plugins::ui::Part { id: 1, name: "a".into(), is_shown: true, is_enabled: true, value: PartValue::AsWritten };
        let mut widgets = vec![widget(Kind::View { file: "a.html".into(), parts: vec![part; 1_000] }); 3];
        tidy(&mut widgets);
        let parts = widgets.iter().map(|widget| if let Kind::View { parts, .. } = &widget.kind { parts.len() } else { 0 });
        assert_eq!(parts.sum::<usize>(), MOST_WIDGETS - 3);
        let mut widgets = vec![widget(Kind::View { file: "a.html".into(), parts: Vec::new() }); 100];
        tidy(&mut widgets);
        assert_eq!(widgets.iter().filter(|widget| matches!(widget.kind, Kind::View { .. })).count(), MOST_VIEWS);
    }

    #[test]
    fn a_table_has_a_limit_and_every_row_has_all_its_cells() {
        let columns = vec![plugins::ui::ColumnLook::default(); 40];
        let look = TableLook { columns, rows: vec![vec![CellLook::default(); 3]; 9_000], height: Some(u32::MAX), ..TableLook::default() };
        let mut widgets = vec![widget(Kind::Table(look.clone())), widget(Kind::Table(look)), widget(Kind::Table(TableLook::default()))];
        tidy(&mut widgets);
        let Kind::Table(look) = &widgets[0].kind else { panic!("a table") };
        assert_eq!((look.columns.len(), look.rows.len() * MOST_COLUMNS, look.height), (MOST_COLUMNS, MOST_CELLS, Some(TALLEST)));
        assert!(look.rows.iter().all(|row| row.len() == MOST_COLUMNS));
        assert!(matches!(&widgets[1].kind, Kind::Table(look) if look.rows.is_empty()), "the cells are for the whole window");
    }

    #[test]
    fn a_slider_always_has_numbers_that_can_be_shown() {
        let mut widgets = vec![widget(Kind::Slider { label: String::new(), value: f64::NAN, least: 5.0, most: f64::INFINITY, step: 1.0 })];
        tidy(&mut widgets);
        assert!(matches!(widgets[0].kind, Kind::Slider { value: 5.0, least: 5.0, most: 5.0, .. }));
    }
}
