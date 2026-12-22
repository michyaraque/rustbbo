use ui::layout::Node;
use ui::skin::{Rect, State};

use super::super::form::{Caption, ControlId, Text};
use super::super::hit::Hit;
use super::super::input_sources::SourceView;
use super::super::layout::{Env, IconGlow, Layouter, at, container, row, stack};
use super::super::value::ValueOrVariable;
use super::super::sources;
use super::ACTIVE_LIGHTEN;

const VALUE_ICON_WIDTH: i32 = 19;
const VALUE_ICONS_WIDTH: i32 = 40;
const VARIABLE_ICON: &str = "icon_variable_reference_png";
const SOURCE_TITLE: &str = "wiredfurni.params.sources.merged.title.variables";
const TARGET_TITLE: &str = "wiredfurni.params.variables.reference_value.target";
const SAME_HOLDER_KEY: &str = "wiredfurni.params.variables.reference_value.same_holder";
pub const SAME_HOLDER: i32 = 0;
const VARIABLE_ICON_TOOLTIP: &str = "wiredfurni.params.variables.reference_value.popup";

impl<'a, E: Env> Layouter<'a, E> {
    pub(super) fn value_input(&mut self, id: ControlId, value: &ValueOrVariable, e: i32) -> Node {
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
        let mut options = self.pick_buttons(id, view);
        options.extend(selector);
        let options_width = row(&mut options, m.generic_horizontal_spacing);
        let title = Text { bold: true, ..Text::multiline(Caption::Raw(String::new())) }.colored(m.soft_text_color);
        let caption = self.localize(&Caption::key(SOURCE_TITLE));
        let mut header = vec![self.text(&title, &caption, inner - options_width - m.generic_horizontal_spacing)];
        let options_height = options.iter().map(|n| n.rect.y + n.rect.h).max().unwrap_or(0);
        let header_height = header[0].rect.h.max(options_height);
        header.push(at(container(options_width, options_height, options), inner - options_width, 0));
        let mut content = vec![container(inner, header_height, header), self.source_control(id, view, inner)];
        let content_height = stack(&mut content, m.section_spacing);
        let mut section =
            container(width, content_height, vec![at(container(inner, content_height, content), m.section_left_right_margin, 0)]);
        if value.reference_on_target() {
            crate::windows::disable_choices(&mut section, true);
        }
        let padded = at(section, m.generic_horizontal_spacing, m.generic_vertical_spacing);
        let mut splitter = self.style.splitter();
        splitter.resize(e, splitter.rect.h);
        [container(e, content_height + m.generic_vertical_spacing, vec![padded]), splitter]
    }
}
