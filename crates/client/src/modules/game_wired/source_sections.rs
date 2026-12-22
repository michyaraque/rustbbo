use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::param::INPUT_PROCESSOR;
use ui::skin::State;

use super::form::{Advanced, Block, Caption, ControlId, Text, TextMode};
use super::hit::Hit;
use super::input_sources::{PickSlot, SourceControl, SourceView};
use super::layout::{Env, Layouter, at, container, row, stack};
use super::style::asset_full_name;

const EXPAND: &str = "sources.expand";
const COLLAPSE: &str = "sources.collapse";
const PICK_TOOLTIP: &str = "furni_picking.tooltip";
const PICK_SELECTED_LIGHTEN: f64 = 1.38;
const PICK_HOVERED_LIGHTEN: f64 = 1.6;
const WHITE: u32 = 0xFF_FFFF;
const VOLTER_INACTIVE: u32 = 2_236_962;

struct PickColors {
    clicked: u32,
    volter_hovered: u32,
}

fn pick_colors(slot: PickSlot) -> PickColors {
    match slot {
        PickSlot::First => PickColors { clicked: 6_975_025, volter_hovered: 5_527_335 },
        PickSlot::Second => PickColors { clicked: 4_409_728, volter_hovered: 3_356_769 },
    }
}

impl<E: Env> Layouter<'_, E> {
    pub(super) fn advanced(&mut self, advanced: &Advanced, e: i32) -> Node {
        let m = self.style.m;
        let expanded = self.form.expanded(advanced.expand);
        let mut items = Vec::with_capacity(2);
        if !advanced.always {
            items.push(self.advanced_toggle(advanced.expand, if expanded { COLLAPSE } else { EXPAND }, e));
        }
        if expanded {
            let mut sections: Vec<Node> = advanced.items.iter().map(|b| self.block(b, e)).collect();
            let height = stack(&mut sections, m.section_spacing);
            let mut list = container(e, height, sections);
            list.background = true;
            list.color = Some(m.advanced_background_color);
            items.push(list);
        }
        let height = stack(&mut items, m.section_spacing);
        container(e, height, items)
    }

    fn advanced_toggle(&mut self, id: ControlId, key: &str, e: i32) -> Node {
        let caption = self.localize(&Caption::params(key));
        let link = Text { mode: TextMode::Stretch, underline: true, ..Text::multiline(Caption::Raw(String::new())) };
        let text = self.text(&link, &caption, 0);
        let (w, h) = (text.rect.w, text.rect.h);
        let mut button = container(w, h, vec![text]);
        button.name = Hit::Expand(id).name().into();
        button.kind = "region".into();
        button.params |= INPUT_PROCESSOR;
        container(e, h, vec![at(button, ((e - w) as f32 / 2.0).max(0.0) as i32, 0)])
    }

    pub(super) fn spacer_after(&self, block: &Block, w: i32) -> Node {
        let m = self.style.m;
        let mut spacer = container(w, m.section_spacing, Vec::new());
        if let Block::Advanced(advanced) = block {
            spacer.background = true;
            spacer.color = Some(if self.form.expanded(advanced.expand) { m.advanced_background_color } else { m.background_color });
        }
        spacer
    }

    pub(super) fn source_block(&mut self, id: ControlId, source: &SourceControl, e: i32) -> Node {
        let Some(view) = source.source.view.as_ref() else { return container(e, 0, Vec::new()) };
        let mut node = self.source_control(id, view, e);
        if source.disabled {
            crate::windows::disable_choices(&mut node, true);
        }
        node
    }

    pub(super) fn source_picks(&mut self, id: ControlId) -> Node {
        let Some(source) = self.form.source(id) else { return Node::default() };
        let Some(view) = source.source.view.as_ref() else { return Node::default() };
        let mut buttons = self.pick_buttons(id, view);
        let height = buttons.iter().map(|b| b.rect.y + b.rect.h).max().unwrap_or(0);
        let width = row(&mut buttons, self.style.m.generic_horizontal_spacing);
        let mut node = container(width, height, buttons);
        node.visible = width > 0;
        if source.disabled {
            crate::windows::disable_choices(&mut node, true);
        }
        node
    }

    pub(super) fn pick_buttons(&mut self, id: ControlId, view: &SourceView) -> Vec<Node> {
        if !view.dual {
            return Vec::new();
        }
        let slot = view.pick.unwrap_or_default();
        let mut button = self.pick_button(id, slot);
        button.visible = view.pick.is_some();
        vec![button]
    }

    fn pick_button(&mut self, id: ControlId, slot: PickSlot) -> Node {
        let volter = self.style.m.volter;
        let selected = self.form.picks.active == slot;
        let hovered = self.form.picks.hovered == Some(id);
        let colors = pick_colors(slot);
        let color = match (volter, selected, hovered) {
            (true, _, true) => colors.volter_hovered,
            (true, true, false) => colors.clicked,
            (true, false, false) => VOLTER_INACTIVE,
            (false, true, _) => room::color::lighten(colors.clicked, PICK_SELECTED_LIGHTEN),
            (false, false, true) => room::color::lighten(colors.clicked, PICK_HOVERED_LIGHTEN),
            (false, false, false) => WHITE,
        };
        let tooltip = self.localize(&Caption::params(PICK_TOOLTIP));
        let asset = asset_full_name(self.style.kind, slot.asset(), |n| self.env.has_asset(n));
        let mut button = self.style.mini_button();
        if volter {
            for margin in ["margin_item_color_left", "margin_item_color_right"] {
                if let Some(node) = button.find_mut(margin) {
                    node.color = Some(color);
                }
            }
        }
        if let Some(icon) = button.find_mut("mini_button_icon") {
            icon.vars.insert("asset_uri".into(), asset.into());
        }
        if let Some(click) = button.find_mut("mini_button_click") {
            click.name = Hit::Picks(id).name().into();
            click.color = Some(color);
            click.vars.insert(TOOL_TIP_CAPTION.into(), tooltip.into());
            if !volter {
                click.state = if selected {
                    State::Pressed
                } else if hovered {
                    State::Hovering
                } else {
                    State::Default
                };
                click.tags.push(ui::window::KEEP_STATE.into());
            }
        }
        let y = button.rect.y;
        at(button, 0, y)
    }

    pub(super) fn source_control(&mut self, id: ControlId, view: &SourceView, e: i32) -> Node {
        let m = self.style.m;
        let height = m.input_source_min_height;
        let inner = e - 2 * m.lr_container_margin;
        let mut left = self.style.icon_button("left");
        left.name = Hit::Left(id).name().into();
        let mut right = self.style.icon_button("right");
        right.name = Hit::Right(id).name().into();
        let width = (inner - left.rect.w - right.rect.w - 2 * m.lr_container_spacing).max(0);
        let caption = self.localize(&view.caption);
        let mut text = self.text(&Text::multiline(Caption::Raw(String::new())), &caption, width);
        text.vars.insert("auto_size".into(), "center".into());
        text.rect.y = (height - text.rect.h) / 2;
        for button in [&mut left, &mut right] {
            button.rect.y = (height - button.rect.h) / 2;
            if view.fixed {
                crate::windows::disable_choices(button, true);
            }
        }
        let mut items = vec![left, container(width, height, vec![text]), right];
        row(&mut items, m.lr_container_spacing);
        let list = at(container(inner, height, items), m.lr_container_margin, m.lr_container_top_bottom_padding);
        container(e, height + 2 * m.lr_container_top_bottom_padding, vec![list])
    }
}
