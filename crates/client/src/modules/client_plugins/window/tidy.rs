use plugins::limits::LONGEST_CANVAS;
use plugins::ui::{Kind, PartValue, SlotPicture, Widget};

const MOST_WIDGETS: usize = 1_500;
const MOST_VIEWS: usize = 20;
const MOST_OPTIONS: usize = 300;
const MOST_OPTIONS_TOGETHER: usize = 6_000;
const LONGEST_TEXT: usize = 10_000;
const MOST_LETTERS: usize = 200_000;
const TALLEST: u32 = 2_000;
const MOST_SPACE: u32 = 400;
const MOST_DECIMALS: u32 = 6;
const MOST_LINES: u32 = 100;

struct Room {
    widgets: usize,
    views: usize,
    options: usize,
    letters: usize,
}

fn finite(number: &mut f64) {
    if !number.is_finite() {
        *number = 0.0;
    }
}

pub fn tidy(widgets: &mut Vec<Widget>) {
    trim(widgets, &mut Room { widgets: MOST_WIDGETS, views: MOST_VIEWS, options: MOST_OPTIONS_TOGETHER, letters: MOST_LETTERS });
}

pub fn touch_pictures(widgets: &mut [Widget]) {
    for widget in widgets {
        widget.is_whole |= matches!(widget.kind, Kind::Image(_) | Kind::Avatar { .. } | Kind::Face { .. } | Kind::Furni { .. } | Kind::FurniView { .. } | Kind::Badge { .. });
        if let Some(inside) = widget.kind.inside_mut() {
            touch_pictures(inside);
        }
    }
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

    fn words(&mut self, kind: &mut Kind) {
        match kind {
            Kind::Text { text, .. } | Kind::ItalicText { text, .. } | Kind::Title(text) | Kind::Link(text) => self.text(text),
            Kind::Button { label, question } => [label, question].into_iter().for_each(|text| self.text(text)),
            Kind::Input { label, value, placeholder, .. } => [label, value, placeholder].into_iter().for_each(|text| self.text(text)),
            Kind::Choice { label, options, .. } | Kind::Radio { label, options, .. } => {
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
            Kind::Group { title, .. } => self.text(title),
            Kind::Avatar { figure, .. } | Kind::Face { figure } => self.text(figure),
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
            | Kind::Fade(_)
            | Kind::Key(_)
            | Kind::Space(_)
            | Kind::Image(_)
            | Kind::Row(_)
            | Kind::Column(_)
            | Kind::Grid { .. }
            | Kind::List { .. }
            | Kind::ListFromBottom { .. }
            | Kind::Popup(_)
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
            Kind::List { height, .. } | Kind::ListFromBottom { height, .. } => *height = (*height).min(TALLEST),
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
    fn a_slider_always_has_numbers_that_can_be_shown() {
        let mut widgets = vec![widget(Kind::Slider { label: String::new(), value: f64::NAN, least: 5.0, most: f64::INFINITY, step: 1.0 })];
        tidy(&mut widgets);
        assert!(matches!(widgets[0].kind, Kind::Slider { value: 5.0, least: 5.0, most: 5.0, .. }));
    }
}
