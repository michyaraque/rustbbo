use proto::messages::NameReservation;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use super::portrait::Balloon;
use super::requirements::{Blocking, Requirement, Requirements};
use super::texts::Texts;
use crate::windows::lists;

pub const INPUT: &str = "new_name";
const TIP: &str = "rules_tip";
const LIST: &str = "reserved_names";
const ROW: &str = "reservation_row";
const ROW_PREFIX: &str = "reservation_";
const RESERVATIONS: &str = "reservations";
const MAX_VISIBLE_ROWS: usize = 4;
const LIST_SPACING: i32 = 1;
const EMPTY_BACKGROUND: u32 = 4294309358;
const FILLED_BACKGROUND: u32 = 4292006600;
const FORM_WIDTH: i32 = 480;
const REQUIREMENTS_WIDTH: i32 = 500;
const COSTS_IN_FORM: (i32, i32) = (184, 129);
const COSTS_IN_FUNDS: (i32, i32) = (28, 1);
const STATUS_HEIGHT: i32 = 31;
const STATUS_PADDING: i32 = 6;
const FORM_HEIGHT: i32 = 224;
const WINDOW_HEIGHT: i32 = 270;
const FOOTER: [(&str, i32); 4] = [("footer_rule", 191), ("show_reserved", 201), ("check_name", 197), ("purchase_name", 197)];
const TIP_MARGIN: i32 = 5;
const TIP_MIN_HEIGHT: i32 = 60;
const TIP_PADDING: i32 = 20;
const POINTER_SHIFT: i32 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    Check,
    Purchase,
    Rules,
    ShowReservations,
    Back,
    Release(i32),
    Input,
}

pub fn classify(path: &[String]) -> Option<Click> {
    let row = || path.iter().find_map(|p| p.strip_prefix(ROW_PREFIX).and_then(|i| i.parse().ok()));
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "close_requirements" | "header_button_close" => Click::Close,
            "check_name" => Click::Check,
            "purchase_name" => Click::Purchase,
            "name_rules" => Click::Rules,
            "manage_reserved" | "show_reserved" => Click::ShowReservations,
            "back_reservations" => Click::Back,
            "free_name" => Click::Release(row()?),
            INPUT => Click::Input,
            _ => return None,
        })
    })
}

pub trait Measure {
    fn height(&mut self, node: &Node) -> i32;
    fn autosize(&mut self, window: &mut Window);
}

pub struct Prices {
    pub credits: String,
    pub currency: String,
    pub diamonds: bool,
    pub total: String,
}

pub struct Form<'a> {
    pub requirements: &'a Requirements,
    pub checked: bool,
    pub busy: bool,
    pub showing_reservations: bool,
    pub min_length: usize,
    pub entered: &'a str,
    pub status: String,
    pub prices: &'a Prices,
}

pub const AVATAR_ROOM: &str = "avatar_room";
const CANVAS: &str = "display_object_wrapper";
pub const CHAT_BALLOON: &str = "chat_balloon";

pub struct PaidView {
    pub window: Window,
    pub tip: Window,
    row: Node,
}

fn find(root: &mut Node, name: &str) -> Option<Rect> {
    root.find(name).map(|n| n.rect)
}

fn set_y(root: &mut Node, name: &str, y: i32) {
    if let Some(n) = root.find_mut(name) {
        n.rect.y = y;
    }
}

fn set_h(root: &mut Node, name: &str, h: i32) {
    if let Some(n) = root.find_mut(name) {
        n.rect.h = h;
    }
}

fn visible(root: &mut Node, name: &str, v: bool) {
    if let Some(n) = root.find_mut(name) {
        n.visible = v;
    }
}

fn caption(root: &mut Node, name: &str, text: impl Into<String>) {
    if let Some(n) = root.find_mut(name) {
        n.set_caption(&text.into());
    }
}

fn bottom(r: Rect) -> i32 {
    r.y + r.h
}

impl PaidView {
    pub fn build(layout: &Node) -> Self {
        let mut root = layout.clone();
        if let Some(room) = root.find_mut(AVATAR_ROOM) {
            room.kind = CANVAS.into();
        }
        let mut tip = root.take(TIP).unwrap_or_default();
        tip.rect.x = 0;
        tip.rect.y = 0;
        tip.visible = true;
        let row = root.take(ROW).unwrap_or_default();
        let mut tip = Window::new(tip);
        tip.visible = false;
        Self { window: Window::new(root), tip, row }
    }

    pub fn caption(&mut self, name: &str, text: impl Into<String>) {
        let text = text.into();
        caption(&mut self.tip.root, name, text.clone());
        caption(&mut self.window.root, name, text);
    }

    pub fn set_title(&mut self, title: &str) {
        self.window.root.set_caption(title);
    }

    pub fn place_rules_link(&mut self) {
        let root = &mut self.window.root;
        let (Some(rules), Some(field), Some(length)) = (find(root, "name_rules"), find(root, "name_field"), find(root, "name_length"))
        else {
            return;
        };
        let x = field.x + field.w - rules.w;
        if let Some(n) = root.find_mut("name_rules") {
            n.rect.x = x;
        }
        if let Some(n) = root.find_mut("name_length") {
            n.rect.w = (x - length.x - 6).max(0);
        }
    }

    pub fn render_reservations(&mut self, reservations: &[NameReservation], release: &str, measure: &mut impl Measure) {
        let template = self.row.clone();
        let root = &mut self.window.root;
        let Some(items) = lists::items_mut(root, LIST) else { return };
        items.children = reservations
            .iter()
            .map(|r| {
                let mut row = template.clone();
                row.name = format!("{ROW_PREFIX}{}", r.id).into();
                caption(&mut row, "previous_name", r.name.clone());
                caption(&mut row, "free_name", release.to_string());
                row
            })
            .collect();
        let count = reservations.len();
        measure.autosize(&mut self.window);
        let root = &mut self.window.root;
        let (Some(help), Some(empty)) = (find(root, "reserved_help"), find(root, "reserved_empty")) else { return };
        let shown = count.clamp(1, MAX_VISIBLE_ROWS) as i32;
        visible(root, "reserved_help", count > 0);
        let background_y = if count > 0 { bottom(help) } else { help.y } + 8;
        let list_height = shown * template.rect.h + (shown - 1) * LIST_SPACING;
        if let Some(bg) = root.find_mut("names_background") {
            bg.rect.y = background_y;
            bg.rect.h = list_height + 2;
            bg.color = Some(if count == 0 { EMPTY_BACKGROUND } else { FILLED_BACKGROUND });
        }
        if let Some(list) = root.find_mut(LIST) {
            list.rect.y = background_y + 1;
            list.resize(list.rect.w, list_height);
        }
        visible(root, "reserved_empty", count == 0);
        set_y(root, "reserved_empty", background_y + 1 + (list_height - empty.h) / 2);
        let back = background_y + list_height + 2 + 12;
        set_y(root, "back_reservations", back);
        let back_h = find(root, "back_reservations").map_or(0, |r| r.h);
        set_h(root, RESERVATIONS, back + back_h + 5);
        self.window.arrange();
        let root = &mut self.window.root;
        let width = lists::items(root, LIST).map_or(0, |items| items.rect.w);
        lists::set_row_width(root, LIST, width);
    }

    pub fn update_reserved_count(&mut self, limit: i32, enabled: bool, measure: &mut impl Measure) {
        let root = &mut self.window.root;
        let count = lists::items(root, LIST).map_or(0, |items| items.children.len());
        caption(root, "reserved_count", if limit > 0 { format!("{count} / {limit}") } else { String::new() });
        measure.autosize(&mut self.window);
        let root = &mut self.window.root;
        let panel = find(root, RESERVATIONS).map_or(0, |r| r.w);
        if let Some(n) = root.find_mut("reserved_count") {
            n.rect.x = panel - n.rect.w;
        }
        if let Some(items) = lists::items_mut(root, LIST) {
            for row in &mut items.children {
                if let Some(button) = row.find_mut("free_name") {
                    button.state = if enabled { ui::skin::State::Default } else { ui::skin::State::Disabled };
                }
            }
        }
    }

    pub fn reservations_height(&self) -> i32 {
        self.window.root.find(RESERVATIONS).map_or(220, |r| r.rect.h)
    }

    fn move_costs(&mut self, parent: &str, at: (i32, i32)) {
        let root = &mut self.window.root;
        let already = root.find(parent).is_some_and(|p| p.children.iter().any(|c| &*c.name == "costs"));
        if !already
            && let Some(costs) = root.take("costs")
            && let Some(p) = root.find_mut(parent)
        {
            p.children.push(costs);
        }
        if let Some(costs) = root.find_mut("costs") {
            costs.rect.x = at.0;
            costs.rect.y = at.1;
        }
    }

    pub fn refresh(&mut self, form: &Form, texts: &Texts, measure: &mut impl Measure) {
        let blocked = form.requirements.blocking.is_some();
        let checked = !form.busy && !blocked && form.checked;
        let editable = !form.busy && !blocked;
        let window = &mut self.window;
        window.show("available_icon", checked);
        window.enable(INPUT, editable);
        window.enable("check_name", editable && !checked && form.entered.chars().count() >= form.min_length);
        window.enable("purchase_name", checked);
        window.show("check_name", !checked);
        window.show("purchase_name", checked);
        let p = form.prices;
        window.show("credit_icon", !p.credits.is_empty());
        window.show("credits", !p.credits.is_empty() || p.currency.is_empty());
        window.show("plus", !p.credits.is_empty() && !p.currency.is_empty());
        window.show("currency_icon", !p.currency.is_empty() && p.diamonds);
        window.show("currency", !p.currency.is_empty());
        let credits = if !p.credits.is_empty() {
            p.credits.clone()
        } else if p.currency.is_empty() {
            p.total.clone()
        } else {
            String::new()
        };
        window.caption("credits", credits);
        window.caption("currency", p.currency.clone());
        window.caption("name_status", form.status.clone());
        let loading = form.requirements.blocking == Some(Blocking::Loading);
        let show_requirements = blocked && !loading && !form.showing_reservations;
        let show_form = !show_requirements && !form.showing_reservations;
        window.show("requirements", show_requirements);
        window.show("name_form", show_form);
        window.show("preview", !form.showing_reservations);
        window.show(RESERVATIONS, form.showing_reservations);
        measure.autosize(window);
        let width = if show_requirements { REQUIREMENTS_WIDTH } else { FORM_WIDTH };
        let height = if show_requirements {
            self.move_costs(Requirement::Funds.container(), COSTS_IN_FUNDS);
            self.render_requirements(form.requirements, texts, &form.prices.total, measure);
            46 + find(&mut self.window.root, "requirements").map_or(0, |r| r.h)
        } else if show_form {
            self.move_costs("name_form", COSTS_IN_FORM);
            self.layout_status(measure)
        } else {
            50 + self.reservations_height()
        };
        let root = &mut self.window.root;
        root.resize(width, height);
        self.window.arrange();
    }

    fn layout_status(&mut self, measure: &mut impl Measure) -> i32 {
        let root = &mut self.window.root;
        let Some(status) = root.find("name_status") else { return WINDOW_HEIGHT };
        let grow = (measure.height(status) + STATUS_PADDING - STATUS_HEIGHT).max(0);
        set_h(root, "name_status", STATUS_HEIGHT + grow);
        set_h(root, "name_form", FORM_HEIGHT + grow);
        for (name, y) in FOOTER {
            set_y(root, name, y + grow);
        }
        WINDOW_HEIGHT + grow
    }

    fn text_height(root: &mut Node, name: &str, measure: &mut impl Measure) -> i32 {
        let Some(node) = root.find(name) else { return 0 };
        let height = measure.height(node) + 4;
        set_h(root, name, height);
        height
    }

    fn render_requirements(&mut self, requirements: &Requirements, texts: &Texts, price: &str, measure: &mut impl Measure) {
        let Some(blocking) = requirements.blocking.filter(|b| *b != Blocking::Loading) else { return };
        let (title, detail) = requirements.notice(blocking, texts, price);
        let root = &mut self.window.root;
        caption(root, "requirements_title", texts.or("avatareditor.name.requirements", "Name change requirements", &[]));
        caption(root, "notice_title", title);
        caption(root, "notice_detail", detail);
        let soft = !matches!(blocking, Blocking::Unavailable | Blocking::Banned);
        if let Some(icon) = root.find_mut("notice_icon") {
            let asset = if soft { "common_check_mark_grey" } else { "inventory_trading_trading_locked_icon" };
            icon.vars.insert("asset_uri".into(), asset.into());
        }
        for requirement in Requirement::ALL {
            if let Some(label) = requirements.label(requirement, texts)
                && let Some(l) = root.find_mut(requirement.container()).and_then(|c| c.find_mut("label"))
            {
                l.caption = label;
            }
        }
        let title_y = find(root, "requirements_title").map_or(0, |r| r.y);
        let title_h = Self::text_height(root, "requirements_title", measure);
        let notice_y = (title_y + title_h + 6).max(37);
        set_y(root, "requirement_notice", notice_y);
        let notice_title_y = find(root, "notice_title").map_or(0, |r| r.y);
        let notice_title_h = Self::text_height(root, "notice_title", measure);
        let detail_y = (notice_title_y + notice_title_h).max(23);
        set_y(root, "notice_detail", detail_y);
        let detail_h = Self::text_height(root, "notice_detail", measure);
        let notice_h = (detail_y + detail_h + 5).max(62);
        set_h(root, "requirement_notice", notice_h);
        let mut y = notice_y + notice_h + 10;
        let limit = requirements.reservation_limit();
        for requirement in Requirement::ALL {
            let name = requirement.container();
            let shown = soft && blocking != Blocking::Missing(requirement) && (requirement != Requirement::Slots || limit > 0);
            visible(root, name, shown);
            if !shown {
                continue;
            }
            let met = requirements.met(requirement);
            let costs_h = find(root, "costs").map_or(0, |r| r.h);
            let Some(container) = root.find_mut(name) else { continue };
            container.rect.y = y;
            if let Some(mark) = container.find_mut("mark") {
                let asset = if met { "common_check_mark" } else { "common_check_mark_grey" };
                mark.vars.insert("asset_uri".into(), asset.into());
            }
            let label_h = match container.find("label") {
                Some(label) => {
                    let h = measure.height(label) + 4;
                    if let Some(l) = container.find_mut("label") {
                        l.rect.h = h;
                    }
                    Some(h)
                }
                None => None,
            };
            let height = label_h.map_or(costs_h + 1, |h| h + 1).max(24);
            container.rect.h = height;
            y += height + 4;
        }
        let divider = (y - 2).max(191);
        set_y(root, "requirements_divider", divider);
        set_y(root, "manage_reserved", divider + 10);
        visible(root, "manage_reserved", requirements.reservation_count() > 0);
        set_y(root, "close_requirements", divider + 6);
        let close_h = find(root, "close_requirements").map_or(0, |r| r.h);
        set_h(root, "requirements", divider + 6 + close_h + 2);
    }

    pub fn shows_preview(&self) -> bool {
        self.window.root.find("preview").is_some_and(|preview| preview.visible)
    }

    pub fn size_of(&self, name: &str) -> (i32, i32) {
        self.window.root.find(name).map_or((0, 0), |node| (node.rect.w, node.rect.h))
    }

    pub fn shown_name(&self) -> String {
        self.window.root.find("preview_name").map(|label| label.caption.clone()).unwrap_or_default()
    }

    pub fn show_balloon(&mut self, balloon: Balloon) {
        let named = !self.shown_name().is_empty();
        visible(&mut self.window.root, CHAT_BALLOON, balloon == Balloon::Drawn);
        visible(&mut self.window.root, "name_balloon", named && balloon == Balloon::Missing);
    }

    pub fn preview(&mut self, name: &str, mut width_of: impl FnMut(&Node) -> i32) {
        let root = &mut self.window.root;
        let bubble_w = find(root, CHAT_BALLOON).map_or(0, |r| r.w);
        caption(root, "preview_name", name.to_string());
        let Some(label) = root.find("preview_name") else { return };
        let width = (width_of(label) + 14).min(bubble_w);
        if let Some(border) = root.find_mut("name_balloon") {
            border.resize(width, border.rect.h);
            border.rect.x = (bubble_w - width) >> 1;
        }
        if let Some(label) = root.find_mut("preview_name") {
            label.rect.w = width - 6;
        }
    }

    pub fn toggle_tip(&mut self, desktop: (i32, i32), measure: &mut impl Measure) -> bool {
        if self.tip.visible {
            self.tip.visible = false;
            return false;
        }
        let Some(link) = self.window.rect_of("name_rules") else { return false };
        measure.autosize(&mut self.tip);
        let root = &mut self.tip.root;
        let (Some(scroll), Some(text)) = (find(root, "about_scroll"), find(root, "about_text")) else { return false };
        let below = desktop.1 - bottom(link) - 2 * TIP_MARGIN;
        let above = link.y - 2 * TIP_MARGIN;
        let wanted = scroll.y + text.h + TIP_PADDING;
        let down = wanted <= below || below >= above;
        let height = wanted.min(TIP_MIN_HEIGHT.max(if down { below } else { above }));
        let width = root.rect.w;
        root.resize(width, height);
        set_h(root, "about_scroll", height - scroll.y - TIP_PADDING);
        let x = TIP_MARGIN.max((link.x + link.w - width).min(desktop.0 - width - TIP_MARGIN));
        let y = if down { bottom(link) + TIP_MARGIN } else { link.y - height - TIP_MARGIN };
        let direction = if down { "up" } else { "down" };
        let offset = (link.x as f32 + link.w as f32 / 2.0 - x as f32 - width as f32 / 2.0 - POINTER_SHIFT as f32).round() as i32;
        for pointer in ["up", "down", "left", "right"] {
            visible(root, pointer, pointer == direction);
        }
        if let Some(pointer) = root.find_mut(direction) {
            pointer.rect.x = width / 2 + offset;
        }
        self.tip.origin = (x, y);
        self.tip.visible = true;
        self.tip.arrange();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedSizes;

    impl Measure for FixedSizes {
        fn height(&mut self, node: &Node) -> i32 {
            node.rect.h
        }

        fn autosize(&mut self, _window: &mut Window) {}
    }

    #[test]
    fn reserved_names_are_stacked_in_the_list_with_its_spacing() {
        let named = |name: &str, rect: Rect| Node { name: name.into(), rect, ..Node::default() };
        let items = Node {
            kind: "itemlist_vertical".into(),
            tags: vec!["_ITEMLIST".into()],
            params: ui::param::H_STRETCH | ui::param::V_STRETCH,
            vars: [("spacing".into(), "1".into())].into_iter().collect(),
            ..named("items", Rect::new(0, 0, 448, 78))
        };
        let list = Node { children: vec![items], ..named(LIST, Rect::new(1, 58, 448, 78)) };
        let parts = [
            named("reserved_help", Rect::new(0, 30, 448, 20)),
            named("reserved_empty", Rect::new(0, 60, 448, 17)),
            named("names_background", Rect::new(0, 57, 450, 80)),
            list,
            named("back_reservations", Rect::new(0, 150, 60, 22)),
        ];
        let panel = Node { children: parts.into(), ..named(RESERVATIONS, Rect::new(0, 0, 450, 200)) };
        let row = named(ROW, Rect::new(0, 0, 432, 26));
        let mut view = PaidView { window: Window::new(panel), tip: Window::new(Node::default()), row };
        let names: Vec<NameReservation> = (1..=5).map(|id| NameReservation { id, name: format!("Pixel{id}") }).collect();
        view.render_reservations(&names, "Release", &mut FixedSizes);
        let items = lists::items(&view.window.root, LIST).unwrap();
        assert_eq!(items.children.iter().map(|row| row.rect.y).collect::<Vec<_>>(), [0, 27, 54, 81, 108]);
        assert!(items.children.iter().all(|row| row.rect.w == 448));
        assert_eq!((items.rect.h, items.extent), (107, 134));
    }

    #[test]
    fn clicks_resolve_rows_by_reservation_id() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", RESERVATIONS, LIST, "reservation_7", "free_name"])), Some(Click::Release(7)));
        assert_eq!(classify(&path(&["", "name_form", "name_field", INPUT])), Some(Click::Input));
        assert_eq!(classify(&path(&["", "requirements", "close_requirements"])), Some(Click::Close));
    }
}
