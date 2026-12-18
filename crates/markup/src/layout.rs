use taffy::geometry::Size;
use taffy::prelude::{AvailableSpace, NodeId, TaffyMaxContent, TaffyTree};
use taffy::style::LengthPercentage;
use ui::expand::{CONTENT, Templates, expand};
use ui::layout::Node;
use ui::skin::{Descriptions, Rect};

use crate::Error;
use crate::document::{Document, Item};
use crate::tags;

#[derive(Clone, Copy)]
pub struct Theme<'a> {
    pub descriptions: &'a Descriptions,
    pub templates: &'a Templates,
}

enum Leaf {
    Text(Box<Node>),
    Fixed(f32, f32),
}

struct Built {
    id: NodeId,
    inset: (i32, i32),
    children: Vec<Built>,
}

fn content_at(node: &Node, origin: (i32, i32)) -> Option<Rect> {
    let at = (origin.0 + node.rect.x, origin.1 + node.rect.y);
    if node.has_tag(CONTENT) {
        return Some(Rect::new(at.0, at.1, node.rect.w, node.rect.h));
    }
    node.children.iter().find_map(|c| content_at(c, at))
}

fn insets(node: &Node, theme: Theme) -> [i32; 4] {
    let Some(size) = theme.templates.layout_size(theme.descriptions, &node.kind, node.style) else { return [0; 4] };
    let mut probe = Node { kind: node.kind.clone(), style: node.style, rect: Rect::new(0, 0, size.w, size.h), ..Node::default() };
    expand(&mut probe, theme.descriptions, theme.templates);
    let Some(content) = probe.children.iter().find_map(|c| content_at(c, (0, 0))) else { return [0; 4] };
    [content.y, size.w - content.x - content.w, size.h - content.y - content.h, content.x]
}

fn intrinsic(item: &Item, theme: Theme) -> Option<Leaf> {
    if tags::is_text(&item.node.kind) {
        return Some(Leaf::Text(Box::new(item.node.clone())));
    }
    let size = theme.templates.layout_size(theme.descriptions, &item.node.kind, item.node.style)?;
    Some(Leaf::Fixed(size.w as f32, size.h as f32))
}

fn build(tree: &mut TaffyTree<Leaf>, item: &Item, theme: Theme) -> Result<Built, Error> {
    let [top, right, bottom, left] = insets(&item.node, theme);
    let [pt, pr, pb, pl] = item.style.padding;
    let mut style = item.style.layout.clone();
    style.padding = taffy::geometry::Rect {
        top: LengthPercentage::length(pt + top as f32),
        right: LengthPercentage::length(pr + right as f32),
        bottom: LengthPercentage::length(pb + bottom as f32),
        left: LengthPercentage::length(pl + left as f32),
    };
    let fail = |e: taffy::TaffyError| Error::Layout(e.to_string());
    if !item.node.visible {
        style.display = taffy::style::Display::None;
    }
    if item.children.is_empty() {
        let id = match intrinsic(item, theme) {
            Some(leaf) => tree.new_leaf_with_context(style, leaf),
            None => tree.new_leaf(style),
        }
        .map_err(fail)?;
        return Ok(Built { id, inset: (left, top), children: Vec::new() });
    }
    let children = item.children.iter().map(|c| build(tree, c, theme)).collect::<Result<Vec<_>, _>>()?;
    let ids: Vec<NodeId> = children.iter().map(|c| c.id).collect();
    let id = tree.new_with_children(style, &ids).map_err(fail)?;
    Ok(Built { id, inset: (left, top), children })
}

fn write(tree: &TaffyTree<Leaf>, built: &Built, item: &Item, parent: (i32, i32)) -> Result<Node, Error> {
    let layout = tree.layout(built.id).map_err(|e| Error::Layout(e.to_string()))?;
    let mut node = item.node.clone();
    node.rect = Rect::new(
        layout.location.x.round() as i32 - parent.0,
        layout.location.y.round() as i32 - parent.1,
        layout.size.width.round() as i32,
        layout.size.height.round() as i32,
    );
    let at = &item.style.placement;
    if at.absolute {
        node.rect = Rect::new(at.left.unwrap_or(0), at.top.unwrap_or(0), at.width.unwrap_or(node.rect.w), at.height.unwrap_or(node.rect.h));
    }
    node.children = built.children.iter().zip(&item.children).map(|(b, i)| write(tree, b, i, built.inset)).collect::<Result<_, _>>()?;
    Ok(node)
}

fn definite(space: AvailableSpace) -> Option<f32> {
    match space {
        AvailableSpace::Definite(w) => Some(w),
        _ => None,
    }
}

impl Document {
    pub fn instantiate(&self, theme: Theme, measure: impl FnMut(&Node, Option<f32>) -> (f32, f32)) -> Result<Node, Error> {
        let mut root = self.layout(theme, measure)?;
        expand(&mut root, theme.descriptions, theme.templates);
        Ok(root)
    }

    pub fn layout(&self, theme: Theme, mut measure: impl FnMut(&Node, Option<f32>) -> (f32, f32)) -> Result<Node, Error> {
        let mut tree: TaffyTree<Leaf> = TaffyTree::new();
        let built = build(&mut tree, &self.root, theme)?;
        tree.compute_layout_with_measure(built.id, Size::MAX_CONTENT, |inputs, _, leaf, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| {
                    if let Size { width: Some(width), height: Some(height) } = known {
                        return Size { width, height };
                    }
                    let (w, h) = match leaf {
                        Some(Leaf::Text(node)) => measure(node, known.width.or_else(|| definite(available.width))),
                        Some(Leaf::Fixed(w, h)) => (*w, *h),
                        None => (0.0, 0.0),
                    };
                    Size { width: known.width.unwrap_or(w), height: known.height.unwrap_or(h) }
                },
            )
        })
        .map_err(|e| Error::Layout(e.to_string()))?;
        let mut root = write(&tree, &built, &self.root, (0, 0))?;
        if !self.root.style.placement.absolute {
            root.rect.x = 0;
            root.rect.y = 0;
        }
        Ok(root)
    }
}
