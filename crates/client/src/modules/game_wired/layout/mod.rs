mod frame;
mod nodes;
mod sections;
mod text;

use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

use super::form::{Block, Caption, Control, ControlId, DropdownWidth, Form, List, Padded, PaddedFrame, Text, TextMode};
use super::hit::Hit;
use super::style::WiredStyle;

pub use self::nodes::{arrange_subtree, slider_reference};
pub(super) use self::nodes::{at, container, row, stack};

pub trait Env {
    fn fit(&mut self, node: &mut Node);
    fn has_asset(&self, name: &str) -> bool;
    fn image_size(&mut self, name: &str) -> Option<(i32, i32)>;
    fn text(&self, key: &str) -> Option<String>;
    fn font_size(&self, node: &Node) -> i32;
    fn view(&mut self, name: &str) -> Option<Node>;
}

pub(super) const AVATAR_VIEW: &str = "avatar_image_view";

const BORDER: &str = "border";

pub const SCROLL_VIEW: &str = "wired_scroll_view";
pub const ITEMLIST: &str = "_ITEMLIST";
pub(super) const SCROLLBAR_WIDTH: i32 = 9;
pub(super) const SCROLLBAR_MARGIN: i32 = 3;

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
                Some(Control::Container(child)) => self.static_width(child).map(|w| w + 2 * self.style.m.container_button_padding_left),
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
}
