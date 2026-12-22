use ui::layout::Node;
use ui::param::{PARENT_CONTEXT, RESIZE_TO_CHILDREN};
use ui::skin::Rect;

pub const TYPE: &str = "progress_indicator";
const SIZE: &str = "progress_indicator:size";
const STYLE: &str = "progress_indicator:style";
const ETCHED: &str = "etched";
const FLAT: &str = "flat";
const SPACING: &str = "3";
const MAXIMUM: usize = 1000;

fn disk_size(style: &str) -> (i32, i32) {
    if style == ETCHED { (10, 11) } else { (8, 8) }
}

fn asset(style: &str, on: bool) -> Box<str> {
    format!("progress_disk_{style}_{}", if on { "on" } else { "off" }).into()
}

pub fn build(node: &mut Node) {
    let size = node.var(SIZE).and_then(|size| size.parse().ok()).unwrap_or(1);
    resize(node, size);
}

pub fn resize(node: &mut Node, size: usize) {
    let style = node.var(STYLE).unwrap_or(FLAT).to_owned();
    let (width, height) = disk_size(&style);
    let disk = Node {
        kind: "static_bitmap".into(),
        rect: Rect::new(0, 0, width, height),
        params: PARENT_CONTEXT,
        vars: [("asset_uri".into(), asset(&style, false))].into_iter().collect(),
        ..Node::default()
    };
    let disks = Node {
        kind: "itemlist_horizontal".into(),
        rect: Rect::new(0, 0, node.rect.w, height),
        params: PARENT_CONTEXT,
        vars: [("spacing".into(), SPACING.into())].into_iter().collect(),
        children: vec![disk; size.clamp(1, MAXIMUM)],
        ..Node::default()
    };
    node.kind = "container".into();
    node.params |= RESIZE_TO_CHILDREN;
    node.children = vec![disks];
}

pub fn place(node: &mut Node, position: usize) {
    let style = node.var(STYLE).unwrap_or(FLAT).to_owned();
    let Some(disks) = node.children.first_mut() else { return };
    for (index, disk) in disks.children.iter_mut().enumerate() {
        disk.vars.insert("asset_uri".into(), asset(&style, index + 1 == position));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_disk_of_the_position_is_lit() {
        let vars = [(STYLE.into(), ETCHED.into()), (SIZE.into(), "3".into())].into_iter().collect();
        let mut node = Node { vars, ..Node::default() };
        build(&mut node);
        place(&mut node, 2);
        let shown =
            |node: &Node| node.children[0].children.iter().filter_map(|d| d.var("asset_uri").map(str::to_owned)).collect::<Vec<_>>();
        assert_eq!(shown(&node), ["progress_disk_etched_off", "progress_disk_etched_on", "progress_disk_etched_off"]);
        place(&mut node, 0);
        assert!(shown(&node).iter().all(|asset| asset.ends_with("_off")));
    }
}
