use ui::layout::Node;
use ui::param::{PARENT_CONTEXT, RESIZE_TO_CHILDREN};
use ui::skin::Rect;

pub const TYPE: &str = "balloon";
const PIVOT: &str = "balloon:arrow_pivot";
const LEFT_MIDDLE: &str = "left, middle";
const UP_CENTER: &str = "up, center";
const BORDER_STYLE: i32 = 107;
const LEFT_ARROW: &str = "illumina_light_balloon_arrow_left";
const UP_ARROW: &str = "illumina_light_balloon_arrow_up";
const ARROW_LENGTH: i32 = 6;
const ARROW_BREADTH: i32 = 9;
const EDGE_MARGIN: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pivot {
    LeftMiddle,
    UpCenter,
}

impl Pivot {
    fn of(node: &Node) -> Option<Self> {
        match node.var(PIVOT) {
            Some(LEFT_MIDDLE) => Some(Self::LeftMiddle),
            Some(UP_CENTER) | None => Some(Self::UpCenter),
            Some(_) => None,
        }
    }

    fn arrow(self) -> (&'static str, Rect) {
        match self {
            Self::LeftMiddle => (LEFT_ARROW, Rect::new(0, 0, ARROW_LENGTH, ARROW_BREADTH)),
            Self::UpCenter => (UP_ARROW, Rect::new(0, 0, ARROW_BREADTH, ARROW_LENGTH)),
        }
    }

    fn body(self, size: Rect) -> Rect {
        let inset = ARROW_LENGTH - 1;
        match self {
            Self::LeftMiddle => Rect::new(inset, 0, size.w - inset, size.h),
            Self::UpCenter => Rect::new(0, inset, size.w, size.h - inset),
        }
    }
}

pub fn build(node: &mut Node) {
    let Some(pivot) = Pivot::of(node) else { return };
    let border = Node {
        kind: "border".into(),
        rect: pivot.body(node.rect),
        params: PARENT_CONTEXT | node.params & RESIZE_TO_CHILDREN,
        style: BORDER_STYLE,
        color: node.color,
        children: std::mem::take(&mut node.children),
        ..Node::default()
    };
    let (asset, rect) = pivot.arrow();
    let arrow = Node {
        kind: "static_bitmap".into(),
        rect,
        params: PARENT_CONTEXT,
        color: node.color,
        vars: [("asset_uri".into(), asset.into())].into_iter().collect(),
        ..Node::default()
    };
    node.kind = "container".into();
    node.children = vec![border, arrow];
}

fn middle(length: i32) -> i32 {
    ((length - ARROW_BREADTH) / 2).clamp(EDGE_MARGIN, (length - EDGE_MARGIN).max(EDGE_MARGIN))
}

pub fn point(node: &mut Node) {
    let (pivot, size) = (Pivot::of(node), node.rect);
    let (Some(pivot), [_, arrow]) = (pivot, node.children.as_mut_slice()) else { return };
    match pivot {
        Pivot::LeftMiddle => arrow.rect.y = middle(size.h),
        Pivot::UpCenter => arrow.rect.x = middle(size.w),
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

    #[test]
    fn without_a_pivot_the_arrow_points_up_from_the_centre() {
        let mut node = Node { rect: Rect::new(42, 64, 215, 30), children: vec![Node::default()], ..Node::default() };
        build(&mut node);
        point(&mut node);
        assert_eq!(node.children[0].rect, Rect::new(0, 5, 215, 25));
        assert_eq!(node.children[1].rect, Rect::new(103, 0, 9, 6));
    }
}
