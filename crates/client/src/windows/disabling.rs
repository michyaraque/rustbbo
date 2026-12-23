use ui::layout::Node;

const DISABLED_BLEND: f32 = 0.5;

const ENABLEABLE: [&str; 9] = [
    "button",
    "button_thick",
    "button_group_left",
    "button_group_center",
    "button_group_right",
    "dropmenu_item",
    "droplist_item",
    "selectable_button",
    "tooltip",
];

const CONTAINERS: [&str; 11] = [
    "container",
    "border",
    "background",
    "frame",
    "header",
    "region",
    "boxsizer",
    "shape",
    "activator",
    "tab_container_button",
    "container_button",
];

const SELECTORS: [&str; 2] = ["selector", "selector_list"];

fn blend_tag(node: &mut Node) -> f32 {
    if let Some(b) = node.tags.iter().find_map(|t| t.strip_prefix("BLEND=").and_then(|v| v.parse().ok())) {
        return b;
    }
    let blend = node.blend;
    node.tags.push(format!("BLEND={blend}").into());
    blend
}

const CHOSEN: &str = "CHOSEN";
const CHOICES: [&str; 2] = ["checkbox", "radiobutton"];

fn mark_chosen(node: &mut Node) {
    if node.state == ui::skin::State::Selected && CHOICES.contains(&&*node.kind) {
        node.tags.push(CHOSEN.into());
    }
    node.children.iter_mut().for_each(mark_chosen);
}

fn restore_chosen(node: &mut Node) {
    if node.has_tag(CHOSEN) {
        node.tags.retain(|t| &**t != CHOSEN);
        node.state = ui::skin::State::Selected;
    }
    node.children.iter_mut().for_each(restore_chosen);
}

pub fn disable_choices(node: &mut Node, disabled: bool) {
    mark_chosen(node);
    disable_section(node, disabled);
    restore_chosen(node);
}

pub fn disable_section(node: &mut Node, disabled: bool) {
    disable_with(node, disabled, DISABLED_BLEND);
}

pub fn disable_section_by(node: &mut Node, disabled: bool, factor: f32) {
    disable_with(node, disabled, factor);
}

fn disable_with(node: &mut Node, disabled: bool, factor: f32) {
    if node.has_tag("DO_NOT_DISABLE") {
        return;
    }
    let base = blend_tag(node);
    let blend = if disabled && node.has_tag("INVIS_ON_DISABLE") {
        0.0
    } else if disabled {
        base * factor
    } else {
        base
    };
    let icon = node.has_tag("#icon");
    let own_context = node.params & ui::param::PARENT_CONTEXT == 0;
    let kind = &*node.kind;
    if !ENABLEABLE.contains(&kind) {
        let list = kind.starts_with("itemlist") || kind.starts_with("itemgrid");
        if CONTAINERS.contains(&kind) || list || SELECTORS.contains(&kind) {
            let child_factor = if own_context { 1.0 } else { factor };
            for c in &mut node.children {
                disable_with(c, disabled, child_factor);
            }
            if matches!(kind, "border" | "background") || own_context {
                node.blend = blend;
            }
        } else if !icon {
            node.blend = blend;
        }
    }
    if disabled {
        node.state = ui::skin::State::Disabled;
    } else if node.state == ui::skin::State::Disabled {
        node.state = ui::skin::State::Default;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_what_was_enabled_keeps_what_is_ticked() {
        let mut section = Node {
            children: vec![Node { kind: "checkbox".into(), state: ui::skin::State::Selected, ..Node::default() }],
            ..Node::default()
        };
        disable_section(&mut section, false);
        assert_eq!(section.children[0].state, ui::skin::State::Selected);
        disable_section(&mut section, true);
        disable_section(&mut section, false);
        assert_eq!(section.children[0].state, ui::skin::State::Default);
    }

    #[test]
    fn disabled_choices_still_show_what_was_chosen() {
        let checkbox = |state| Node { kind: "checkbox".into(), state, ..Node::default() };
        let mut list = Node { children: vec![checkbox(ui::skin::State::Selected), checkbox(ui::skin::State::Default)], ..Node::default() };
        disable_choices(&mut list, true);
        assert_eq!(list.children[0].state, ui::skin::State::Selected);
        assert_eq!(list.children[1].state, ui::skin::State::Disabled);
        assert!(list.children.iter().all(|c| c.blend == 1.0 && c.tags.iter().all(|t| &**t != CHOSEN)));
    }
}
