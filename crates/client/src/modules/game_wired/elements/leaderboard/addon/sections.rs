use super::{Addon, ENTRIES_LABEL_MIN, key};
use crate::modules::game_wired::form::{Block, Caption, Form, List, Text, TextWidth, collapsible, section};

const LOCATION_SPACING: i32 = 4;
const GENERAL_SPACING: i32 = 2;

impl Addon {
    pub(super) fn rebuild(&mut self, form: &mut Form) {
        self.revision += 1;
        let blocks = self.blocks(form);
        let end = (self.first_block + self.block_count).min(form.blocks.len());
        form.blocks.splice(self.first_block..end, blocks);
    }

    pub(super) fn blocks(&self, form: &Form) -> Vec<Block> {
        vec![
            self.general(form),
            self.columns_section(form),
            self.multi_section(form),
            collapsible(key("section.filter"), Block::Control(self.ids.filter), self.ids.filter_expand),
            self.location_section(form),
        ]
    }

    fn general(&self, form: &Form) -> Block {
        let labels = vec![key("title"), key("description")];
        let label = |caption: Caption| Block::Text(Text { width: TextWidth::Widest(labels.clone()), ..Text::stretch(caption) });
        let mut items = Vec::new();
        if let Some(warning) = self.warning() {
            items.push(Block::Text(Text::multiline(key(warning)).colored(form.metrics().red_text_color)));
        }
        items.push(Block::List(List::row(vec![label(key("title")), Block::Control(self.ids.title)])));
        items.push(Block::List(List::row(vec![label(key("description")), Block::Control(self.ids.description)])));
        let entries = Text { width: TextWidth::AtLeast(ENTRIES_LABEL_MIN), ..Text::stretch(key("entries_per_page")) };
        let headings = List::line(vec![Block::Text(Text::overflow(key("section.sorting"))), Block::Text(entries)]);
        let pickers = List::row(vec![Block::Control(self.ids.sort), Block::Control(self.ids.page_size)]);
        items.push(Block::List(List::vertical(vec![Block::List(headings), Block::List(pickers)]).spaced(GENERAL_SPACING)));
        section(key("section.general"), Block::List(List::vertical(items)))
    }

    fn columns_section(&self, form: &Form) -> Block {
        let count = List::row(vec![Block::Text(Text::stretch(key("columns.count"))), Block::Control(self.ids.count)]);
        let mut items = vec![Block::List(count)];
        if !self.value_choices {
            items.push(Block::Text(Text::multiline(key("value_unavailable")).colored(form.metrics().soft_text_color)));
        }
        for row in 0..self.column_count {
            let cells =
                vec![Block::Control(self.ids.types[row]), Block::Control(self.ids.labels[row]), Block::Control(self.ids.widths[row])];
            items.push(Block::List(List::row(cells)));
        }
        if self.column_info_visible(form) {
            items.push(Block::Text(Text::multiline(key("column_type_info")).colored(form.metrics().soft_text_color)));
        }
        section(key("section.columns"), Block::List(List::vertical(items)))
    }

    fn multi_section(&self, form: &Form) -> Block {
        let labels: Vec<Caption> = self.choices.iter().map(|c| Caption::Raw(format!("{} =", c.technical))).collect();
        let mut items = vec![
            Block::Text(Text::multiline(key("multi_variable_info")).colored(form.metrics().soft_text_color)),
            Block::Control(self.ids.suggest),
        ];
        for (i, label) in labels.iter().enumerate() {
            let text = Text { width: TextWidth::Widest(labels.clone()), ..Text::stretch(label.clone()) };
            items.push(Block::List(List::row(vec![Block::Text(text), Block::Control(self.ids.names[i])])));
        }
        collapsible(key("section.multi_variable"), Block::List(List::vertical(items)), self.ids.multi)
    }

    fn location_section(&self, form: &Form) -> Block {
        let published = self.context.as_ref().is_some_and(|c| c.overlay_instance_id > 0);
        let status = match (self.location_active, published) {
            (true, true) => "location.drag_published",
            (true, false) => "location.drag_status",
            (false, _) => "location.unavailable",
        };
        let dash = || Block::Text(Text::stretch(Caption::Raw("-".into())));
        let fields = List::row(vec![
            Block::Text(Text::stretch(key("location.tile"))),
            Block::Control(self.ids.tile_x),
            dash(),
            Block::Control(self.ids.tile_y),
            Block::Spacer,
            Block::Text(Text::stretch(key("location.offset"))),
            Block::Control(self.ids.offset_x),
            dash(),
            Block::Control(self.ids.altitude),
        ])
        .spaced(LOCATION_SPACING);
        let mut content =
            List::vertical(vec![Block::Text(Text::multiline(key(status)).colored(form.metrics().soft_text_color)), Block::List(fields)]);
        content.disabled = !self.location_active;
        section(key("section.location"), Block::List(content))
    }
}
