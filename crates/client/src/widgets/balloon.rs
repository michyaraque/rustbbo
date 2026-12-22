use ui::layout::Node;
use ui::param::{PARENT_CONTEXT, RESIZE_TO_CHILDREN};
use ui::skin::Rect;

pub const TYPE: &str = "balloon";
const PIVOT: &str = "balloon:arrow_pivot";
const LEFT_MIDDLE: &str = "left, middle";
const BORDER_STYLE: i32 = 107;
const ARROW: &str = "illumina_light_balloon_arrow_left";
const ARROW_SIZE: (i32, i32) = (6, 9);
const EDGE_MARGIN: i32 = 6;

pub fn build(node: &mut Node) {
    if node.var(PIVOT) != Some(LEFT_MIDDLE) {
        return;
    }
    let inset = ARROW_SIZE.0 - 1;
    let border = Node {
        kind: "border".into(),
        rect: Rect::new(inset, 0, node.rect.w - inset, node.rect.h),
        params: PARENT_CONTEXT | node.params & RESIZE_TO_CHILDREN,
        style: BORDER_STYLE,
        color: node.color,
        children: std::mem::take(&mut node.children),
        ..Node::default()
    };
    let arrow = Node {
        kind: "static_bitmap".into(),
        rect: Rect::new(0, 0, ARROW_SIZE.0, ARROW_SIZE.1),
        params: PARENT_CONTEXT,
        color: node.color,
        vars: [("asset_uri".into(), ARROW.into())].into_iter().collect(),
        ..Node::default()
    };
    node.kind = "container".into();
    node.children = vec![border, arrow];
}

pub fn point(node: &mut Node) {
    let height = node.rect.h;
    if let [_, arrow] = node.children.as_mut_slice() {
        arrow.rect.y = ((height - ARROW_SIZE.1) / 2).clamp(EDGE_MARGIN, (height - EDGE_MARGIN).max(EDGE_MARGIN));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_points_left_from_the_middle_of_the_border() {
        let text = Node { rect: Rect::new(0, 0, 80, 25), ..Node::default() };
        let vars = [(PIVOT.into(), LEFT_MIDDLE.into())].into_iter().collect();
        let mut node = Node { rect: Rect::new(229, 105, 85, 25), color: Some(1), vars, children: vec![text], ..Node::default() };
        build(&mut node);
        point(&mut node);
        assert_eq!(node.children[0].rect, Rect::new(5, 0, 80, 25));
        assert_eq!(node.children[0].children.len(), 1);
        assert_eq!((node.children[1].rect, node.children[1].color), (Rect::new(0, 8, 6, 9), Some(1)));
    }
}
