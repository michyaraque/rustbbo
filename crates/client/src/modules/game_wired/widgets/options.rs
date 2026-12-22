use ui::layout::Node;
use ui::skin::{Rect, State};

use super::super::form::{Block, Caption, Checks, ControlId, Radio, Text};
use super::super::hit::Hit;
use super::super::layout::{Env, Layouter, at, container, row, stack};
use super::super::style as s;

#[derive(Clone, Copy)]
pub(super) struct OptionStyle {
    y_offset: i32,
    spacing: i32,
}

impl<'a, E: Env> Layouter<'a, E> {
    fn radio_option(&self) -> OptionStyle {
        OptionStyle { y_offset: self.style.m.radio_button_y_offset, spacing: self.style.m.radio_button_spacing }
    }

    pub(super) fn checkbox_option(&self) -> OptionStyle {
        OptionStyle { y_offset: self.style.m.checkbox_y_offset, spacing: self.style.m.checkbox_spacing }
    }

    pub(super) fn checks(&mut self, id: ControlId, checks: &'a Checks, e: i32) -> Node {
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
                let mut under =
                    at(self.block(block, e - self.style.m.option_extra_under_left_margin), self.style.m.option_extra_under_left_margin, 0);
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

    pub(super) fn radio(&mut self, id: ControlId, radio: &'a Radio, e: i32) -> Node {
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
            let line = self.option_line_beside(
                button,
                icon,
                &caption,
                &self.radio_option(),
                width,
                item.beside.as_ref().map(|b| (b, item.id == radio.selected)),
            );
            let mut rows_in = vec![line];
            if let Some(block) = item.under.as_ref() {
                let mut under = at(
                    self.block(block, width - self.style.m.option_extra_under_left_margin),
                    self.style.m.option_extra_under_left_margin,
                    0,
                );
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

    pub(super) fn option_box(&mut self, mut rows: Vec<Node>, e: i32, last: bool) -> Node {
        let t = stack(&mut rows, self.style.m.option_extra_under_spacing);
        let h = if last { t } else { (t + self.style.m.minimum_option_spacing).max(self.style.m.minimum_option_height) };
        container(e, h, vec![container(e, t, rows)])
    }

    pub(super) fn option_line(&mut self, button: Node, icon: Option<Node>, caption: &str, style: &OptionStyle, e: i32) -> Node {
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
            let mode =
                if beside.is_some() { Text::stretch(Caption::Raw(String::new())) } else { Text::multiline(Caption::Raw(String::new())) };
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
}
