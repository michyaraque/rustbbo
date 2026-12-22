use super::super::{Def, Logic, Request, p, radio_value, set_text, text};
use super::names::PlaceholderName;
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{
    Block, Caption, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, List, Radio, RadioItem, Text, section,
};

const FROM_VALUE: i32 = 0;
const FROM_ROOM: i32 = 1;
const GLOBAL_VALUE_LENGTH: usize = 100;

fn named_dropdown(form: &mut Form, label: &str) -> (ControlId, Block) {
    let id = form.add(Control::Dropdown(Dropdown::new(DropdownWidth::Flexible)));
    let text = Text { y: form.metrics().named_input_offset, ..Text::stretch(p(label)) };
    (id, Block::List(List::line(vec![Block::Text(text), Block::Control(id)])))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalPlaceholder {
    name: PlaceholderName,
    source: ControlId,
    value: ControlId,
    room: ControlId,
    placeholder: ControlId,
    shared: Option<Vec<proto::messages::SharedPlaceholder>>,
    last: Option<String>,
}

impl GlobalPlaceholder {
    fn rooms(&self) -> Vec<DropdownOption> {
        let mut seen = Vec::new();
        let mut rooms: Vec<DropdownOption> = Vec::new();
        for s in self.shared.iter().flatten() {
            if !seen.contains(&s.room_id) {
                seen.push(s.room_id);
                rooms.push(DropdownOption::new(s.room_id, Caption::Raw(s.room_name.clone())));
            }
        }
        rooms.sort_by_key(|o| caption_text(&o.caption).to_lowercase());
        rooms
    }

    fn placeholders_for(&self, form: &mut Form, room: i32, current: Option<&str>) {
        let mut options = Vec::new();
        let mut selected = -1;
        for s in self.shared.iter().flatten().filter(|s| s.room_id == room) {
            if current == Some(s.placeholder_name.as_str()) {
                selected = options.len() as i32;
            }
            options.push(DropdownOption::new(options.len() as i32, Caption::Raw(s.placeholder_name.clone())));
        }
        if let Some(d) = form.dropdown_mut(self.placeholder) {
            d.reinit(options, selected);
        }
    }

    fn selected_placeholder(&self, form: &Form) -> Option<String> {
        let d = form.dropdown(self.placeholder)?;
        d.options.iter().find(|o| o.id == d.selected).map(|o| caption_text(&o.caption).to_string())
    }
}

fn caption_text(caption: &Caption) -> &str {
    match caption {
        Caption::Raw(t) | Caption::Key(t) => t,
        _ => "",
    }
}

impl Logic for GlobalPlaceholder {
    fn build(form: &mut Form) -> Self {
        let name = PlaceholderName::build(form, p("texts.placeholder_name"), "$");
        let value = form.add(Control::Input(TextInput::new(GLOBAL_VALUE_LENGTH)));
        let (room, room_row) = named_dropdown(form, "room_selection");
        let (placeholder, placeholder_row) = named_dropdown(form, "placeholder_selection");
        let items = vec![
            RadioItem { under: Some(Block::Control(value)), ..RadioItem::text(FROM_VALUE, p("from_value")) },
            RadioItem {
                under: Some(Block::List(List::vertical(vec![room_row, placeholder_row]))),
                ..RadioItem::text(FROM_ROOM, p("from_another_room"))
            },
        ];
        let source = form.add(Control::Radio(Radio::grid(items, 1)));
        form.blocks.push(section(p("choose_type"), Block::Control(source)));
        Self { name, source, value, room, placeholder, shared: None, last: None }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.last = None;
        let kind = def.int(0);
        let mut parts = def.string().splitn(2, '\t');
        let (name, second) = (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or_default().to_string());
        self.name.set(form, &name);
        self.shared = def.def.context.reference_placeholders.clone();
        let missing = self.shared.is_none();
        if let Some(r) = form.radio_mut(self.source) {
            for item in &mut r.items {
                item.disabled = match item.id {
                    FROM_ROOM => missing,
                    _ => missing && kind == FROM_ROOM,
                };
            }
            r.select(kind);
        }
        for id in [self.room, self.placeholder] {
            if let Some(d) = form.dropdown_mut(id) {
                d.reinit(Vec::new(), -1);
            }
        }
        if kind == FROM_VALUE {
            set_text(form, self.value, &second);
            if !missing {
                let rooms = self.rooms();
                if let Some(d) = form.dropdown_mut(self.room) {
                    d.reinit(rooms, -1);
                }
            }
        } else {
            set_text(form, self.value, "");
            let rooms = self.rooms();
            let room = def.int(2);
            if let Some(d) = form.dropdown_mut(self.room) {
                d.reinit(rooms, room);
            }
            let selected = form.dropdown(self.room).map_or(-1, |d| d.selected);
            if form.dropdown(self.room).is_some_and(|d| d.options.iter().any(|o| o.id == selected)) {
                self.placeholders_for(form, selected, Some(&second));
            }
            self.last = self.selected_placeholder(form);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let kind = radio_value(form, self.source);
        vec![kind, 0, if kind == FROM_VALUE { 0 } else { form.dropdown(self.room).map_or(-1, |d| d.selected) }]
    }

    fn string_param(&self, form: &Form) -> String {
        let mut out = format!("{}\t", self.name.name(form));
        if radio_value(form, self.source) == FROM_VALUE {
            out.push_str(&text(form, self.value));
        } else if let Some(name) = self.selected_placeholder(form) {
            out.push_str(&name);
        }
        out
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.name.input {
            self.name.refresh(form);
        } else if control == self.room {
            let room = form.dropdown(self.room).map_or(-1, |d| d.selected);
            self.placeholders_for(form, room, None);
        } else if control == self.placeholder {
            let current = self.name.name(form);
            let selected = self.selected_placeholder(form);
            if current.is_empty() || self.last.as_deref() == Some(current.as_str()) {
                self.name.set(form, selected.as_deref().unwrap_or_default());
            }
            self.last = selected;
        }
        Request::None
    }
}
