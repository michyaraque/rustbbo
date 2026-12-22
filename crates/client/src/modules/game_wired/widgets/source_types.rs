use ui::layout::Node;
use ui::skin::State;

use super::super::form::{Caption, ControlId};
use super::super::hit::Hit;
use super::super::layout::{Env, Layouter, container, row};
use super::super::sources::{self, SourceTypes};
use super::ACTIVE_LIGHTEN;

const WHITE: u32 = 0xFFFFFF;
const HOVER_LIGHTEN: f64 = 1.55;

fn multiply(a: u32, b: u32) -> u32 {
    let ch = |s: u32| (((a >> s) & 255) * ((b >> s) & 255) / 255) << s;
    ch(16) | ch(8) | ch(0)
}

impl<'a, E: Env> Layouter<'a, E> {
    pub(in crate::modules::game_wired) fn source_selector(&mut self, id: ControlId, hit: fn(ControlId, i32) -> Hit) -> Node {
        let Some(types) = self.form.source_types(id) else { return Node::default() };
        self.source_types(id, types, hit)
    }

    pub(super) fn source_types(&mut self, id: ControlId, types: &SourceTypes, hit: fn(ControlId, i32) -> Hit) -> Node {
        let template = self.style.element("sourcetype_selector_view");
        let part = |i: usize| template.children.get(i).cloned().unwrap_or_default();
        let (first, splitter, middle, last) = (part(0), part(1), part(2), part(4));
        let base = splitter.children.first().and_then(|c| c.color).unwrap_or(0) & 0xFFFFFF;
        let count = types.options.len();
        let mut colors = Vec::with_capacity(count);
        let mut items = Vec::with_capacity(count * 2);
        for (i, &option) in types.options.iter().enumerate() {
            let mut node = if i == 0 {
                first.clone()
            } else if i + 1 == count {
                last.clone()
            } else {
                middle.clone()
            };
            let active = option == types.selected;
            let hovered = types.hovered == Some(option);
            let name = sources::type_name(option);
            node.name = hit(id, option).name().into();
            node.state = if active {
                State::Pressed
            } else if hovered {
                State::Hovering
            } else {
                State::Default
            };
            node.tags.push(ui::window::KEEP_STATE.into());
            let color = match (active, hovered) {
                (false, false) => WHITE,
                (true, _) => room::color::lighten(sources::color(option), ACTIVE_LIGHTEN),
                (false, true) => room::color::lighten(sources::color(option), HOVER_LIGHTEN),
            };
            node.color = Some(color);
            colors.push((active, hovered, color));
            let tip = self.localize(&Caption::key(format!("wiredfurni.params.sourcetype.{name}")));
            node.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tip.into());
            let asset = format!("wired_styles_illumina_icon_source_{name}");
            let (iw, ih) = self.env.image_size(&asset).unwrap_or((0, 0));
            let h = node.rect.h;
            if let Some(image) = node.children.iter_mut().find(|c| &*c.name == "type_image") {
                image.vars.insert("asset_uri".into(), asset.into());
                image.rect.w = iw;
                image.rect.h = ih;
                image.rect.y = ((h + 1) as f64 / 2.0 - (ih + 1) as f64 / 2.0) as i32;
            }
            items.push(node);
            if i + 1 < count {
                items.push(splitter.clone());
            }
        }
        for (i, item) in items.iter_mut().enumerate().filter(|(i, _)| i % 2 == 1) {
            let (prev, next) = (colors[i / 2], colors[i / 2 + 1]);
            let s = if prev.0 || (!next.0 && prev.1) {
                prev.2
            } else if next.0 || next.1 {
                next.2
            } else {
                WHITE
            };
            if let Some(line) = item.children.first_mut() {
                line.color = Some(multiply(base, s));
            }
        }
        let width = row(&mut items, 0);
        let h = items.iter().map(|n| n.rect.h).max().unwrap_or(0);
        let mut node = container(width, h, items);
        if types.disabled {
            crate::windows::disable_choices(&mut node, true);
        }
        node
    }
}
