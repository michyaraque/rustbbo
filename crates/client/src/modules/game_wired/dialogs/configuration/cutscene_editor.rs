use proto::messages::{WiredUiConfiguration, WiredUiOption};

use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{AssetButton, Block, Caption, Control, ControlId, Form, List, Text, TextWidth};

const MAX_OPTIONS: usize = 20;
const ID_LENGTH: usize = 40;
const TITLE_LENGTH: usize = 80;
const OPTION_TEXT_LENGTH: usize = 120;
const OPTION_ID_WIDTH: i32 = 110;
const NUMBER_WIDTH: i32 = 20;
const RESTRICT: &str = "a-zA-Z_0-9 ";
const SPACER: i32 = 4;

fn identifier(text: &str) -> String {
    text.replace(' ', "_").to_lowercase()
}

fn input(form: &mut Form, max: usize, placeholder: &str, restrict: bool, width: Option<i32>) -> ControlId {
    let mut t = TextInput::new(max);
    t.placeholder = Some(placeholder.to_string());
    t.width = width;
    if restrict {
        t.restrict = Some(RESTRICT);
    }
    form.add(Control::Input(t))
}

struct Row {
    number: ControlId,
    text: ControlId,
    id: ControlId,
    remove: ControlId,
}

pub struct CutsceneEditor {
    ui_id: ControlId,
    title: ControlId,
    rows: Vec<Row>,
    add: ControlId,
    count: usize,
    pub data: WiredUiConfiguration,
    pub editable: bool,
}

fn bold(key: &str) -> Block {
    Block::Text(Text { bold: true, ..Text::stretch(Caption::key(key)) })
}

impl CutsceneEditor {
    pub fn build(form: &mut Form) -> (Self, Block) {
        let ui_id = input(form, ID_LENGTH, "question1", true, None);
        let title = input(form, TITLE_LENGTH, "wired.ui.cutscene.default_title", false, None);
        let soft = form.metrics().soft_text_color;
        let mut items = vec![
            bold("wired.ui.cutscene.identifier"),
            Block::Control(ui_id),
            Block::Text(Text::multiline(Caption::key("wired.ui.cutscene.identifier.description")).colored(soft)),
            Block::Gap(SPACER),
            bold("wired.ui.title"),
            Block::Control(title),
            Block::Gap(SPACER),
            bold("wired.ui.cutscene.options"),
        ];
        let mut rows = Vec::with_capacity(MAX_OPTIONS);
        for i in 0..MAX_OPTIONS {
            let number = form.add(Control::Anchor);
            let text = input(form, OPTION_TEXT_LENGTH, "wired.ui.cutscene.option_text", false, None);
            let id = input(form, ID_LENGTH, &(i + 1).to_string(), true, Some(OPTION_ID_WIDTH));
            let remove = form.add(Control::Asset(AssetButton { asset: "input_remove", tooltip: "wired.ui.cutscene.remove_option" }));
            let label = Text { bold: true, width: TextWidth::AtLeast(NUMBER_WIDTH), ..Text::stretch(Caption::Raw((i + 1).to_string())) };
            let row = List::row(vec![
                Block::Text(label),
                Block::Control(text),
                Block::Text(Text::stretch(Caption::key("wired.ui.cutscene.option_id"))),
                Block::Control(id),
                Block::Control(remove),
            ])
            .keyed(number);
            items.push(Block::List(row));
            rows.push(Row { number, text, id, remove });
        }
        let add = form.add(Control::Button(Caption::key("wired.ui.cutscene.add_option")));
        items.push(Block::Control(add));
        let editor = Self { ui_id, title, rows, add, count: 1, data: WiredUiConfiguration::default(), editable: true };
        (editor, Block::List(List::vertical(items)))
    }

    fn set_row(&self, form: &mut Form, index: usize, option: &WiredUiOption) {
        let row = &self.rows[index];
        for (id, text) in [(row.text, &option.text), (row.id, &option.id)] {
            if let Some(t) = form.input_mut(id) {
                t.set(text);
            }
        }
    }

    fn row(&self, form: &Form, index: usize) -> WiredUiOption {
        let row = &self.rows[index];
        let get = |id| form.input(id).map(|t| t.text.clone()).unwrap_or_default();
        WiredUiOption { id: get(row.id), text: get(row.text) }
    }

    fn refresh(&self, form: &mut Form) {
        for (i, row) in self.rows.iter().enumerate() {
            form.set_visible(row.number, i < self.count);
            form.set_section_disabled(row.remove, !(self.editable && self.count > 1));
        }
        form.set_visible(self.add, self.count < self.rows.len());
    }

    pub fn show(&mut self, form: &mut Form, data: &WiredUiConfiguration) {
        self.data = data.clone();
        if let Some(t) = form.input_mut(self.ui_id) {
            t.set(&data.ui_id);
        }
        if let Some(t) = form.input_mut(self.title) {
            t.set(&data.title);
        }
        self.count = data.options.len().clamp(1, MAX_OPTIONS);
        for i in 0..self.rows.len() {
            self.set_row(form, i, &data.options.get(i).cloned().unwrap_or_default());
        }
        self.refresh(form);
    }

    pub fn set_editable(&mut self, form: &mut Form, editable: bool) {
        self.editable = editable;
        for id in [self.ui_id, self.title, self.add] {
            form.set_section_disabled(id, !editable);
        }
        for row in &self.rows {
            form.set_section_disabled(row.text, !editable);
            form.set_section_disabled(row.id, !editable);
        }
        self.refresh(form);
    }

    pub fn changed(&mut self, form: &mut Form, id: ControlId) {
        let identifiers = std::iter::once(self.ui_id).chain(self.rows.iter().map(|r| r.id));
        for field in identifiers.filter(|f| *f == id) {
            if let Some(t) = form.input_mut(field) {
                let normalized = identifier(&t.text);
                if normalized != t.text {
                    t.set(&normalized);
                }
            }
        }
    }

    pub fn pressed(&mut self, form: &mut Form, id: ControlId) -> bool {
        if id == self.add {
            if self.editable && self.count < self.rows.len() {
                self.set_row(form, self.count, &WiredUiOption::default());
                self.count += 1;
                self.refresh(form);
            }
            return true;
        }
        let Some(index) = self.rows.iter().position(|r| r.remove == id) else { return false };
        if self.editable && self.count > 1 {
            for i in index..self.count - 1 {
                let next = self.row(form, i + 1);
                self.set_row(form, i, &next);
            }
            self.count -= 1;
            self.set_row(form, self.count, &WiredUiOption::default());
            self.refresh(form);
        }
        true
    }

    pub fn data(&self, form: &Form) -> WiredUiConfiguration {
        let mut data = self.data.clone();
        data.ui_id = form.input(self.ui_id).map(|t| t.text.clone()).unwrap_or_default();
        data.title = form.input(self.title).map(|t| t.text.clone()).unwrap_or_default();
        data.options = (0..self.count).map(|i| self.row(form, i)).collect();
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_join_words_with_underscores_in_lowercase() {
        assert_eq!(identifier("Yes Please"), "yes_please");
    }
}
