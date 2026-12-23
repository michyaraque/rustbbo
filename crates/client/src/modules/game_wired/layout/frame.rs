use ui::layout::Node;
use ui::param::INPUT_PROCESSOR;
use ui::skin::{Rect, State};

use super::super::form::{Block, Caption, ControlId, Detached, HeaderButton, Text, TextMode};
use super::super::hit::Hit;
use super::super::style as s;
use super::nodes::{arrange_subtree, at, container, margins, name_parts, row, share_context, stack};
use super::{Env, ITEMLIST, Layouter, SCROLL_VIEW, SCROLLBAR_MARGIN, SCROLLBAR_WIDTH, Scroll};

const HEADER_BG: &str = "wired_header_bg";
const INNER_BORDER: &str = "inner_border";
const INNER_BORDER_PADDING: (i32, i32) = (9, 8);
const CONTENT: &str = "_CONTENT";

fn with_menu(mut frame: Node) -> Node {
    if let Some(menu) = frame.find_mut(&Hit::Menu.name()) {
        menu.visible = true;
    }
    frame
}

impl<'a, E: Env> Layouter<'a, E> {
    pub fn frame(&mut self, blocks: &[Block], width_modifier: f32, scroll: Option<Scroll>) -> Node {
        let frame = with_menu(self.style.frame());
        let width = (frame.rect.w as f32 * width_modifier) as i32;
        self.sized_frame(frame, blocks, width, scroll)
    }

    pub fn detached(&mut self, detached: &Detached) -> Node {
        let title = self.localize(&detached.title);
        let mut frame = self.titled(&title, &detached.blocks, detached.width, None);
        self.open_palette(&mut frame, detached);
        frame
    }

    pub fn titled(&mut self, title: &str, blocks: &[Block], width: i32, scroll: Option<Scroll>) -> Node {
        let mut frame = self.style.frame();
        frame.set_caption(title);
        self.sized_frame(frame, blocks, width, scroll)
    }

    fn scroll_content(&mut self, middle: &[&Block], width: i32, header: bool, footer: bool) -> Vec<Node> {
        let spacing = self.style.m.section_spacing;
        let mut nodes = Vec::new();
        if header {
            nodes.push(container(width, spacing, Vec::new()));
        }
        for (i, block) in middle.iter().enumerate() {
            if i > 0 {
                nodes.push(self.spacer_after(middle[i - 1], width));
            }
            nodes.push(self.block(block, width));
        }
        if footer {
            nodes.push(match middle.last() {
                Some(last) => self.spacer_after(last, width),
                None => container(width, spacing, Vec::new()),
            });
        }
        nodes
    }

    pub(in crate::modules::game_wired) fn scroll_view(&self, mut content: Vec<Node>, width: i32, height: i32, spacing: i32) -> Node {
        content.iter_mut().for_each(share_context);
        let mut view = self.style.scroll_list();
        view.name = SCROLL_VIEW.into();
        view.resize(width, height);
        if let Some(list) = view.find_tag_mut(ITEMLIST) {
            list.vars.insert("spacing".into(), spacing.to_string().into());
            list.children = content;
        }
        arrange_subtree(&mut view);
        view
    }

    fn scrolled_items(&mut self, shown: &[&Block], inner: i32, limits: Scroll) -> (Vec<Node>, Option<i32>) {
        let spacing = self.style.m.section_spacing;
        let header = shown.first().filter(|b| matches!(b, Block::Header { .. })).copied();
        let footer = shown.last().filter(|b| matches!(b, Block::Footer { .. })).copied();
        let start = usize::from(header.is_some());
        let end = shown.len() - usize::from(footer.is_some() && shown.len() > start);
        let mut items = Vec::new();
        let mut fixed = 0;
        let mut header_height = None;
        if let Some(h) = header {
            let node = self.block(h, inner);
            header_height = Some(node.rect.h);
            fixed += node.rect.h + spacing;
            items.push(node);
        }
        let footer_node = footer.filter(|_| end < shown.len()).map(|f| self.block(f, inner));
        if let Some(f) = &footer_node {
            fixed += f.rect.h + spacing;
        }
        let min = (limits.min - fixed).max(0);
        let max = (limits.max - fixed).max(min);
        let marks = (self.glows.len(), self.headers.len());
        let middle = &shown[start..end];
        let mut content = self.scroll_content(middle, inner, header.is_some(), footer_node.is_some());
        let mut height = stack(&mut content, 0);
        let scrolls = height > max;
        if scrolls {
            self.glows.truncate(marks.0);
            self.headers.truncate(marks.1);
            content = self.scroll_content(middle, inner - SCROLLBAR_WIDTH - SCROLLBAR_MARGIN, header.is_some(), footer_node.is_some());
            height = stack(&mut content, 0);
        }
        items.push(self.scroll_view(content, if scrolls { inner - SCROLLBAR_MARGIN } else { inner }, height.max(min).min(max), 0));
        items.extend(footer_node);
        (items, header_height)
    }

    fn sized_frame(&mut self, mut frame: Node, blocks: &[Block], width: i32, scroll: Option<Scroll>) -> Node {
        let [left, top, right, bottom] = margins(&frame);
        let inner = width - left - right;
        let shown: Vec<&Block> = blocks.iter().filter(|b| !self.form.is_hidden(b)).collect();
        let (mut items, header_height) = match scroll {
            _ if self.style.m.use_inner_border => self.inner_border_items(&shown, inner),
            Some(limits) => self.scrolled_items(&shown, inner, limits),
            None => self.spaced_items(&shown, inner),
        };
        let spacing = if self.style.m.use_inner_border { self.style.m.generic_horizontal_spacing } else { 0 };
        let height = stack(&mut items, spacing);
        frame.color = Some(self.style.m.frame_color);
        ui::expand::setup_scaling(&mut frame);
        frame.resize(width, height + top + bottom);
        if let Some(content) = frame.find_tag_mut(CONTENT) {
            content.rect = Rect::new(left, top, inner, height);
            content.children = vec![container(inner, height, items)];
        }
        if let (Some(bg), Some(h)) = (frame.find_tag_mut(HEADER_BG), header_height) {
            bg.rect.h = h + top + self.style.m.section_spacing;
        }
        frame
    }

    fn spaced_items(&mut self, shown: &[&Block], inner: i32) -> (Vec<Node>, Option<i32>) {
        let mut items = Vec::new();
        let mut header_height = None;
        for (i, block) in shown.iter().enumerate() {
            let node = self.block(block, inner);
            if matches!(block, Block::Header { .. }) {
                header_height = Some(node.rect.h);
            }
            items.push(node);
            if i + 1 < shown.len() {
                items.push(self.spacer_after(block, inner));
            }
        }
        (items, header_height)
    }

    fn inner_border_items(&mut self, shown: &[&Block], inner: i32) -> (Vec<Node>, Option<i32>) {
        let header = shown.iter().position(|b| matches!(b, Block::Header { .. }));
        let footer = shown.iter().position(|b| matches!(b, Block::Footer { .. })).unwrap_or(shown.len());
        let body_start = header.map_or(shown.len(), |h| h + 1).min(footer);
        let mut items = Vec::new();
        let mut header_height = None;
        for block in &shown[..body_start] {
            let node = self.block(block, inner);
            if matches!(block, Block::Header { .. }) {
                header_height = Some(node.rect.h);
            }
            items.push(node);
        }
        if footer < shown.len() {
            let (left, top) = (INNER_BORDER_PADDING.0, INNER_BORDER_PADDING.1);
            let width = inner - 2 * left;
            let mut body = Vec::new();
            for (i, block) in shown[body_start..footer].iter().enumerate() {
                self.no_splitter = i == 0 && matches!(block, Block::Section(_));
                body.push(self.block(block, width));
                self.no_splitter = false;
                if i > 0 {
                    body.push(self.spacer_after(block, width));
                }
            }
            let body_h = stack(&mut body, 0);
            let mut list = container(width, body_h, body);
            list.background = true;
            list.color = Some(self.style.m.background_color);
            let mut border = self.style.element(INNER_BORDER);
            border.resize(inner, body_h + 2 * top);
            border.children.push(at(list, left, top));
            items.push(border);
            for block in &shown[footer..] {
                self.no_splitter = matches!(block, Block::Footer { .. });
                items.push(self.block(block, inner));
                self.no_splitter = false;
            }
        } else {
            for block in &shown[body_start..] {
                items.push(self.block(block, inner));
            }
        }
        (items, header_height)
    }

    fn illumina_title(&mut self, name: &str, inner: i32) -> (Node, i32) {
        let (top, bottom) = name_parts(name);
        let small = Text { font_size: Some(s::HEADER_TOP_FONT_SIZE), bold: true, ..Text::multiline(Caption::Raw(String::new())) };
        let large = Text {
            font_size: Some(self.style.m.header_name_font_size),
            color: Some(s::HEADER_NAME_COLOR),
            bold: true,
            ..Text::multiline(Caption::Raw(String::new()))
        };
        let mut names =
            vec![container(0, s::HEADER_NAME_TOP_SPACING, Vec::new()), self.text(&small, &top, inner), self.text(&large, &bottom, inner)];
        let names_height = stack(&mut names, s::HEADER_NAME_SPACING);
        let names = at(container(inner, names_height, names), s::HEADER_NAME_X, 0);
        (names, names_height)
    }

    fn volter_title(&mut self, name: &str, key: &str, inner: i32) -> (Node, i32) {
        let asset = format!("wired_type_icons_icon_{key}");
        let (w, h) = self.env.image_size(&asset).unwrap_or((0, 0));
        let mut icon = Node { kind: "static_bitmap".into(), rect: Rect::new(0, 0, w, h), ..Node::default() };
        icon.vars.insert("asset_uri".into(), asset.into());
        let spacing = self.style.m.generic_vertical_spacing;
        let title =
            Text { font_size: Some(self.style.m.header_name_font_size), bold: true, ..Text::multiline(Caption::Raw(String::new())) };
        let text = self.text(&title, name, inner - w - spacing);
        let height = h.max(text.rect.h);
        let mut items = vec![icon, text];
        row(&mut items, spacing);
        (container(inner, height, items), height)
    }

    pub(super) fn header(&mut self, name: &str, key: &str, button: Option<&HeaderButton>, sources: Option<ControlId>, e: i32) -> Node {
        let inner = e - self.style.m.header_margin * 2;
        let (names, names_height) =
            if self.style.m.volter { self.volter_title(name, key, inner) } else { self.illumina_title(name, inner) };
        let top = match sources.map(|id| self.source_selector(id, Hit::Source)) {
            Some(mut selector) => {
                let sw = selector.rect.w;
                let h = names_height.max(selector.rect.h);
                selector.rect.x = inner - sw;
                selector.rect.y = (h - selector.rect.h) / 2;
                let mut names = names;
                names.rect.w = inner - sw - self.style.m.generic_vertical_spacing;
                names.rect.y = (h - names_height) / 2;
                container(inner, h, vec![names, selector])
            }
            None => names,
        };
        let mut items = vec![top];
        if let Some(button) = button {
            let caption = self.env.text(button.caption()).unwrap_or_else(|| button.caption().into());
            let link = Text { mode: TextMode::Stretch, underline: true, ..Text::multiline(Caption::Raw(String::new())) };
            let text = self.text(&link, &caption, 0);
            let mut textual = container(text.rect.w, text.rect.h, vec![text]);
            textual.name = Hit::Snapshot.name().into();
            textual.kind = "region".into();
            textual.params |= INPUT_PROCESSOR;
            let x = (inner as f32 / 2.0 - textual.rect.w as f32 / 2.0).max(0.0) as i32;
            let h = textual.rect.h;
            items.push(container(inner, h, vec![at(textual, x, 0)]));
        }
        let lowest = stack(&mut items, self.style.m.generic_horizontal_spacing);
        let bottom_margin = if button.is_some() { self.style.m.header_bottom_margin_with_link } else { self.style.m.header_margin };
        let list = at(container(inner, lowest, items), self.style.m.header_margin, self.style.m.header_margin);
        container(e, lowest + self.style.m.header_margin + bottom_margin, vec![list])
    }

    pub(super) fn footer(&mut self, save_disabled: bool, e: i32) -> Node {
        let mut splitter = self.style.splitter();
        splitter.resize(e, splitter.rect.h);
        splitter.visible = !std::mem::take(&mut self.no_splitter);
        let inner = e - self.style.m.section_left_right_margin * 2;
        let each = (inner - self.style.m.button_row_spacing) / 2;
        let rest = inner - self.style.m.button_row_spacing - each * 2;
        let mut save = self.button(Hit::Save, "wiredfurni.ready", each);
        if save_disabled {
            save.state = State::Disabled;
        }
        let cancel = self.button(Hit::Cancel, "cancel", each + rest);
        let mut buttons = vec![save, cancel];
        let right = row(&mut buttons, self.style.m.button_row_spacing);
        let h = buttons.iter().map(|b| b.rect.h).max().unwrap_or(0);
        let mut items = vec![splitter, at(container(right, h, buttons), self.style.m.section_left_right_margin, 0)];
        let height = stack(&mut items, self.style.m.section_spacing);
        container(e, height, items)
    }

    fn button(&mut self, hit: Hit, key: &str, width: i32) -> Node {
        let mut b = self.style.button();
        b.name = hit.name().into();
        let caption = self.env.text(key).unwrap_or_else(|| key.to_string());
        b.set_caption(&caption);
        b.width_limits = (width, width);
        let h = b.rect.h;
        b.resize(width, h);
        self.env.fit(&mut b);
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_of_a_wired_shows_the_menu_that_windows_hide() {
        let menu = Node { name: Hit::Menu.name().into(), visible: false, ..Node::default() };
        let frame = with_menu(Node { children: vec![Node { children: vec![menu], ..Node::default() }], ..Node::default() });
        assert!(frame.find(&Hit::Menu.name()).is_some_and(|menu| menu.visible));
    }
}
