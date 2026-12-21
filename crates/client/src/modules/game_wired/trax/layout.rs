use sound::trax::packs::SAMPLES_PER_PACK;
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::param::{FORCE_CLIPPING, INPUT_PROCESSOR, PARENT_CONTEXT};
use ui::skin::Rect;
use ui::style::DynamicStyle;

use super::super::form::{Caption, ControlId, Text};
use super::super::hit::Hit;
use super::super::layout::{Env, Layouter, SCROLLBAR_MARGIN, SCROLLBAR_WIDTH, at, container, row, stack};
use super::{PackGrid, SamplePad, SoundPack};

pub const ICON_SIZE: i32 = 40;
const PAD_SIZE: i32 = 21;
const PAD_COLUMNS: i32 = 3;
const PAD_SPACING: i32 = 3;
const PAD_FILLS: [Rect; 3] = [Rect::new(4, 0, 13, 21), Rect::new(0, 4, 21, 13), Rect::new(2, 2, 17, 17)];
const PAD_FRAME: &str = "traxeditor_module";
const PAD_NOTE_SIZE: i32 = 19;
const PREVIEW_TOOLTIP: &str = "wiredfurni.params.trax_sound.preview";
const PICKER_HEIGHT: i32 = 366;
const PICKER_COLUMNS: usize = 3;
const PICKER_SPACING: i32 = 6;
const CELL_PADDING: i32 = 6;
const CELL_SPACING: i32 = 3;
const CELL_MIN_HEIGHT: i32 = 75;
const CONTAINER_BUTTON: &str = "container_button";
const ICON_TAG: &str = "#icon";

fn bitmap(name: String, w: i32, h: i32) -> Node {
    Node { kind: "bitmap".into(), name: name.into(), rect: Rect::new(0, 0, w, h), params: PARENT_CONTEXT, ..Node::default() }
}

fn group(w: i32, h: i32, children: Vec<Node>) -> Node {
    Node { params: PARENT_CONTEXT, ..container(w, h, children) }
}

pub fn pack_icon(id: ControlId, pack: i32) -> Node {
    bitmap(Hit::pack_icon(id, pack), ICON_SIZE, ICON_SIZE)
}

impl<E: Env> Layouter<'_, E> {
    pub(in super::super) fn sample_pad(&self, id: ControlId, pad: SamplePad, e: i32) -> Node {
        let (base, selected) = pad.colors();
        let step = PAD_SIZE + PAD_SPACING;
        let pads = (1..=SAMPLES_PER_PACK)
            .map(|index| {
                let color = if index == pad.selected { selected } else { base };
                let mut children: Vec<Node> =
                    PAD_FILLS.iter().map(|&rect| Node { rect, params: PARENT_CONTEXT, background: true, color: Some(color), ..Node::default() }).collect();
                let mut frame =
                    Node { kind: "static_bitmap".into(), rect: Rect::new(0, 0, PAD_SIZE, PAD_SIZE), params: PARENT_CONTEXT, ..Node::default() };
                frame.vars.insert("asset_uri".into(), PAD_FRAME.into());
                children.push(frame);
                children.push(at(bitmap(Hit::sample_note(id, index), PAD_NOTE_SIZE, PAD_NOTE_SIZE), 1, 1));
                let (column, line) = ((index - 1) % PAD_COLUMNS, (index - 1) / PAD_COLUMNS);
                let mut node = Node {
                    kind: "region".into(),
                    name: Hit::Sample(id, index).name().into(),
                    rect: Rect::new(column * step, line * step, PAD_SIZE, PAD_SIZE),
                    params: INPUT_PROCESSOR | PARENT_CONTEXT,
                    children,
                    ..Node::default()
                };
                let tip = self.localize(&Caption::Params { key: PREVIEW_TOOLTIP.into(), params: vec![("index", index.to_string())] });
                node.vars.insert(TOOL_TIP_CAPTION.into(), tip.into());
                node
            })
            .collect();
        group(e, step * (SAMPLES_PER_PACK / PAD_COLUMNS) - PAD_SPACING, pads)
    }

    pub(in super::super) fn pack_grid(&mut self, id: ControlId, grid: &PackGrid, e: i32) -> Node {
        let inner = e - 2 * PICKER_SPACING;
        let mut rows = self.pack_rows(id, grid, inner);
        let mut width = inner;
        if stack(&mut rows, PICKER_SPACING) > PICKER_HEIGHT {
            rows = self.pack_rows(id, grid, inner - SCROLLBAR_WIDTH - SCROLLBAR_MARGIN);
            width = inner - SCROLLBAR_MARGIN;
        }
        let view = self.scroll_view(rows, width, PICKER_HEIGHT, PICKER_SPACING);
        container(e, PICKER_HEIGHT + 2 * PICKER_SPACING, vec![at(view, PICKER_SPACING, PICKER_SPACING)])
    }

    fn pack_rows(&mut self, id: ControlId, grid: &PackGrid, e: i32) -> Vec<Node> {
        let width = e - PICKER_SPACING;
        grid.packs
            .chunks(PICKER_COLUMNS)
            .map(|packs| {
                let count = packs.len() as i32;
                let free = width - (count - 1) * PICKER_SPACING;
                let each = free / count;
                let mut cells: Vec<Node> = packs
                    .iter()
                    .enumerate()
                    .map(|(i, pack)| self.pack_button(id, pack, if i + 1 == packs.len() { free - each * (count - 1) } else { each }))
                    .collect();
                row(&mut cells, PICKER_SPACING);
                let h = cells.iter().map(|c| c.rect.h).max().unwrap_or(0);
                group(e, h, cells)
            })
            .collect()
    }

    fn pack_button(&mut self, id: ControlId, pack: &SoundPack, e: i32) -> Node {
        let (left, top) = (self.style.m.container_button_padding_left, self.style.m.container_button_padding_top);
        let inner = e - 2 * (left + CELL_PADDING);
        let name = self.localize(&pack.name);
        let label = Text { bold: true, ..Text::multiline(Caption::Raw(String::new())) }.colored(self.style.m.soft_text_color);
        let mut text = self.text(&label, &name, inner);
        text.vars.insert("auto_size".into(), "center".into());
        let mut items = vec![at(pack_icon(id, pack.id), (inner - ICON_SIZE) / 2, 0), text];
        let content = stack(&mut items, CELL_SPACING);
        let height = content.max(CELL_MIN_HEIGHT);
        let y = (height as f32 / 2.0 - content as f32 / 2.0) as i32;
        let list = at(group(inner, content, items), CELL_PADDING, CELL_PADDING + y);
        let mut padded = at(group(inner + 2 * CELL_PADDING, height + 2 * CELL_PADDING, vec![list]), left, top);
        padded.tags.push(ICON_TAG.into());
        let mut button = self.style.element(CONTAINER_BUTTON);
        button.name = Hit::Pack(id, pack.id).name().into();
        button.params = (button.params & !PARENT_CONTEXT) | FORCE_CLIPPING;
        button.dynamic = Some(DynamicStyle::Button);
        button.vars.insert(TOOL_TIP_CAPTION.into(), name.into());
        button.resize(e, height + 2 * (CELL_PADDING + top));
        button.children.push(padded);
        at(button, 0, 0)
    }
}
