use ui::layout::Node;
use ui::param::PARENT_CONTEXT;

use super::rules::{MAX_NODES, RuleEditor, RulePart};
use crate::modules::game_wired::form::{Block, ControlId};
use crate::modules::game_wired::hit::Hit;
use crate::modules::game_wired::layout::{Env, Layouter, at, container};
use crate::modules::game_wired::rewards::nodes::{ADD_MORE, GRID, GRID_SPACING, RULE, TEMPLATE, entry};

const VERTICAL_RULER: &str = "ruler_view_vertical";
const PREVIEWER: &str = "product_icon_previewer";
const FLOATING_HEIGHT: i32 = 1;

fn rename(node: &mut Node, from: &str, hit: Hit, visible: bool) {
    if let Some(n) = node.find_mut(from) {
        n.name = hit.name().into();
        n.visible = visible;
    }
}

impl<E: Env> Layouter<'_, E> {
    pub(in crate::modules::game_wired) fn columns(&mut self, sections: &[Block], e: i32) -> Node {
        let count = sections.len() as i32;
        let ruler = self.style.element(VERTICAL_RULER);
        let free = e - (count - 1).max(0) * ruler.rect.w;
        let each = free / count.max(1);
        let mut nodes: Vec<Node> = Vec::with_capacity(sections.len() * 2);
        let (mut x, mut height) = (0, 0);
        for (i, section) in sections.iter().enumerate() {
            if i > 0 {
                nodes.push(at(ruler.clone(), x, 0));
                x += ruler.rect.w;
            }
            let last = i + 1 == sections.len();
            let node = at(self.block(section, if last { e - x } else { each }), x, 0);
            (x, height) = (x + node.rect.w, height.max(node.rect.h));
            nodes.push(node);
        }
        let ruler_height = height + self.style.m.section_spacing;
        for node in nodes.iter_mut().skip(1).step_by(2) {
            node.resize(node.rect.w, ruler_height);
        }
        container(e, height, nodes)
    }

    pub(in crate::modules::game_wired) fn trade_rule(&mut self, id: ControlId, rule: &RuleEditor, e: i32) -> Node {
        let part = |part: RulePart| Hit::Rule(id, part.code());
        let mut node = self.style.element(RULE);
        node.name = part(RulePart::Body).name().into();
        node.resize(e, node.rect.h);
        let title = self.localize(&rule.title);
        if let Some(text) = node.find_mut("title") {
            text.set_caption(&title);
        }
        rename(&mut node, "close_rule_region", part(RulePart::Close), rule.shows_close());
        let Some(grid) = node.find_mut(GRID) else { return at(node, 0, 0) };
        let template = grid.children.iter().find(|c| &*c.name == TEMPLATE).cloned().unwrap_or_default();
        let mut more = grid.children.iter().find(|c| &*c.name == ADD_MORE).cloned().unwrap_or_default();
        let step = template.rect.w + GRID_SPACING;
        grid.children.clear();
        for (i, n) in rule.nodes.iter().enumerate() {
            let names = (part(RulePart::Node(i)).name(), Hit::item_icon(id, i));
            let (mut cell, _) = entry(&template, names, &n.node, &mut |text| self.env.fit(text));
            rename(&mut cell, "close_region", part(RulePart::RemoveNode(i)), rule.shows_remove(i));
            grid.children.push(at(cell, i as i32 * step, 0));
        }
        if rule.nodes.len() < MAX_NODES {
            rename(&mut more, "add_more", part(RulePart::Add), true);
            grid.children.push(at(more, rule.nodes.len() as i32 * step, 0));
        }
        at(node, 0, 0)
    }

    pub(in crate::modules::game_wired) fn item_icon(&mut self, id: ControlId) -> Node {
        let mut node = self.style.element(PREVIEWER);
        if let Some(icon) = node.find_mut("icon_preview") {
            icon.kind = "bitmap".into();
            icon.name = Hit::item_icon(id, 0).into();
        }
        at(node, 0, 0)
    }

    pub(in crate::modules::game_wired) fn floating_icon(&mut self, id: ControlId) -> Node {
        let mut icon = self.item_icon(id);
        icon.params &= !PARENT_CONTEXT;
        container(icon.rect.w, FLOATING_HEIGHT, vec![icon])
    }
}
