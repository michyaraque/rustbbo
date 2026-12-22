use ui::layout::Node;
use ui::skin::{Rect, State};

use super::controls::{Invalid, NumberInput, SliderBar};
use super::form::{AssetButton, Block, Caption, Checks, Control, ControlId, Dropdown, Radio, Text};
use super::hit::Hit;
use super::input_sources::SourceView;
use super::layout::{AVATAR_VIEW, Env, Layouter, at, container, row, stack};
use super::layout::IconGlow;
use super::palette::{BORDER, CELL_SIZE, Palette, SELECTED_BORDER, SELECTED_INNER};
use super::sources::{self, SourceTypes};
use super::style as s;
use super::value::ValueOrVariable;

pub(super) const ASSET_BUTTON: &str = "asset_button";
pub(super) const ASSET_IMAGE: &str = "asset";

const NUMBER_WIDTH: i32 = 40;
const WHITE: u32 = 0xFFFFFF;
const ACTIVE_LIGHTEN: f64 = 1.26;
const HOVER_LIGHTEN: f64 = 1.55;

fn multiply(a: u32, b: u32) -> u32 {
    let ch = |s: u32| (((a >> s) & 255) * ((b >> s) & 255) / 255) << s;
    ch(16) | ch(8) | ch(0)
}
const VALUE_ICON_WIDTH: i32 = 19;
const VALUE_ICONS_WIDTH: i32 = 40;
const VARIABLE_ICON: &str = "icon_variable_reference_png";
const SOURCE_TITLE: &str = "wiredfurni.params.sources.merged.title.variables";
const TARGET_TITLE: &str = "wiredfurni.params.variables.reference_value.target";
const SAME_HOLDER_KEY: &str = "wiredfurni.params.variables.reference_value.same_holder";
pub const SAME_HOLDER: i32 = 0;
const VARIABLE_ICON_TOOLTIP: &str = "wiredfurni.params.variables.reference_value.popup";

#[derive(Clone, Copy)]
struct OptionStyle {
    y_offset: i32,
    spacing: i32,
}

impl<'a, E: Env> Layouter<'a, E> {
    fn radio_option(&self) -> OptionStyle {
        OptionStyle { y_offset: self.style.m.radio_button_y_offset, spacing: self.style.m.radio_button_spacing }
    }

    fn checkbox_option(&self) -> OptionStyle {
        OptionStyle { y_offset: self.style.m.checkbox_y_offset, spacing: self.style.m.checkbox_spacing }
    }

    pub(super) fn number_width(&self, width: i32) -> i32 {
        let anchor = self.style.text_input();
        width + anchor.rect.w - anchor.find("field").map_or(0, |f| f.rect.w)
    }

    pub(super) fn number(&mut self, id: ControlId, n: &NumberInput) -> Node {
        self.number_field(id, n, NUMBER_WIDTH.max(n.width))
    }

    fn number_field(&mut self, id: ControlId, n: &NumberInput, width: i32) -> Node {
        let mut anchor = self.style.text_input();
        let margin = anchor.rect.w - anchor.find("field").map_or(0, |f| f.rect.w);
        let h = anchor.rect.h;
        anchor.resize(width + margin, h);
        let focused = self.focus == Some(id);
        let tooltip = n.tooltip.as_ref().map(|k| self.localize(&Caption::key(k.clone())));
        if let Some(field) = anchor.find_mut("field") {
            field.name = Hit::Number(id).name().into();
            field.caption = n.text.clone();
            if let Some(tip) = &tooltip {
                field.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tip.as_str().into());
            }
            if focused {
                field.vars.insert("caret".into(), "true".into());
            }
        }
        if let Some(invalid) = &n.invalid {
            let message = self.invalid_message(invalid);
            self.show_error(&mut anchor, message);
        }
        at(anchor, 0, 0)
    }

    fn show_error(&mut self, anchor: &mut Node, message: String) {
        anchor.color = Some(self.style.m.invalid_input_background_color);
        if let Some(text) = anchor.find_mut("error_text") {
            text.caption = message;
        }
        if let Some(warning) = anchor.find_mut("warning_display") {
            warning.visible = true;
            let (x, y) = (warning.rect.x, warning.rect.y);
            self.env.fit(warning);
            warning.rect.x = x;
            warning.rect.y = y;
        }
    }

    fn invalid_message(&self, invalid: &Invalid) -> String {
        let get = |key: &str, fallback: &str| self.env.text(key).unwrap_or_else(|| fallback.to_string());
        match invalid {
            Invalid::Number => get("wiredfurni.params.number_input.invalid", "Number is invalid"),
            Invalid::Range { min: Some(min), max: Some(max) } => {
                get("wiredfurni.params.number_input.between", "Number needs to be between %min% and %max%")
                    .replace("%min%", min)
                    .replace("%max%", max)
            }
            Invalid::Range { min: Some(min), max: None } => {
                get("wiredfurni.params.number_input.min", "Number needs to be %min% or higher").replace("%min%", min)
            }
            Invalid::Range { min: None, max: Some(max) } => {
                get("wiredfurni.params.number_input.max", "Number needs to be %max% or lower").replace("%max%", max)
            }
            Invalid::Range { min: None, max: None } => get("wiredfurni.params.number_input.invalid", "Number is invalid"),
        }
    }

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
                    let mode = if input.area.is_some() { Text::multiline(Caption::Raw(String::new())) } else { Text::overflow(Caption::Raw(String::new())) };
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

    fn checks(&mut self, id: ControlId, checks: &'a Checks, e: i32) -> Node {
        let count = checks.options.len();
        let columns = checks.columns.max(1);
        let spacing = self.style.m.generic_horizontal_spacing;
        let e = if columns > 1 { (e - (columns as i32 - 1) * spacing) / columns as i32 } else { e };
        let mut boxes: Vec<Node> = Vec::with_capacity(count);
        for (i, (option, caption)) in checks.options.iter().enumerate() {
            let mut checkbox = self.style.checkbox();
            checkbox.name = Hit::Check(id, *option).name().into();
            if checks.selected[i] {
                checkbox.state = State::Selected;
            }
            let caption = self.localize(caption);
            let icon = checks.icons[i].as_deref().map(|name| self.icon(name));
            let beside = checks.beside[i].as_ref().map(|b| (b, checks.selected[i]));
            let mut rows = vec![self.option_line_beside(checkbox, icon, &caption, &self.checkbox_option(), e, beside)];
            if let Some(block) = checks.under[i].as_ref() {
                let mut under = at(self.block(block, e - self.style.m.option_extra_under_left_margin), self.style.m.option_extra_under_left_margin, 0);
                if !checks.selected[i] {
                    crate::windows::disable_choices(&mut under, true);
                }
                rows.push(under);
            }
            let mut node = self.option_box(rows, e, i + 1 == count);
            if checks.disabled[i] {
                crate::windows::disable_choices(&mut node, true);
            }
            boxes.push(node);
        }
        if columns == 1 {
            let h = stack(&mut boxes, 0);
            return container(e, h, boxes);
        }
        let width = e * columns as i32 + (columns as i32 - 1) * spacing;
        let mut lines: Vec<Node> = Vec::new();
        let mut cells = boxes.into_iter().peekable();
        while cells.peek().is_some() {
            let mut line: Vec<Node> = cells.by_ref().take(columns).collect();
            let h = line.iter().map(|c| c.rect.h).max().unwrap_or(0);
            row(&mut line, spacing);
            lines.push(container(width, h, line));
        }
        let h = stack(&mut lines, 0);
        container(width, h, lines)
    }

    pub(super) fn source_selector(&mut self, id: ControlId, hit: fn(ControlId, i32) -> Hit) -> Node {
        let Some(types) = self.form.source_types(id) else { return Node::default() };
        self.source_types(id, types, hit)
    }

    fn source_types(&mut self, id: ControlId, types: &SourceTypes, hit: fn(ControlId, i32) -> Hit) -> Node {
        let template = self.style.element("sourcetype_selector_view");
        let part = |i: usize| template.children.get(i).cloned().unwrap_or_default();
        let (first, splitter, middle, last) = (part(0), part(1), part(2), part(4));
        let base = splitter.children.first().and_then(|c| c.color).unwrap_or(0) & 0xFFFFFF;
        let count = types.options.len();
        let mut colors = Vec::with_capacity(count);
        let mut items = Vec::with_capacity(count * 2);
        for (i, &option) in types.options.iter().enumerate() {
            let mut node = if i == 0 { first.clone() } else if i + 1 == count { last.clone() } else { middle.clone() };
            let active = option == types.selected;
            let hovered = types.hovered == Some(option);
            let name = sources::type_name(option);
            node.name = hit(id, option).name().into();
            node.state = if active { State::Pressed } else if hovered { State::Hovering } else { State::Default };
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

    fn value_input(&mut self, id: ControlId, value: &ValueOrVariable, e: i32) -> Node {
        let mut anchor = self.style.text_input();
        let margin = anchor.rect.w - anchor.find("field").map_or(0, |f| f.rect.w);
        let h = anchor.rect.h;
        anchor.resize(e, h);
        anchor.name = Hit::anchor(id).into();
        let focused = self.focus == Some(id);
        if let Some(field) = anchor.find_mut("field") {
            field.name = Hit::Value(id).name().into();
            field.caption = value.text().to_string();
            field.rect.w = (e - margin - VALUE_ICON_WIDTH).max(0);
            if focused {
                field.vars.insert("caret".into(), "true".into());
            }
        }
        let mut icons = self.style.value_icons();
        icons.rect.x = e - VALUE_ICONS_WIDTH;
        icons.rect.y = 0;
        icons.rect.h = h;
        let indicator = value.target_indicator();
        if indicator.is_some()
            && let Some(field) = anchor.find_mut(&Hit::Value(id).name())
        {
            field.rect.w = (e - margin - VALUE_ICONS_WIDTH).max(0);
        }
        let target_tip = indicator.map(|t| self.localize(&Caption::key(format!("wiredfurni.params.sourcetype.{}", sources::type_name(t)))));
        let target_asset = indicator.map(|t| format!("icon_source_{}_png", sources::type_name(t)));
        let (tw, th) = target_asset.as_deref().and_then(|a| self.env.image_size(a)).unwrap_or((0, 0));
        if let Some(target) = icons.find_mut("target_type_region") {
            target.visible = indicator.is_some();
            target.rect.h = h;
            let rw = target.rect.w;
            if let Some(tip) = target_tip {
                target.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tip.into());
            }
            if let Some(bitmap) = target.find_mut("target_type_bitmap") {
                bitmap.name = Hit::target_bitmap(id).into();
                bitmap.rect = Rect::new((rw - tw) / 2, (h - th) / 2, tw, th);
            }
        }
        if let (Some(t), Some(asset)) = (indicator, target_asset) {
            let color = room::color::lighten(sources::color(t), ACTIVE_LIGHTEN);
            self.glows.push(IconGlow { name: Hit::target_bitmap(id), asset, color });
        }
        if let Some(header) = self.popup_header(id, value, e) {
            self.headers.push((id, header));
        }
        let (bw, bh) = self.env.image_size(VARIABLE_ICON).unwrap_or((0, 0));
        if let Some(region) = icons.find_mut("variable_region") {
            region.name = Hit::ValueIcon(id).name().into();
            region.rect.h = h;
            region.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), self.localize(&Caption::key(VARIABLE_ICON_TOOLTIP)).into());
            let rw = region.rect.w;
            if let Some(bitmap) = region.find_mut("variable_bitmap") {
                bitmap.vars.insert("asset_uri".into(), VARIABLE_ICON.into());
                bitmap.rect = Rect::new((rw - bw) / 2, (h - bh) / 2, bw, bh);
            }
        }
        anchor.children.push(icons);
        if let Some(error) = value.error().filter(|_| self.enabled.contains(&id)) {
            let (key, fallback) = error.key();
            let message = self.env.text(key).unwrap_or_else(|| fallback.to_string());
            self.show_error(&mut anchor, message);
        }
        at(anchor, 0, 0)
    }

    fn popup_header(&mut self, id: ControlId, value: &ValueOrVariable, e: i32) -> Option<Node> {
        let mut items = Vec::new();
        if let Some(view) = value.source.as_ref().and_then(|s| s.view.as_ref()) {
            items.extend(self.source_section(id, value, view, e));
        } else if value.targets.options.len() > 1 {
            let selector = self.source_types(id, &value.targets, Hit::Source);
            let title = Text { bold: true, ..Text::multiline(Caption::Raw(String::new())) };
            let caption = self.localize(&Caption::key(TARGET_TITLE));
            let inner = e - 2 * self.style.m.section_left_right_margin;
            let mut content = vec![self.text(&title, &caption, inner - self.style.m.generic_horizontal_spacing), selector];
            let ch = stack(&mut content, self.style.m.section_spacing);
            items.push(at(container(inner, ch, content), self.style.m.section_left_right_margin, 0));
        }
        if let Some((selected, available)) = value.same_holder() {
            let mut checkbox = self.style.checkbox();
            checkbox.name = Hit::Check(id, SAME_HOLDER).name().into();
            if selected {
                checkbox.state = State::Selected;
            }
            let caption = self.localize(&Caption::key(SAME_HOLDER_KEY));
            let inner = e - 2 * self.style.m.generic_horizontal_spacing;
            let line = self.option_line(checkbox, None, &caption, &self.checkbox_option(), inner);
            let mut option = self.option_box(vec![line], inner, true);
            if !available {
                crate::windows::disable_choices(&mut option, true);
            }
            let oh = option.rect.h;
            items.push(container(e, oh, vec![at(option, self.style.m.generic_horizontal_spacing, 0)]));
            let mut splitter = self.style.splitter();
            splitter.resize(e, splitter.rect.h);
            items.push(splitter);
        }
        if items.is_empty() {
            return None;
        }
        let h = stack(&mut items, self.style.m.generic_vertical_spacing);
        Some(container(e, h, items))
    }

    fn source_section(&mut self, id: ControlId, value: &ValueOrVariable, view: &SourceView, e: i32) -> [Node; 2] {
        let m = self.style.m;
        let width = e - 2 * m.generic_horizontal_spacing;
        let inner = width - 2 * m.section_left_right_margin;
        let selector = (value.targets.options.len() > 1).then(|| self.source_types(id, &value.targets, Hit::Source));
        let selector_width = selector.as_ref().map_or(0, |s| s.rect.w);
        let title = Text { bold: true, ..Text::multiline(Caption::Raw(String::new())) }.colored(m.soft_text_color);
        let caption = self.localize(&Caption::key(SOURCE_TITLE));
        let mut header = vec![self.text(&title, &caption, inner - selector_width - m.generic_horizontal_spacing)];
        header.extend(selector.map(|s| at(s, inner - selector_width, 0)));
        let header_height = header.iter().map(|n| n.rect.h).max().unwrap_or(0);
        let mut content = vec![container(inner, header_height, header), self.source_control(id, view, inner)];
        let content_height = stack(&mut content, m.section_spacing);
        let mut section = container(width, content_height, vec![at(container(inner, content_height, content), m.section_left_right_margin, 0)]);
        if value.reference_on_target() {
            crate::windows::disable_choices(&mut section, true);
        }
        let padded = at(section, m.generic_horizontal_spacing, m.generic_vertical_spacing);
        let mut splitter = self.style.splitter();
        splitter.resize(e, splitter.rect.h);
        [container(e, content_height + m.generic_vertical_spacing, vec![padded]), splitter]
    }

    fn source_control(&mut self, id: ControlId, view: &SourceView, e: i32) -> Node {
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
        let mut node = arranged.root;
        if dropdown.disabled {
            crate::windows::disable_choices(&mut node, true);
        }
        at(node, 0, 0)
    }

    fn radio(&mut self, id: ControlId, radio: &'a Radio, e: i32) -> Node {
        let columns = radio.columns.max(1) as i32;
        let spacing = self.style.m.generic_horizontal_spacing;
        let cell = (e - (columns - 1) * spacing) / columns;
        let count = radio.items.len();
        let mut rows: Vec<Vec<Node>> = Vec::new();
        let mut column = 0;
        for (i, item) in radio.items.iter().enumerate() {
            let mut button = self.style.radio_button();
            button.name = Hit::Radio(id, item.id).name().into();
            if item.id == radio.selected {
                button.state = State::Selected;
            }
            let icon = item.icon.map(|name| self.icon(name));
            let caption = self.localize(&item.caption);
            let width = if columns > 1 && item.new_line { cell.max(e - column * cell - column * spacing) } else { cell };
            let line = self.option_line_beside(button, icon, &caption, &self.radio_option(), width, item.beside.as_ref().map(|b| (b, item.id == radio.selected)));
            let mut rows_in = vec![line];
            if let Some(block) = item.under.as_ref() {
                let mut under = at(self.block(block, width - self.style.m.option_extra_under_left_margin), self.style.m.option_extra_under_left_margin, 0);
                if item.id != radio.selected {
                    crate::windows::disable_choices(&mut under, true);
                }
                rows_in.push(under);
            }
            let mut node = self.option_box(rows_in, width, i + 1 == count);
            if item.disabled {
                crate::windows::disable_choices(&mut node, true);
            }
            if column == 0 {
                rows.push(Vec::new());
            }
            if let Some(r) = rows.last_mut() {
                r.push(node);
            }
            column = if columns == 1 || item.new_line || column == columns - 1 { 0 } else { column + 1 };
        }
        let mut lines: Vec<Node> = rows
            .into_iter()
            .map(|mut cells| {
                let h = cells.iter().map(|c| c.rect.h).max().unwrap_or(0);
                row(&mut cells, spacing);
                container(e, h, cells)
            })
            .collect();
        let h = stack(&mut lines, 0);
        container(e, h, lines)
    }

    fn icon(&mut self, name: &str) -> Node {
        let asset = s::asset_full_name(self.style.kind, name, |n| self.env.has_asset(n));
        let (w, h) = self.env.image_size(&asset).unwrap_or((0, 0));
        let mut node = Node { kind: "static_bitmap".into(), rect: Rect::new(0, 0, w, h), ..Node::default() };
        node.vars.insert("asset_uri".into(), asset.into());
        node.vars.insert("stretched_x".into(), "false".into());
        node.vars.insert("stretched_y".into(), "false".into());
        node.vars.insert("fit_size_to_contents".into(), "true".into());
        node
    }

    fn option_box(&mut self, mut rows: Vec<Node>, e: i32, last: bool) -> Node {
        let t = stack(&mut rows, self.style.m.option_extra_under_spacing);
        let h = if last { t } else { (t + self.style.m.minimum_option_spacing).max(self.style.m.minimum_option_height) };
        container(e, h, vec![container(e, t, rows)])
    }

    fn option_line(&mut self, button: Node, icon: Option<Node>, caption: &str, style: &OptionStyle, e: i32) -> Node {
        self.option_line_beside(button, icon, caption, style, e, None)
    }

    fn option_line_beside(
        &mut self,
        mut button: Node,
        icon: Option<Node>,
        caption: &str,
        style: &OptionStyle,
        e: i32,
        beside: Option<(&Block, bool)>,
    ) -> Node {
        let OptionStyle { y_offset, spacing } = *style;
        let text_y = y_offset.max(0);
        let mut items = Vec::new();
        button.rect.x = 0;
        button.rect.y = (-y_offset).max(0);
        let mut x = button.rect.w + spacing;
        let mut t = button.rect.h + button.rect.y;
        items.push(button);
        if let Some(icon) = icon {
            t = t.max(icon.rect.h + text_y);
            let w = icon.rect.w;
            items.push(at(icon, x, text_y));
            x += w + spacing;
        }
        if !caption.is_empty() {
            let mode = if beside.is_some() { Text::stretch(Caption::Raw(String::new())) } else { Text::multiline(Caption::Raw(String::new())) };
            let text = at(self.text(&mode, caption, e - x), x, text_y);
            t = t.max(text.rect.h + text.rect.y);
            x += text.rect.w + spacing;
            items.push(text);
        }
        if let Some((block, enabled)) = beside {
            let mut extra = at(self.block(block, e - x), x, 0);
            if !enabled {
                crate::windows::disable_choices(&mut extra, true);
            }
            if extra.rect.h > t {
                let r = (extra.rect.h - t) / 2;
                for item in &mut items {
                    item.rect.y += r;
                }
                t = extra.rect.h;
            }
            items.push(extra);
        }
        container(e, t, items)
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

fn filled(x: i32, y: i32, size: i32, color: u32, children: Vec<Node>) -> Node {
    Node { rect: Rect::new(x, y, size, size), background: true, color: Some(color & 0x00FF_FFFF), children, ..Node::default() }
}

fn palette_node(id: ControlId, palette: &Palette) -> Node {
    let cells = palette
        .colors
        .iter()
        .enumerate()
        .map(|(i, &color)| {
            let (x, y) = palette.cell(i);
            let selected = color == palette.color;
            let inner = if selected {
                filled(1, 1, CELL_SIZE - 2, SELECTED_INNER, vec![filled(1, 1, CELL_SIZE - 4, color, Vec::new())])
            } else {
                filled(1, 1, CELL_SIZE - 2, color, Vec::new())
            };
            let mut cell = filled(x, y, CELL_SIZE, if selected { SELECTED_BORDER } else { BORDER }, vec![inner]);
            cell.name = Hit::Palette(id, i as i32).name().into();
            cell.kind = "region".into();
            cell.params |= ui::param::INPUT_PROCESSOR;
            cell
        })
        .collect();
    Node { rect: Rect::new(0, 0, palette.width(), palette.height()), children: cells, ..Node::default() }
}

