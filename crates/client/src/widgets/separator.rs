use ui::layout::Node;
use ui::param::{H_STRETCH, PARENT_CONTEXT, V_STRETCH};
use ui::skin::Rect;

pub const TYPE: &str = "separator";
const VERTICAL: &str = "separator:vertical";
const HORIZONTAL_LINE: &str = "illumina_light_separator_horizontal";
const VERTICAL_LINE: &str = "illumina_light_separator_vertical";
const LINE_TAG: &str = "_SEPARATOR_LINE";
const THICKNESS: i32 = 2;

fn line(rect: Rect, vertical: bool) -> Node {
    let (asset, wrap, stretch) = if vertical { (VERTICAL_LINE, "wrap_y", V_STRETCH) } else { (HORIZONTAL_LINE, "wrap_x", H_STRETCH) };
    let vars = [("asset_uri", asset), ("stretched_x", "false"), ("stretched_y", "false"), (wrap, "true")];
    Node {
        kind: "static_bitmap".into(),
        rect,
        params: PARENT_CONTEXT | stretch,
        vars: vars.into_iter().map(|(key, value)| (key.into(), value.into())).collect(),
        tags: vec![LINE_TAG.into()],
        ..Node::default()
    }
}

fn gaps(length: i32, mut holes: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    holes.sort_unstable();
    let mut start = 0;
    let mut spans = Vec::with_capacity(holes.len() + 1);
    for (from, to) in holes {
        if from > start {
            spans.push((start, from.min(length)));
        }
        start = start.max(to);
    }
    if start < length {
        spans.push((start, length));
    }
    spans
}

pub fn draw(node: &mut Node) {
    node.children.retain(|child| !child.has_tag(LINE_TAG));
    let vertical = node.var(VERTICAL) == Some("true");
    let (length, breadth) = if vertical { (node.rect.h, node.rect.w) } else { (node.rect.w, node.rect.h) };
    let at = breadth / 2 - 1;
    let holes = node
        .children
        .iter()
        .filter(|child| child.visible)
        .map(|child| {
            if vertical {
                (child.rect.y, child.rect.h, child.rect.x, child.rect.w)
            } else {
                (child.rect.x, child.rect.w, child.rect.y, child.rect.h)
            }
        })
        .filter(|&(_, _, across, size)| across < at + THICKNESS && across + size > at)
        .map(|(along, size, ..)| (along, along + size))
        .collect();
    let lines = gaps(length, holes).into_iter().map(|(from, to)| {
        let rect = if vertical { Rect::new(at, from, THICKNESS, to - from) } else { Rect::new(from, at, to - from, THICKNESS) };
        line(rect, vertical)
    });
    node.children.splice(0..0, lines);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_stops_around_visible_children() {
        let child = |x: i32, visible: bool| Node { rect: Rect::new(x, 0, 20, 20), visible, ..Node::default() };
        let mut node = Node { rect: Rect::new(0, 0, 100, 25), children: vec![child(10, true), child(60, false)], ..Node::default() };
        draw(&mut node);
        draw(&mut node);
        let lines: Vec<Rect> = node.children.iter().filter(|c| c.has_tag(LINE_TAG)).map(|c| c.rect).collect();
        assert_eq!(lines, [Rect::new(0, 11, 10, 2), Rect::new(30, 11, 70, 2)]);
        assert_eq!(node.children.len(), 4);
    }

    #[test]
    fn a_vertical_line_runs_down_its_middle() {
        let mut node = Node { rect: Rect::new(0, 0, 10, 275), ..Node::default() };
        node.vars.insert(VERTICAL.into(), "true".into());
        draw(&mut node);
        assert_eq!(node.children[0].rect, Rect::new(4, 0, 2, 275));
    }
}
