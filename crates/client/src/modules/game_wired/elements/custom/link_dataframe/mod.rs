mod codec;
mod receive;
mod send;
#[cfg(test)]
mod tests;

pub use self::receive::ReceiveLinkDataframe;
pub use self::send::SendLinkDataframe;

use self::codec::MAX_ROWS;
use super::{Def, dropdown, p};
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, DropdownOption, Form, List, Text, TextWidth, section};

const DUPLICATED_KEY: &str = "wiredfurni.error.variables.name_uniq";

fn label(form: &Form, key: &str, all: [&str; 3]) -> Block {
    let widest = all.iter().map(|k| p(&format!("link.{k}"))).collect();
    Block::Text(Text { y: form.metrics().named_input_offset, width: TextWidth::Widest(widest), ..Text::stretch(p(&format!("link.{key}"))) })
}

fn short_input(form: &mut Form) -> ControlId {
    let mut input = TextInput::new(codec::KEY_LENGTH);
    input.show_limit = false;
    form.add(Control::Input(input))
}

fn row_section(index: usize, lines: Vec<Block>) -> Block {
    let title = Caption::Params { key: "wiredfurni.params.link.row".into(), params: vec![("number", (index + 1).to_string())] };
    section(title, Block::List(List::vertical(lines)))
}

fn row_problem(index: usize, error: Caption) -> Caption {
    let number = Caption::Raw((index + 1).to_string());
    Caption::Filled { key: "wiredfurni.params.link.row_error".into(), params: vec![("number", number), ("error", error)] }
}

fn choose(form: &mut Form, id: ControlId, option: i32) {
    if let Some(d) = form.dropdown_mut(id) {
        let options: Vec<DropdownOption> = std::mem::take(&mut d.options);
        d.reinit(options, option);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Rows {
    count: usize,
    selector: ControlId,
    keys: Vec<ControlId>,
    invalid: bool,
}

impl Rows {
    fn build(form: &mut Form, rows: Vec<(ControlId, Block)>) -> Self {
        let selector = dropdown(form, (0..=MAX_ROWS as i32).map(|n| (n, Caption::Raw(n.to_string()))).collect());
        let mut sections = vec![section(p("link.row_count"), Block::Control(selector))];
        let mut keys = Vec::with_capacity(rows.len());
        for (key, block) in rows {
            keys.push(key);
            sections.push(crate::modules::game_wired::form::keyed(block, key));
        }
        form.blocks.push(Block::List(List::vertical(sections)));
        let rows = Self { count: 0, selector, keys, invalid: false };
        rows.show(form);
        rows
    }

    fn load(&mut self, def: &Def, form: &mut Form, params: usize) -> Vec<codec::Row> {
        let sized = def.def.int_params.len() == params && def.def.variable_ids.len() == MAX_ROWS;
        let decoded = if sized { codec::decode(def.string(), def.int(0)) } else { None };
        self.invalid = decoded.is_none();
        let mut rows = decoded.unwrap_or_default();
        self.count = rows.len();
        choose(form, self.selector, self.count as i32);
        self.show(form);
        rows.resize(MAX_ROWS, codec::Row::default());
        rows
    }

    fn show(&self, form: &mut Form) {
        for (i, key) in self.keys.iter().enumerate() {
            form.set_visible(*key, i < self.count);
        }
    }

    fn picked(&mut self, form: &mut Form) {
        let picked = form.dropdown(self.selector).map_or(0, |d| d.selected);
        self.count = usize::try_from(picked).unwrap_or(0).min(MAX_ROWS);
        self.show(form);
    }
}
