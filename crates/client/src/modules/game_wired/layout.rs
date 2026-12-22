use ui::layout::Node;
use ui::param::{INPUT_PROCESSOR, PARENT_CONTEXT};
use ui::skin::{Rect, State};

use super::form::{
    Block, Caption, Control, ControlId, Detached, DropdownWidth, Form, HeaderButton, HeaderOption, List, Padded, PaddedFrame, Section, Text,
    TextMode, TextWidth, TitleSource,
};
use super::hit::Hit;
use super::style::{self as s, WiredStyle};

pub trait Env {
    fn fit(&mut self, node: &mut Node);
    fn has_asset(&self, name: &str) -> bool;
    fn image_size(&mut self, name: &str) -> Option<(i32, i32)>;
    fn text(&self, key: &str) -> Option<String>;
    fn font_size(&self, node: &Node) -> i32;
    fn view(&mut self, name: &str) -> Option<Node>;
}

pub(super) const AVATAR_VIEW: &str = "avatar_image_view";

const HEADER_BG: &str = "wired_header_bg";
const INNER_BORDER: &str = "inner_border";
const BORDER: &str = "border";
const INNER_BORDER_PADDING: (i32, i32) = (9, 8);
const CONTENT: &str = "_CONTENT";

pub const SCROLL_VIEW: &str = "wired_scroll_view";
pub const ITEMLIST: &str = "_ITEMLIST";
pub(super) const SCROLLBAR_WIDTH: i32 = 9;
pub(super) const SCROLLBAR_MARGIN: i32 = 3;

pub fn arrange_subtree(node: &mut Node) {
    let mut window = ui::window::Window::new(std::mem::take(node));
    window.arrange();
    *node = window.root;
}

pub(super) fn container(w: i32, h: i32, children: Vec<Node>) -> Node {
    Node { rect: Rect::new(0, 0, w, h), children, ..Node::default() }
}

fn fade(node: &mut Node, blend: f32) {
    node.blend *= blend;
    if node.params & PARENT_CONTEXT != 0 {
        node.children.iter_mut().for_each(|c| fade(c, blend));
    }
}

fn share_context(node: &mut Node) {
    if &*node.kind == "container" && node.params & PARENT_CONTEXT == 0 {
        node.params |= PARENT_CONTEXT;
        let blend = std::mem::replace(&mut node.blend, 1.0);
        node.children.iter_mut().for_each(|c| fade(c, blend));
    }
    node.children.iter_mut().for_each(share_context);
}

pub(super) fn at(mut node: Node, x: i32, y: i32) -> Node {
    node.rect.x = x;
    node.rect.y = y;
    node
}

pub(super) fn stack(nodes: &mut [Node], spacing: i32) -> i32 {
    let mut y = 0;
    let mut bottom = 0;
    for n in nodes.iter_mut().filter(|n| n.visible) {
        n.rect.y = y;
        bottom = y + n.rect.h;
        y = bottom + spacing;
    }
    bottom
}

pub(super) fn row(nodes: &mut [Node], spacing: i32) -> i32 {
    let mut x = 0;
    let mut right = 0;
    for n in nodes.iter_mut().filter(|n| n.visible) {
        n.rect.x = x;
        right = x + n.rect.w;
        x = right + spacing;
    }
    right
}

fn hex(color: u32) -> Box<str> {
    format!("0x{color:06x}").into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scroll {
    pub min: i32,
    pub max: i32,
}

impl Scroll {
    pub fn up_to(max: i32) -> Self {
        Self { min: 0, max }
    }
}

pub struct Layouter<'a, E: Env> {
    pub(super) style: WiredStyle<'a>,
    pub(super) env: &'a mut E,
    pub(super) form: &'a Form,
    pub(super) focus: Option<ControlId>,
    pub(super) enabled: Vec<ControlId>,
    pub glows: Vec<IconGlow>,
    pub headers: Vec<(ControlId, Node)>,
    no_splitter: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IconGlow {
    pub name: String,
    pub asset: String,
    pub color: u32,
}

impl<'a, E: Env> Layouter<'a, E> {
    pub fn new(style: WiredStyle<'a>, env: &'a mut E, form: &'a Form, focus: Option<ControlId>) -> Self {
        let enabled = form.enabled_controls();
        Self { style, env, form, focus, enabled, glows: Vec::new(), headers: Vec::new(), no_splitter: false }
    }

    pub fn localize(&self, caption: &Caption) -> String {
        caption.localized(&|key: &str| self.env.text(key))
    }

    pub(super) fn text(&mut self, t: &Text, caption: &str, width: i32) -> Node {
        let mut node = if t.html { self.style.element("text_html") } else { self.style.text(t.bold) };
        node.caption = caption.to_string();
        if let Some(size) = t.font_size {
            node.vars.insert("font_size".into(), size.to_string().into());
        }
        if let Some(color) = t.color {
            node.vars.insert("text_color".into(), hex(color));
        }
        if t.underline {
            node.vars.insert("underline".into(), "true".into());
        }
        match t.mode {
            TextMode::Multiline => {
                node.vars.insert("word_wrap".into(), "true".into());
                node.rect.w = width;
            }
            TextMode::Overflow => {
                node.vars.insert("overflow_replace".into(), "...".into());
                node.vars.insert("auto_size".into(), "none".into());
                node.rect.w = width;
            }
            TextMode::Stretch => {}
        }
        self.env.fit(&mut node);
        node.rect.x = 0;
        node.rect.y = t.y;
        if t.mode == TextMode::Overflow {
            node.rect.w = width;
        }
        if let Some(fixed) = self.text_width(t, node.rect.w) {
            node.vars.insert("auto_size".into(), "none".into());
            node.rect.w = fixed;
        }
        if t.half {
            node.blend = 0.5;
            node.tags.push("HALF_BLEND".into());
            node.tags.push("DO_NOT_DISABLE".into());
        }
        if let Some(lines) = t.lines {
            let h = self.env.font_size(&node) * lines;
            let w = node.rect.w;
            return container(w, h, vec![node]);
        }
        node
    }

    fn text_width(&mut self, t: &Text, measured: i32) -> Option<i32> {
        match &t.width {
            TextWidth::Auto => None,
            TextWidth::AtLeast(min) => Some(measured.max(*min)),
            TextWidth::Exact(width) => Some(*width),
            TextWidth::Widest(captions) => {
                let plain = Text { width: TextWidth::Auto, ..t.clone() };
                let widest = captions.iter().map(|c| {
                    let caption = self.localize(c);
                    self.text(&plain, &caption, 0).rect.w
                });
                Some(widest.fold(measured, i32::max))
            }
        }
    }

    pub(super) fn static_width(&mut self, block: &Block) -> Option<i32> {
        match block {
            Block::Text(t) if t.mode == TextMode::Stretch => {
                let caption = self.localize(&t.caption);
                Some(self.text(t, &caption, 0).rect.w)
            }
            Block::Control(id) => match self.form.control(*id) {
                Some(Control::Dropdown(d)) => {
                    let width = d.width.clone();
                    self.dropdown_width(&width)
                }
                Some(Control::Number(n)) => (n.width >= 0).then(|| self.number_width(n.width)),
                Some(Control::Input(t)) => t.width.map(|w| self.number_width(w)),
                Some(Control::Asset(_) | Control::Toggle(_)) => Some(self.style.element(super::widgets::ASSET_BUTTON).rect.w),
                Some(Control::Avatar(_)) => self.env.view(AVATAR_VIEW).map(|n| n.rect.w),
                Some(Control::Palette(p)) => Some(p.width()),
                Some(Control::SourceType(_)) => Some(self.source_selector(*id, Hit::Source).rect.w),
                Some(Control::Picture(asset)) => self.env.image_size(asset).map(|(w, _)| w).or(Some(0)),
                Some(Control::Checks(c)) if c.is_bare() => Some(self.style.checkbox().rect.w),
                Some(Control::PackIcon(_)) => Some(super::trax::ICON_SIZE),
                Some(Control::Container(child)) => {
                    self.static_width(child).map(|w| w + 2 * self.style.m.container_button_padding_left)
                }
                _ => None,
            },
            Block::Image(asset) => self.env.image_size(asset).map(|(w, _)| w).or(Some(0)),
            Block::VerticalSplitter => Some(self.vertical_splitter().rect.w),
            Block::List(l) if !l.vertical => {
                let widths = l.items.iter().map(|i| self.static_width(i)).collect::<Option<Vec<i32>>>()?;
                let spacing = l.spacing.unwrap_or(self.style.m.generic_vertical_spacing);
                Some(widths.iter().sum::<i32>() + spacing * (widths.len() as i32 - 1).max(0))
            }
            _ => None,
        }
    }

    pub(super) fn dropdown_width(&mut self, width: &DropdownWidth) -> Option<i32> {
        match width {
            DropdownWidth::Flexible => None,
            DropdownWidth::Fixed(w) => Some(*w),
            DropdownWidth::OfText(caption, min) => {
                let text = Text::stretch(caption.clone());
                let caption = self.localize(caption);
                Some(self.text(&text, &caption, 0).rect.w.max(*min))
            }
        }
    }

    fn list(&mut self, l: &List, e: i32) -> Node {
        let mut node = self.list_node(l, e);
        if l.disabled {
            crate::windows::disable_choices(&mut node, true);
        }
        node
    }

    fn list_node(&mut self, l: &List, e: i32) -> Node {
        if l.vertical {
            let inner = e - 2 * l.padding;
            let mut items: Vec<Node> = l.items.iter().map(|b| self.block(b, inner)).collect();
            let h = stack(&mut items, l.spacing.unwrap_or(self.style.m.generic_horizontal_spacing));
            for item in &mut items {
                item.rect.x += l.padding;
            }
            return container(e, h, items);
        }
        let spacing = l.spacing.unwrap_or(self.style.m.generic_vertical_spacing);
        let statics: Vec<Option<i32>> = l.items.iter().map(|b| self.static_width(b)).collect();
        let all_static = statics.iter().all(Option::is_some);
        let total = if all_static { statics.iter().flatten().sum::<i32>() + spacing * (statics.len() as i32 - 1).max(0) } else { e };
        let count = l.items.len() as i32;
        let mut free = total - (count - 1).max(0) * spacing - statics.iter().flatten().sum::<i32>();
        let flexible = statics.iter().filter(|w| w.is_none()).count() as i32;
        let each = if flexible > 0 { (free / flexible).max(0) } else { 0 };
        let mut widths: Vec<i32> = statics.iter().map(|w| w.unwrap_or(each)).collect();
        free -= each * flexible;
        if free > 0
            && let Some(last) = statics.iter().rposition(Option::is_none)
        {
            widths[last] += free;
        }
        let mut items: Vec<Node> = l.items.iter().zip(&widths).map(|(b, &w)| self.block(b, w)).collect();
        let h = items.iter().map(|n| n.rect.h).max().unwrap_or(0);
        row(&mut items, spacing);
        if l.center {
            for item in &mut items {
                item.rect.y = (h as f32 / 2.0 - item.rect.h as f32 / 2.0) as i32;
            }
        }
        container(total, h, items)
    }

    pub fn frame(&mut self, blocks: &[Block], width_modifier: f32, scroll: Option<Scroll>) -> Node {
        let frame = self.style.frame();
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
        if let Some(menu) = frame.find_mut(&Hit::Menu.name()) {
            menu.visible = false;
        }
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

    pub(super) fn scroll_view(&self, mut content: Vec<Node>, width: i32, height: i32, spacing: i32) -> Node {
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

    pub(super) fn block(&mut self, block: &Block, e: i32) -> Node {
        let mut node = self.block_node(block, e);
        if self.form.is_hidden(block) {
            node.visible = false;
        }
        if self.form.is_disabled(block) {
            crate::windows::disable_choices(&mut node, true);
        }
        node
    }

    fn block_node(&mut self, block: &Block, e: i32) -> Node {
        match block {
            Block::Header { name, key, button, sources } => self.header(name, key, button.as_ref(), *sources, e),
            Block::Section(section) => self.section(section, e),
            Block::Text(t) => {
                let caption = self.localize(&t.caption);
                self.text(t, &caption, e)
            }
            Block::Control(id) => self.control(*id, e),
            Block::Center(child) => self.center(child, e),
            Block::Footer { save_disabled } => self.footer(*save_disabled, e),
            Block::List(l) => self.list(l, e),
            Block::Columns(sections) => self.columns(sections, e),
            Block::Spacer => container(e, 0, Vec::new()),
            Block::Gap(height) => container(e, *height, Vec::new()),
            Block::Bordered(child) => self.bordered(child, e),
            Block::Padded(padded) => self.padded(padded, e),
            Block::Splitter => {
                let mut splitter = self.style.splitter();
                splitter.resize(e, splitter.rect.h);
                at(splitter, 0, 0)
            }
            Block::Right(child) => self.right(child, e),
            Block::VerticalSplitter => self.vertical_splitter(),
            Block::Image(asset) => self.image(asset),
            Block::Advanced(advanced) => self.advanced(advanced, e),
        }
    }

    pub(super) fn image(&mut self, asset: &str) -> Node {
        let (w, h) = self.env.image_size(asset).unwrap_or((0, 0));
        let mut image = Node { kind: "static_bitmap".into(), rect: Rect::new(0, 0, w, h), params: PARENT_CONTEXT, ..Node::default() };
        image.vars.insert("asset_uri".into(), asset.into());
        image
    }

    fn padded(&mut self, padded: &Padded, e: i32) -> Node {
        let child = self.block(&padded.child, e - 2 * padded.horizontal);
        let mut frame = match padded.frame {
            PaddedFrame::Plain => container(0, 0, Vec::new()),
            PaddedFrame::Border => self.style.element(BORDER),
            PaddedFrame::Surrounding => self.style.surrounding_border(),
        };
        frame.resize(e, child.rect.h + 2 * padded.vertical);
        frame.children = vec![at(child, padded.horizontal, padded.vertical)];
        at(frame, 0, 0)
    }

    fn bordered(&mut self, child: &Block, e: i32) -> Node {
        let (left, top) = (self.style.m.padded_section_left, self.style.m.padded_section_top);
        let child = self.block(child, e - 2 * left);
        let mut border = self.style.element(BORDER);
        border.resize(e, child.rect.h + 2 * top);
        border.children = vec![at(child, left, top)];
        at(border, 0, 0)
    }

    fn right(&mut self, child: &Block, e: i32) -> Node {
        let width = self.static_width(child).unwrap_or(e);
        let child = self.block(child, width);
        let h = child.rect.h;
        container(e, h, vec![at(child, (e - width).max(0), 0)])
    }

    fn center(&mut self, child: &Block, e: i32) -> Node {
        let width = self.static_width(child).unwrap_or(e);
        let mut node = self.block(child, width);
        let h = node.rect.h;
        let x = ((e - width) as f32 / 2.0).max(0.0) as i32;
        node.rect.x = x;
        container(e, h, vec![node])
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
        let title = Text { font_size: Some(self.style.m.header_name_font_size), bold: true, ..Text::multiline(Caption::Raw(String::new())) };
        let text = self.text(&title, name, inner - w - spacing);
        let height = h.max(text.rect.h);
        let mut items = vec![icon, text];
        row(&mut items, spacing);
        (container(inner, height, items), height)
    }

    fn header(&mut self, name: &str, key: &str, button: Option<&HeaderButton>, sources: Option<ControlId>, e: i32) -> Node {
        let inner = e - self.style.m.header_margin * 2;
        let (names, names_height) = if self.style.m.volter { self.volter_title(name, key, inner) } else { self.illumina_title(name, inner) };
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

    fn footer(&mut self, save_disabled: bool, e: i32) -> Node {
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

    fn section(&mut self, sec: &Section, e: i32) -> Node {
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
                let title = at(self.text(&multiline, &caption, t - right_w - self.style.m.generic_horizontal_spacing), 0, sec.title_y_offset);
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
        text.replace(&format!("%{}%", slider.param), &slider.converter.to_string(slider.value()))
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

fn margins(frame: &Node) -> [i32; 4] {
    let m = |k: &str| frame.var(k).and_then(|v| v.parse().ok()).unwrap_or(0);
    [m("margin_left"), m("margin_top"), m("margin_right"), m("margin_bottom")]
}

pub fn name_parts(name: &str) -> (String, String) {
    let mut parts = name.splitn(3, ':');
    let first = parts.next().unwrap_or_default().to_uppercase();
    let second = parts.next().unwrap_or_default().trim_start_matches(' ').to_string();
    (first, second)
}

pub fn slider_reference(window: &Node, id: ControlId) -> Option<(Rect, i32)> {
    fn walk(node: &Node, origin: (i32, i32), knob: &str) -> Option<(Rect, i32)> {
        let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
        if &*node.name == "slider_movement_area"
            && node.visible
            && let Some(k) = node.children.iter().find(|c| &*c.name == knob)
        {
            return Some((r, r.w - k.rect.w));
        }
        node.children.iter().find_map(|c| walk(c, (r.x, r.y), knob))
    }
    walk(window, (0, 0), &Hit::Knob(id).name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_split_on_the_first_colon_only() {
        assert_eq!(name_parts("Wired Trigger: Avatar says"), ("WIRED TRIGGER".into(), "Avatar says".into()));
        assert_eq!(name_parts("a:b:c"), ("A".into(), "b".into()));
        assert_eq!(name_parts("Plain"), ("PLAIN".into(), String::new()));
    }

    #[test]
    fn sharing_the_context_hands_the_blend_down_once() {
        let field = Node { kind: "border".into(), params: PARENT_CONTEXT, children: vec![Node { kind: "text".into(), ..Node::default() }], ..Node::default() };
        let mut row = container(5, 5, vec![container(5, 5, vec![field])]);
        crate::windows::disable_choices(&mut row.children[0], true);
        crate::windows::disable_choices(&mut row, true);
        share_context(&mut row);
        let inner = &row.children[0];
        assert_eq!((row.blend, inner.blend), (1.0, 1.0));
        assert_eq!((inner.children[0].blend, inner.children[0].children[0].blend), (0.5, 0.5));
    }

    #[test]
    fn stacks_skip_hidden_items() {
        let mut nodes = vec![container(5, 10, vec![]), Node { visible: false, ..container(5, 10, vec![]) }, container(5, 7, vec![])];
        assert_eq!(stack(&mut nodes, 5), 22);
        assert_eq!(nodes[2].rect.y, 15);
    }
}
