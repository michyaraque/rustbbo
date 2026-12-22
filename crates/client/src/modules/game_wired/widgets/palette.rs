use ui::layout::Node;
use ui::skin::Rect;

use super::super::form::ControlId;
use super::super::hit::Hit;
use super::super::palette::{BORDER, CELL_SIZE, Palette, SELECTED_BORDER, SELECTED_INNER};

fn filled(x: i32, y: i32, size: i32, color: u32, children: Vec<Node>) -> Node {
    Node { rect: Rect::new(x, y, size, size), background: true, color: Some(color & 0x00FF_FFFF), children, ..Node::default() }
}

pub(super) fn palette_node(id: ControlId, palette: &Palette) -> Node {
    let cells = palette
        .colors
        .iter()
        .enumerate()
        .map(|(i, &color)| {
            let (x, y) = palette.cell(i);
            let selected = color == palette.color;
            let inner = if selected {
                filled(1, 1, CELL_SIZE - 2, SELECTED_INNER, vec![filled(1, 1, CELL_SIZE - 4, color, Vec::new())])
            } else {
                filled(1, 1, CELL_SIZE - 2, color, Vec::new())
            };
            let mut cell = filled(x, y, CELL_SIZE, if selected { SELECTED_BORDER } else { BORDER }, vec![inner]);
            cell.name = Hit::Palette(id, i as i32).name().into();
            cell.kind = "region".into();
            cell.params |= ui::param::INPUT_PROCESSOR;
            cell
        })
        .collect();
    Node { rect: Rect::new(0, 0, palette.width(), palette.height()), children: cells, ..Node::default() }
}
