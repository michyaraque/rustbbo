use ui::layout::Node;

use super::{ILLUMINA_STYLE, INPUT, VariablePicker};

impl VariablePicker {
    pub(super) fn fill_input(&self, region: &mut Node, focused: bool) {
        if let Some(input) = region.find_mut(INPUT) {
            input.caption = self.text.clone();
            if focused {
                input.vars.insert("caret".into(), "true".into());
            }
        }
        if let Some(p) = region.find_mut("input_placeholder_text") {
            p.visible = self.text.is_empty();
        }
    }

    pub fn inline(&self, width: i32) -> Node {
        let Some(t) = self.templates.as_ref() else { return Node::default() };
        let mut node = t.inline.clone();
        let h = node.rect.h;
        node.resize(width, h);
        if let Some(c) = node.find_mut("collapsed_view") {
            c.visible = !self.expanded;
            if self.illumina {
                c.style = ILLUMINA_STYLE;
            }
        }
        if self.expanded {
            node.take("input_field_region");
        } else if let Some(region) = node.find_mut("input_field_region") {
            self.fill_input(region, false);
        }
        node
    }
}
