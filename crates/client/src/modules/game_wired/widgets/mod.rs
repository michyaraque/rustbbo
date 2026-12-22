mod number;
mod options;
mod palette;
mod source_types;
mod value_input;

use ui::layout::Node;
use ui::skin::State;

use self::palette::palette_node;
use super::controls::SliderBar;
use super::form::{AssetButton, Caption, Control, ControlId, Dropdown, Text};
use super::hit::Hit;
use super::layout::{AVATAR_VIEW, Env, Layouter, at, container, row};
use super::style as s;

pub(super) const ASSET_BUTTON: &str = "asset_button";
pub(super) const ASSET_IMAGE: &str = "asset";

const ACTIVE_LIGHTEN: f64 = 1.26;

impl<'a, E: Env> Layouter<'a, E> {
    pub(super) fn control(&mut self, id: ControlId, e: i32) -> Node {
        match self.form.control(id) {
            Some(Control::Radio(radio)) => self.radio(id, radio, e),
            Some(Control::Checks(checks)) => self.checks(id, checks, e),
            Some(Control::Variable(picker)) => {
                let mut node = picker.inline(e);
                node.name = Hit::Picker(id).name().into();
                if picker.is_input_sized() {
                    node.resize(e, self.style.text_input().rect.h);
                }
                at(node, 0, 0)
            }
            Some(Control::Value(value)) => self.value_input(id, value, e),
            Some(Control::SourceType(_)) => self.source_selector(id, Hit::Source),
            Some(Control::Input(input)) => {
                let mut anchor = self.style.text_input();
                let h = input.area.unwrap_or(anchor.rect.h);
                let e = input.width.map_or(e, |w| self.number_width(w));
                anchor.resize(e, h);
                if input.area.is_some()
                    && let Some(field) = anchor.find_mut("field")
                {
                    field.vars.insert("multiline".into(), "true".into());
                }
                let focused = self.focus == Some(id);
                let tooltip = input.tooltip.as_ref().map(|k| self.localize(&Caption::key(k.clone())));
                if let Some(field) = anchor.find_mut("field") {
                    field.name = Hit::Input(id).name().into();
                    field.caption = input.text.clone();
                    if input.max_lines > 0 {
                        field.vars.insert("max_lines".into(), input.max_lines.to_string().into());
                    }
                    if input.filter.is_some() {
                        field.vars.insert("text_filter".into(), ui::edit::TextFilter::EMOJI.into());
                    }
                    if let Some(tip) = &tooltip {
                        field.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tip.as_str().into());
                    }
                    if focused {
                        field.vars.insert("caret".into(), "true".into());
                    }
                    if input.disabled {
                        field.state = State::Disabled;
                    }
                }
                if input.warn() {
                    let limit = format!("{}/{}", input.text.chars().count(), input.max_chars);
                    if let Some(text) = anchor.find_mut("limit_text") {
                        text.caption = limit;
                    }
                    if let Some(warn) = anchor.find_mut("char_limit_warn") {
                        warn.visible = true;
                    }
                }
                if let Some(placeholder) = input.placeholder.as_ref().filter(|_| input.text.is_empty()) {
                    let field = anchor.find(&Hit::Input(id).name()).map(|f| f.rect).unwrap_or_default();
                    let caption = self.localize(&Caption::Key(placeholder.clone()));
                    let mode = if input.area.is_some() {
                        Text::multiline(Caption::Raw(String::new()))
                    } else {
                        Text::overflow(Caption::Raw(String::new()))
                    };
                    let mut hint = self.text(&mode, &caption, field.w);
                    hint.blend = 0.5;
                    anchor.children.push(at(hint, field.x, field.y));
                }
                if input.disabled {
                    anchor.blend = 0.5;
                }
                container(e, h, vec![at(anchor, 0, 0)])
            }
            Some(Control::Dropdown(dropdown)) => self.dropdown(id, dropdown, e),
            Some(Control::Number(n)) => {
                let n = n.clone();
                let width = if n.width < 0 { e - self.number_width(0) } else { n.width };
                self.number_field(id, &n, width)
            }
            Some(Control::Button(caption)) => {
                let caption = self.localize(caption);
                let mut b = self.style.button();
                b.name = Hit::Button(id).name().into();
                b.set_caption(&caption);
                b.width_limits = (e, e);
                let h = b.rect.h;
                b.resize(e, h);
                self.env.fit(&mut b);
                at(b, 0, 0)
            }
            Some(Control::Container(child)) => {
                let (left, top) = (self.style.m.container_button_padding_left, self.style.m.container_button_padding_top);
                let mut child = at(self.block(child, e - 2 * left), left, top);
                child.tags.push("#icon".into());
                let mut b = self.style.element("container_button");
                b.name = Hit::Button(id).name().into();
                b.resize(e, child.rect.h + 2 * top);
                b.children.push(child);
                at(b, 0, 0)
            }
            Some(Control::Source(source)) => self.source_block(id, source, e),
            Some(Control::Asset(button)) => self.asset_button(id, *button),
            Some(Control::FxPreview(preview)) => self.fx_preview(id, preview, e),
            Some(Control::Label(text)) => {
                let caption = self.localize(&text.caption);
                self.text(text, &caption, e)
            }
            Some(Control::Picture(asset)) => self.image(asset),
            Some(Control::Toggle(button)) => self.toggle_asset(id, *button),
            Some(Control::Floor(drawing)) => self.floor(id, drawing, e),
            Some(Control::Link(_)) => {
                let textual = self.link(id);
                let x = ((e - textual.rect.w) as f32 / 2.0).max(0.0) as i32;
                let h = textual.rect.h;
                container(e, h, vec![at(textual, x, 0)])
            }
            Some(Control::Expand(_)) => Node::default(),
            Some(Control::Avatar(_)) => {
                let mut node = self.env.view(AVATAR_VIEW).unwrap_or_default();
                if let Some(widget) = node.find_mut("avatar_image") {
                    widget.kind = "bitmap".into();
                    widget.name = id.avatar_slot().into();
                }
                at(node, 0, 0)
            }
            Some(Control::Palette(palette)) => palette_node(id, palette),
            Some(Control::Slider(slider)) => self.slider_bar(id, slider.bar, e),
            Some(Control::Delay(delay)) => {
                let bar = *delay.active();
                let node = self.slider_bar(id, bar, e);
                let h = node.rect.h;
                container(e, h, vec![node])
            }
            Some(Control::Hierarchy(h)) => {
                let mut node = self.style.hierarchy();
                node.children.retain(|c| &*c.name != "popup");
                let h_ = node.rect.h;
                node.resize(e, h_);
                if let Some(label) = node.find_mut("selection_label") {
                    label.caption = self.localize(&h.caption());
                }
                if let Some(selector) = node.find_mut("selector") {
                    selector.name = Hit::Dropdown(id).name().into();
                }
                if h.disabled {
                    crate::windows::disable_choices(&mut node, true);
                }
                at(node, 0, 0)
            }
            Some(Control::Embed(node)) => {
                let mut node = node.as_ref().clone();
                node.rect.x = ((e - node.rect.w) / 2).max(0);
                node.rect.y = 0;
                let h = node.rect.h;
                let mut wrapper = container(e, h, vec![node]);
                wrapper.name = Hit::Embed(id).name().into();
                wrapper
            }
            Some(Control::PackIcon(pack)) => super::trax::pack_icon(id, *pack),
            Some(Control::Samples(pad)) => self.sample_pad(id, *pad, e),
            Some(Control::Packs(grid)) => self.pack_grid(id, grid, e),
            Some(Control::MessageToolbar(toolbar)) => self.message_toolbar(id, toolbar, e),
            Some(Control::MessagePreview(bubble)) => self.message_preview(id, *bubble, e),
            Some(Control::Rule(rule)) => self.trade_rule(id, rule, e),
            Some(Control::ItemIcon) => self.item_icon(id),
            Some(Control::Anchor) | None => Node::default(),
        }
    }

    pub(super) fn asset_button(&mut self, id: ControlId, button: AssetButton) -> Node {
        let mut node = self.style.element(ASSET_BUTTON);
        node.name = Hit::Button(id).name().into();
        let tooltip = self.localize(&Caption::key(button.tooltip));
        node.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tooltip.into());
        let asset = s::asset_full_name(self.style.kind, button.asset, |n| self.env.has_asset(n));
        if let Some(image) = node.find_mut(ASSET_IMAGE) {
            image.vars.insert("asset_uri".into(), asset.into());
        }
        at(node, 0, 0)
    }

    pub(super) fn link(&mut self, id: ControlId) -> Node {
        let Some(Control::Link(caption)) = self.form.control(id) else { return Node::default() };
        let caption = self.localize(caption);
        let link = Text { underline: true, ..Text::stretch(Caption::Raw(String::new())) };
        let text = self.text(&link, &caption, 0);
        let mut textual = container(text.rect.w, text.rect.h, vec![text]);
        textual.name = Hit::Button(id).name().into();
        textual.kind = "region".into();
        textual.params |= ui::param::INPUT_PROCESSOR;
        textual
    }

    fn dropdown(&mut self, id: ControlId, dropdown: &Dropdown, e: i32) -> Node {
        let mut node = self.style.dropdown();
        node.name = Hit::Dropdown(id).name().into();
        let h = node.rect.h;
        let width = self.dropdown_width(&dropdown.width).unwrap_or(e);
        node.resize(width, h);
        let items = dropdown.items().iter().map(|c| self.localize(c)).collect();
        ui::dropmenu::populate(&mut node, items);
        if let Some(index) = dropdown.index() {
            ui::dropmenu::select(&mut node, index);
        }
        let mut arranged = ui::window::Window::new(node);
        arranged.arrange();
        let mut node = arranged.root.into_node();
        if dropdown.disabled {
            crate::windows::disable_choices(&mut node, true);
        }
        at(node, 0, 0)
    }

    fn slider_bar(&mut self, id: ControlId, bar: SliderBar, e: i32) -> Node {
        let inner = e - self.style.m.lr_container_margin * 2;
        let mut left = self.style.icon_button("left");
        left.name = Hit::Left(id).name().into();
        let mut right = self.style.icon_button("right");
        right.name = Hit::Right(id).name().into();
        let width = inner - 2 * self.style.m.lr_container_spacing - left.rect.w - right.rect.w;
        let mut slider = self.style.slider();
        let sh = slider.rect.h;
        slider.resize(width.max(0), sh);
        let area_w = slider.find("slider_movement_area").map_or(width, |a| a.rect.w);
        if let Some(knob) = slider.find_mut("slider_button") {
            knob.name = Hit::Knob(id).name().into();
            knob.rect.x = bar.position(area_w - knob.rect.w);
        }
        let d = left.rect.h.max(slider.rect.h).max(right.rect.h);
        let mut items = vec![left, slider, right];
        row(&mut items, self.style.m.lr_container_spacing);
        for item in &mut items {
            item.rect.y = (d as f32 / 2.0 - item.rect.h as f32 / 2.0) as i32;
        }
        let list = at(container(inner, d, items), self.style.m.lr_container_margin, self.style.m.lr_container_top_bottom_padding);
        container(e, d + 2 * self.style.m.lr_container_top_bottom_padding, vec![list])
    }
}
