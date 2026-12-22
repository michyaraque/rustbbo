use crate::content::localization::Params;
use ui::layout::Node;

use super::super::form::{Caption, Control, ControlId, HeaderOption, Section, Text, TextMode, TitleSource};
use super::super::hit::Hit;
use super::super::style as s;
use super::nodes::{at, container, row, stack};
use super::{Env, Layouter};

impl<'a, E: Env> Layouter<'a, E> {
    pub(super) fn section(&mut self, sec: &Section, e: i32) -> Node {
        let t = e - 2 * self.style.m.section_left_right_margin;
        let mut splitter = self.style.splitter();
        splitter.resize(e, splitter.rect.h);
        splitter.visible = sec.splitter && !self.no_splitter;
        self.no_splitter = false;
        let collapsed = sec.expand.is_some_and(|id| !self.form.expanded(id));
        let child = if collapsed { None } else { Some(self.block(&sec.child, t)) };
        let mut right: Vec<Node> = sec.right.iter().map(|o| self.header_option(o)).collect();
        let right_w = row(&mut right, self.style.m.generic_horizontal_spacing);
        let r = right.iter().map(|n| n.rect.y + n.rect.h).max().unwrap_or(0);
        let right_list = at(container(right_w, r, right), t - right_w, 0);
        let caption = match &sec.title {
            TitleSource::Fixed(c) => self.localize(c),
            TitleSource::Slider(id) => self.slider_title(*id),
        };
        let mut left_items = Vec::new();
        let a = match &sec.left {
            Some(option) => {
                let stretch = Text { mode: TextMode::Stretch, bold: true, ..Text::multiline(Caption::Raw(String::new())) };
                let title = at(self.text(&stretch, &caption, 0), 0, sec.title_y_offset);
                let left = match option {
                    HeaderOption::Fill(id) => {
                        let spacing = self.style.m.generic_horizontal_spacing;
                        let right_spacing = if sec.right.is_empty() { 0 } else { spacing };
                        self.control(*id, t - title.rect.w - right_w - spacing - right_spacing)
                    }
                    other => self.header_option(other),
                };
                let a = title.rect.h.max(left.rect.h);
                left_items.push(title);
                left_items.push(left);
                a
            }
            None => {
                let multiline = Text { bold: true, ..Text::multiline(Caption::Raw(String::new())) };
                let title =
                    at(self.text(&multiline, &caption, t - right_w - self.style.m.generic_horizontal_spacing), 0, sec.title_y_offset);
                let a = title.rect.h;
                left_items.push(title);
                a
            }
        };
        let left_w = row(&mut left_items, self.style.m.generic_horizontal_spacing);
        let mut header = container(t, r.max(a), vec![container(left_w, a, left_items), right_list]);
        header.visible = sec.header;
        let mut content = vec![header];
        content.extend(child);
        let content_h = stack(&mut content, self.style.m.section_spacing);
        let mut items = vec![splitter, at(container(t, content_h, content), self.style.m.section_left_right_margin, 0)];
        let height = stack(&mut items, self.style.m.section_spacing);
        container(e, height, items)
    }

    fn slider_title(&self, id: ControlId) -> String {
        let Some(slider) = self.form.slider(id) else { return String::new() };
        let text = self.env.text(&slider.key).unwrap_or_default();
        text.fill_param(&slider.param, &slider.converter.to_string(slider.value()))
    }

    fn header_option(&mut self, option: &HeaderOption) -> Node {
        match *option {
            HeaderOption::Number(id) => {
                let number = match self.form.control(id) {
                    Some(Control::Slider(slider)) => slider.number.clone(),
                    Some(Control::Delay(delay)) => Some(delay.number.clone()),
                    _ => None,
                };
                number.map(|n| self.number(id, &n)).unwrap_or_default()
            }
            HeaderOption::DelayMode(id) => {
                let Some(delay) = self.form.delay(id) else { return Node::default() };
                let mut button = self.style.mini_button();
                let asset = s::asset_full_name(self.style.kind, delay.mode.asset(), |n| self.env.has_asset(n));
                if let Some(click) = button.find_mut("mini_button_click") {
                    click.name = Hit::Mode(id).name().into();
                    click.color = Some(0xFFFFFF);
                }
                if let Some(icon) = button.find_mut("mini_button_icon") {
                    icon.vars.insert("asset_uri".into(), asset.into());
                }
                at(button, 0, 0)
            }
            HeaderOption::SourceType(id) => self.source_selector(id, Hit::Source),
            HeaderOption::Picks(id) => self.source_picks(id),
            HeaderOption::Fill(id) => self.control(id, 0),
            HeaderOption::Text(ref caption) => {
                let caption = self.localize(caption);
                self.text(&Text::stretch(Caption::Raw(String::new())), &caption, 0)
            }
            HeaderOption::Link(id) => self.link(id),
            HeaderOption::Icon(id) => self.floating_icon(id),
            HeaderOption::Expand(id) => {
                let expanded = self.form.expanded(id);
                let mut region = self.style.element("expand_collapse_region");
                region.name = Hit::Expand(id).name().into();
                if let Some(up) = region.find_mut("up_arrow") {
                    up.visible = expanded;
                }
                if let Some(down) = region.find_mut("down_arrow") {
                    down.visible = !expanded;
                }
                let y = region.rect.y;
                at(region, 0, y)
            }
        }
    }
}
