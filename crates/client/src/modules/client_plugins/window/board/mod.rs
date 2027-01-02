mod fields;
mod lines;
mod popup;
mod slots;
mod sorting;
mod spin;

use std::collections::{BTreeMap, BTreeSet};

use plugins::color::Color;
use plugins::keys::Shortcut;
use plugins::ui::{Change, Kind, Part, PartValue, Scrollbar, Style, Touch, Widget};
use render::Quad;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::scrollbar::Range;
use ui::skin::{Rect, State as Look};
use ui::window::Window;

use self::fields::{Draft, Marked, fields};
use self::lines::Lines;
use self::popup::Popup;
use self::slots::Lifted;
use self::sorting::Sorting;
use self::spin::Spin;
use super::accent::Accent;
use super::coat::Coat;
use super::canvas::{Canvases, Reply, take_drawings};
use super::clothes::Clothes;
use super::letters::Ground;
use super::markup::{BODY, OWNER, ROWS, SCROLL, USUAL_FRAME, scroll_name};
use super::measures::Measures;
use super::names::Name;
use super::page::Page;
use super::pictures::{Pictures, Subject};
use super::seat::Seat;
use super::popover::{hanging, right_clicks, without_popups};
use super::search_menu::{self, Search};
use super::strip::{Joint, Lean, Tips, title_of};
use super::elements::style;
use super::tidy::{take_styles, take_submits};
use super::tabs::ASIDE_LIST;
use super::paints::{self, Paints};
use super::{page, palette};
use crate::host::{Ctx, Event, Focus, Frame, State};
use crate::modules::client_plugins::NAME;
use crate::modules::client_plugins::cover::Cover;
use crate::modules::client_plugins::manager::texts;
use crate::widgets::slider;
use crate::windows::{WindowPainter, disable_section, drop_list, lists};

const BUTTONS: [&str; 2] = ["button", "button_thick"];
const AT_THE_END: i32 = i32::MAX / 2;
const NEAR_THE_END: i32 = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Touched(Touch),
    Asked { question: String, touch: Touch },
    Left(Touch),
}

pub struct Painted<'b> {
    pub pictures: Vec<(&'b str, &'b [Quad])>,
    pub prints: Vec<(&'b str, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Same,
    New,
}

pub trait Places {
    fn rect_of(&self, name: &str) -> Option<Rect>;
    fn node_of(&self, name: &str) -> Option<&Node>;
}

impl Places for Window {
    fn rect_of(&self, name: &str) -> Option<Rect> {
        Window::rect_of(self, name)
    }

    fn node_of(&self, name: &str) -> Option<&Node> {
        self.root.find(name)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Hanging<'w> {
    pub id: u32,
    pub from: Option<u32>,
    pub inside: &'w [Widget],
}

struct Sliding {
    id: u32,
    track: Rect,
    knob: i32,
}

pub struct Board {
    seat: Seat,
    is_bar: bool,
    widgets: Vec<Widget>,
    fields: Vec<u32>,
    right_clicks: Vec<(u32, u32)>,
    pictures: Pictures,
    canvases: Canvases,
    pages: Vec<(u32, Page)>,
    popup: Option<Popup>,
    sliding: Option<Sliding>,
    typed: String,
    draft: Option<Draft>,
    finished: Option<Touch>,
    spin: Option<Spin>,
    lifted: Option<Lifted>,
    target: Option<u32>,
    is_pulled_out: bool,
    over_field: Option<u32>,
    marked: Marked,
    lists_at_top: BTreeSet<u32>,
    sorting: Option<Sorting>,
    lines: Lines,
    submits: BTreeSet<u32>,
    styles: BTreeMap<u32, Style>,
    clothes: Clothes,
}

fn rows_of(items: &Node) -> &[Node] {
    items.children.first().map_or(&[], |rows| rows.children.as_slice())
}

fn first_name(node: &Node) -> Option<&str> {
    if node.name.is_empty() { node.children.iter().find_map(first_name) } else { Some(&node.name) }
}

fn last_row_seen(items: &Node) -> Option<(String, i32)> {
    let bottom = items.scroll + items.rect.h;
    let mut seen = rows_of(items).iter().filter(|row| row.rect.y < bottom && row.rect.y + row.rect.h > items.scroll).rev();
    seen.find_map(|row| Some((first_name(row)?.to_owned(), row.rect.y - items.scroll)))
}

fn is_scrolled_up(items: &Node) -> bool {
    let range = Range::of(items);
    range.scroll + NEAR_THE_END < range.max()
}

fn visit<'a>(widgets: &'a [Widget], each: &mut impl FnMut(&'a Widget)) {
    for widget in widgets {
        each(widget);
        visit(widget.kind.inside(), each);
    }
}

fn parts(widget: &Widget) -> &[Part] {
    if let Kind::View { parts, .. } = &widget.kind { parts } else { &[] }
}

fn asks_for_a_password<'v>(widgets: &[Widget], view: impl Fn(&str) -> Option<&'v str>) -> bool {
    let mut is_asked = false;
    visit(widgets, &mut |widget| {
        is_asked |= match &widget.kind {
            Kind::Input { is_secret, .. } => *is_secret,
            Kind::View { file, .. } => view(file).is_some_and(|html| html.to_ascii_lowercase().contains("password")),
            _ => false,
        };
    });
    is_asked
}

fn room_below(root: &Node) -> i32 {
    let Some(list) = lists::items(root, SCROLL).or_else(|| root.find(SCROLL)) else { return 0 };
    list.find(ROWS).map_or(0, |rows| list.rect.h - rows.rect.h)
}

fn settle(node: &mut Node) {
    node.params |= PARENT_CONTEXT;
    if BUTTONS.contains(&&*node.kind) {
        node.width_limits = (node.rect.w, node.rect.w);
    }
    node.children.iter_mut().for_each(settle);
}

fn stepped(position: f32, least: f64, most: f64, step: f64) -> f64 {
    let value = least + f64::from(position) * (most - least);
    let value = if step > 0.0 { least + ((value - least) / step).round() * step } else { value };
    value.clamp(least.min(most), most.max(least))
}

fn tips(state: &State) -> Tips<'static> {
    let texts = texts(state);
    Tips { fold: texts.fold_bar, turn: texts.turn_bar }
}

impl Board {
    pub fn new() -> Self {
        Self {
            seat: Seat::take(),
            is_bar: false,
            widgets: Vec::new(),
            fields: Vec::new(),
            right_clicks: Vec::new(),
            pictures: Pictures::default(),
            canvases: Canvases::default(),
            pages: Vec::new(),
            popup: None,
            sliding: None,
            typed: String::new(),
            draft: None,
            finished: None,
            spin: None,
            lifted: None,
            target: None,
            is_pulled_out: false,
            over_field: None,
            marked: Marked::default(),
            lists_at_top: BTreeSet::new(),
            sorting: None,
            lines: Lines::default(),
            submits: BTreeSet::new(),
            styles: BTreeMap::new(),
            clothes: Clothes::default(),
        }
    }

    pub fn show(&mut self, ctx: &mut Ctx, plugin: &Cover, mut widgets: Vec<Widget>) -> Layout {
        self.submits = take_submits(&mut widgets);
        let drawings = take_drawings(&mut widgets);
        let styles = take_styles(&mut widgets);
        let is_same = self.widgets == widgets && self.styles == styles;
        self.styles = styles;
        let layout = if is_same { Layout::Same } else { Layout::New };
        if layout == Layout::New {
            self.fill(ctx, plugin, widgets);
        }
        self.canvases.show(plugin, drawings, ctx.state.ui.time);
        layout
    }

    pub fn fades_on(&self) -> Vec<u32> {
        let mut values = Vec::new();
        visit(&self.widgets, &mut |widget| {
            if let Kind::Fade(value) = widget.kind {
                values.push(value);
            }
        });
        values
    }

    fn fill(&mut self, ctx: &mut Ctx, plugin: &Cover, widgets: Vec<Widget>) {
        self.widgets = widgets;
        self.pictures.clear();
        self.pictures.put(OWNER.to_owned(), Subject::Owner, true);
        self.pages.clear();
        self.lines.clear();
        let (pictures, pages) = (&mut self.pictures, &mut self.pages);
        visit(&self.widgets, &mut |widget| {
            pictures.show(widget);
            for image in paints::images(&widget.kind) {
                pictures.put(paints::name_of(image), Subject::Image(image.to_owned().into()), true);
            }
            if let Kind::View { file, parts } = &widget.kind {
                let html = plugin.package().view(file);
                match html.map(|html| page::compose(ctx.state, html, parts, plugin)) {
                    Some(Ok(page)) => pages.push((widget.id, page)),
                    Some(Err(e)) => log::warn!("the view {file} of plugin {} cannot be shown: {e}", plugin.about().id),
                    None => log::warn!("plugin {} has no views/{file}", plugin.about().id),
                }
            }
        });
        for image in paints::images_of(self.styles.values()) {
            self.pictures.put(paints::name_of(image), Subject::Image(image.to_owned().into()), true);
        }
        let mut clothes = Vec::new();
        visit(&self.widgets, &mut |widget| {
            if matches!(widget.kind, Kind::Garments { .. } | Kind::GarmentColors { .. }) {
                clothes.push(widget);
            }
        });
        self.clothes.show(ctx.state, &clothes);
        self.forget_rows();
        self.right_clicks = right_clicks(&self.widgets);
        self.fields = fields(&self.widgets).iter().map(|field| field.id).collect();
    }

    fn compose(
        &self,
        ctx: &mut Ctx,
        plugin: &Cover,
        ground: Ground,
        write: impl Fn(&mut Measures, &[Widget]) -> Vec<markup::html::Element>,
    ) -> Option<Node> {
        let node = self.compose_with(ctx, plugin, ground, 0, &write)?;
        let room_below = if self.can_stretch() { room_below(&node) } else { 0 };
        if room_below > 0 { self.compose_with(ctx, plugin, ground, room_below, &write) } else { Some(node) }
    }

    fn can_stretch(&self) -> bool {
        let mut can_stretch = self.pages.iter().any(|(_, page)| page.shape().is_high);
        visit(&self.widgets, &mut |widget| {
            can_stretch |= matches!(&widget.kind, Kind::Canvas(look) if look.is_stretched)
                || matches!(&widget.kind, Kind::ListFill { .. });
        });
        can_stretch
    }

    fn compose_with(
        &self,
        ctx: &mut Ctx,
        plugin: &Cover,
        ground: Ground,
        room_below: i32,
        write: &impl Fn(&mut Measures, &[Widget]) -> Vec<markup::html::Element>,
    ) -> Option<Node> {
        let boot = ctx.state.boot.clone()?;
        let picture = |file: &str| plugin.images().size(file);
        let view = |id: u32| self.pages.iter().find(|(page, _)| *page == id).map(|(_, page)| page.shape());
        let mut measures = Measures {
            ui: &boot.content.ui,
            text: &mut ctx.state.text,
            picture: &picture,
            view: &view,
            is_part: false,
            is_bare: false,
            is_in_card: false,
            held: self.right_clicks.iter().map(|&(held, _)| held).collect(),
            ground,
            coat: self.coat(),
            accent: self.accent(),
            bar: self.bar(),
            paints: Paints::default(),
            styles: &self.styles,
            tab_style: self.tab_style(),
            room_below,
        };
        let mut elements = write(&mut measures, &self.widgets);
        elements.extend(self.accent().css(ground).map(|css| style(&css)));
        let paints = std::mem::take(&mut measures.paints);
        match ctx.state.views.compose(elements, &boot.content.ui, &mut ctx.state.text) {
            Ok(mut root) => {
                paints.dress(&mut root);
                self.dress(&mut root);
                self.write_fields(ctx, &mut root);
                Some(root)
            }
            Err(e) => {
                log::warn!("a view of plugin {} cannot be shown: {e}", plugin.about().id);
                None
            }
        }
    }

    fn title(&self, plugin: &Cover, title: &str) -> String {
        let name = plugin.name();
        let is_told = title.contains(name) || !asks_for_a_password(&self.widgets, |file| plugin.package().view(file));
        if is_told { title.to_owned() } else { format!("{name}: {title}") }
    }

    fn frame_color(&self) -> Option<Color> {
        let mut chosen = None;
        visit(&self.widgets, &mut |widget| {
            if let Kind::Frame(color) = &widget.kind {
                chosen = Some(*color);
            }
        });
        chosen
    }

    fn accent(&self) -> Accent {
        let mut chosen = None;
        visit(&self.widgets, &mut |widget| {
            if let Kind::Accent(color) = &widget.kind {
                chosen = Some(*color);
            }
        });
        Accent::of(chosen)
    }

    fn tab_style(&self) -> Option<&Style> {
        let mut chosen = None;
        visit(&self.widgets, &mut |widget| {
            if let Kind::TabStyle(style) = &widget.kind {
                chosen = Some(&**style);
            }
        });
        chosen
    }

    fn bar(&self) -> Scrollbar {
        let mut chosen = Scrollbar::new();
        visit(&self.widgets, &mut |widget| {
            if let Kind::Scrollbar(bar) = &widget.kind {
                chosen = (**bar).clone();
            }
        });
        chosen
    }

    pub fn be_a_bar(&mut self) {
        self.is_bar = true;
    }

    fn coat(&self) -> Coat {
        Coat::of(self.is_bar.then(|| self.frame_color()).flatten())
    }

    pub fn is_a_tab(&self, id: u32) -> bool {
        self.widgets.iter().any(|widget| widget.id == id && matches!(widget.kind, Kind::Group { .. }))
    }

    pub fn right_click(&self, path: Option<&[String]>, is_on_the_tab: impl Fn(u32) -> bool) -> Option<Outcome> {
        let held = path.and_then(Name::held);
        let mut asked = self.right_clicks.iter().filter(|(of, _)| held == Some(*of) || (self.is_a_tab(*of) && is_on_the_tab(*of)));
        let touch = asked.next().map(|&(_, id)| Outcome::Touched(Touch { id, change: Change::Clicked }));
        self.right_click_slot(path).or(touch)
    }

    pub fn hanging(&self) -> Option<Hanging<'_>> {
        hanging(&self.widgets)
    }

    pub fn hanging_popup(&self, ctx: &mut Ctx, plugin: &Cover, shape: Option<((i32, i32), Joint)>) -> Option<Node> {
        let inside = self.hanging()?.inside;
        self.compose(ctx, plugin, Ground::Card, |measures, _| measures.popup(inside, shape))
    }

    pub fn frame(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, size: (i32, Option<i32>)) -> Option<Node> {
        let title = &self.title(plugin, title);
        let color = self.frame_color().map(Color::number).or(self.accent().own_face()).unwrap_or(USUAL_FRAME);
        self.compose(ctx, plugin, Ground::Window, |measures, widgets| measures.window((title, color), size, &without_popups(widgets)))
    }

    pub fn question(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, width: i32) -> Option<Node> {
        self.compose(ctx, plugin, Ground::Window, |measures, widgets| measures.question(title, width, widgets))
    }

    pub fn strip(&self, ctx: &mut Ctx, plugin: &Cover) -> Option<Node> {
        let tips = tips(ctx.state);
        self.compose(ctx, plugin, Ground::Card, |measures, widgets| measures.quick_bar(&without_popups(widgets), tips))
    }

    pub fn upright_strip(&self, ctx: &mut Ctx, plugin: &Cover, lean: Lean) -> Option<Node> {
        let tips = tips(ctx.state);
        let loose = self.compose(ctx, plugin, Ground::Card, |measures, widgets| measures.loose_upright_bar(&without_popups(widgets), tips))?;
        let size = (loose.rect.w, loose.rect.h);
        self.compose(ctx, plugin, Ground::Card, |measures, widgets| measures.upright_bar(&without_popups(widgets), tips, size, lean))
    }

    pub fn folded(&self, ctx: &mut Ctx, plugin: &Cover, title: &str) -> Option<Node> {
        self.compose(ctx, plugin, Ground::Card, |measures, _| measures.folded_bar(title))
    }

    pub fn title_above(&self, ctx: &mut Ctx, plugin: &Cover) -> Option<Node> {
        let title = title_of(&self.widgets)?;
        self.compose(ctx, plugin, Ground::Card, |measures, _| measures.title_above(title))
    }

    pub fn card(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, width: i32) -> Option<Node> {
        let title = &self.title(plugin, title);
        self.compose(ctx, plugin, Ground::Card, |measures, widgets| measures.card(title, &without_popups(widgets), width))
    }

    pub fn inlay(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, width: i32) -> Option<Node> {
        let title = &self.title(plugin, title);
        self.compose(ctx, plugin, Ground::Card, |measures, widgets| measures.inlay(title, &without_popups(widgets), width))
    }

    pub fn section(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, size: (i32, Option<i32>)) -> Option<Node> {
        let title = &self.title(plugin, title);
        self.compose(ctx, plugin, Ground::Window, |measures, widgets| measures.section(title, &without_popups(widgets), size))
    }

    pub fn body(&self, ctx: &mut Ctx, plugin: &Cover, width: i32) -> Option<Node> {
        self.compose(ctx, plugin, Ground::Window, |measures, widgets| measures.body(widgets, width))
    }

    fn dress(&self, root: &mut Node) {
        for (id, page) in &self.pages {
            if let Some(node) = root.find_mut(&Name::View(*id).to_string()) {
                let mut inside = page.node.clone();
                inside.resize(node.rect.w, node.rect.h);
                node.children = vec![inside];
            }
        }
        visit(&self.widgets, &mut |widget| {
            let id = widget.id;
            match &widget.kind {
                Kind::Toggle { is_on: true, .. } => {
                    if let Some(node) = root.find_mut(&Name::Widget(id).to_string()) {
                        node.state = Look::Selected;
                    }
                }
                Kind::Choice { chosen: Some(chosen), .. } => {
                    if let Some(node) = root.find_mut(&Name::Widget(id).to_string()) {
                        ui::dropmenu::select(node, *chosen as usize);
                    }
                }
                Kind::Radio { chosen: Some(chosen), .. } => {
                    let dot = root.find_mut(&Name::Option(id, *chosen).to_string()).and_then(|option| option.children.first_mut());
                    if let Some(dot) = dot {
                        dot.state = Look::Selected;
                    }
                }
                Kind::Slider { value, least, most, .. } => {
                    if let Some(node) = root.find_mut(&Name::Slide(id).to_string()) {
                        slider::place(node, ((value - least) / (most - least).max(f64::EPSILON)) as f32);
                    }
                }
                _ => {}
            }
            if !widget.is_enabled {
                let names = [Name::Widget(id), Name::Slide(id), Name::Field(id)];
                for name in names {
                    if let Some(node) = root.find_mut(&name.to_string()) {
                        disable_section(node, true);
                    }
                }
            }
        });
        if let Some(body) = root.find_mut(BODY) {
            settle(body);
        }
        self.clothes.fill(root);
    }

    pub fn keep_scroll(old: &mut Node, new: &mut Node, widgets: &Board) {
        let mut names = vec![scroll_name(&without_popups(&widgets.widgets)), ASIDE_LIST.to_owned()];
        let mut from_bottom = Vec::new();
        visit(&widgets.widgets, &mut |widget| match widget.kind {
            Kind::List { .. } | Kind::Across(_) | Kind::Table(_) | Kind::Garments { .. } | Kind::GarmentColors { .. } => {
                names.push(Name::Rows(widget.id).to_string());
            }
            Kind::ListFromBottom { .. } => from_bottom.push(Name::Rows(widget.id).to_string()),
            Kind::ListFill { is_from_bottom: true, .. } => from_bottom.push(Name::Rows(widget.id).to_string()),
            Kind::ListFill { is_from_bottom: false, .. } => names.push(Name::Rows(widget.id).to_string()),
            _ => {}
        });
        for name in names {
            let scroll = lists::items_mut(old, &name).map(|items| items.scroll).filter(|&scroll| scroll > 0);
            if let (Some(scroll), Some(items)) = (scroll, lists::items_mut(new, &name)) {
                items.scroll = scroll;
            }
        }
        for name in from_bottom {
            let was = lists::items_mut(old, &name).map(|items| Range::of(items));
            let scroll = was.filter(|range| range.scroll + NEAR_THE_END < range.max()).map_or(AT_THE_END, |range| range.scroll);
            if let Some(items) = lists::items_mut(new, &name) {
                items.scroll = scroll;
            }
        }
    }

    fn lists_from_bottom(&self) -> Vec<u32> {
        let mut found = Vec::new();
        visit(&self.widgets, &mut |widget| {
            if matches!(widget.kind, Kind::ListFromBottom { .. } | Kind::ListFill { is_from_bottom: true, .. }) {
                found.push(widget.id);
            }
        });
        found
    }

    pub fn keep_rows_in_place(old: &Node, new: &mut Node, widgets: &Board) -> bool {
        let mut is_moved = false;
        for id in widgets.lists_from_bottom() {
            let name = Name::Rows(id).to_string();
            let Some(was) = lists::items(old, &name).filter(|items| is_scrolled_up(items)) else {
                continue;
            };
            let Some((row, offset)) = last_row_seen(was) else { continue };
            let Some(items) = lists::items_mut(new, &name) else { continue };
            let Some(top) = rows_of(items).iter().find(|candidate| candidate.find(&row).is_some()).map(|found| found.rect.y) else {
                continue;
            };
            let scroll = (top - offset).clamp(0, Range::of(items).max());
            is_moved |= scroll != items.scroll;
            items.scroll = scroll;
        }
        is_moved
    }

    pub fn reached_top(&mut self, root: &Node) -> Option<Touch> {
        let at_top: BTreeSet<u32> = self
            .lists_from_bottom()
            .into_iter()
            .filter(|id| lists::items(root, &Name::Rows(*id).to_string()).is_some_and(|items| items.scroll <= 0 && items.extent > items.rect.h))
            .collect();
        let arrived = at_top.difference(&self.lists_at_top).next().copied();
        self.lists_at_top = at_top;
        arrived.map(|id| Touch { id, change: Change::Clicked })
    }

    fn find(&self, id: u32) -> Option<&Widget> {
        let mut found = None;
        visit(&self.widgets, &mut |widget| {
            if widget.id == id {
                found = Some(widget);
            }
        });
        found
    }

    fn slide(&self, x: i32) -> Option<Outcome> {
        let Sliding { id, track, knob } = self.sliding.as_ref()?;
        let Kind::Slider { least, most, step, value, .. } = &self.find(*id)?.kind else { return None };
        let new = stepped(slider::position(track.x, track.w, *knob, x), *least, *most, *step);
        (new != *value).then_some(Outcome::Touched(Touch { id: *id, change: Change::Number(new) }))
    }

    pub fn key(&self, shortcut: Shortcut) -> Option<Touch> {
        let mut found = None;
        visit(&self.widgets, &mut |widget| {
            if matches!(widget.kind, Kind::Key(known) if known == shortcut) && widget.is_enabled {
                found.get_or_insert(widget.id);
            }
        });
        found.map(|id| Touch { id, change: Change::Key })
    }

    pub fn has_canvases(&self) -> bool {
        !self.canvases.is_empty()
    }

    pub fn follow_canvas(
        &mut self,
        ctx: &mut Ctx,
        event: &Event,
        path: Option<&[String]>,
        rect_of: impl Fn(u32) -> Option<Rect>,
    ) -> Option<Reply> {
        let under = path.and_then(Name::touched).and_then(|name| match name {
            Name::Widget(id) if self.canvases.has(id) => Some((id, rect_of(id)?)),
            _ => None,
        });
        self.canvases.follow(ctx.state, event, under, rect_of)
    }

    pub fn measure(&mut self, ctx: &mut Ctx, root: &Node, ground: Ground) {
        self.canvases.measure(root);
        self.lay_lines(ctx, root, ground);
    }

    pub fn turns_cursor(&mut self) -> bool {
        self.canvases.turns_cursor()
    }

    pub fn watch_clothes(&mut self, root: &Node) {
        self.clothes.watch(root);
    }

    pub fn point_at_canvases(&self, root: &mut Node) {
        self.canvases.point(root);
    }

    pub fn press(&mut self, places: &dyn Places, path: &[String], (x, y): (i32, i32)) -> Option<Outcome> {
        let id = match Name::touched(path)? {
            Name::Slide(id) => id,
            Name::Option(id, arrow) => {
                self.hold(id, arrow);
                return None;
            }
            Name::Grip(id, row) => {
                self.hold_row(places, (id, row), y);
                return None;
            }
            _ => return None,
        };
        if !self.find(id)?.is_enabled {
            return None;
        }
        let area = Name::Slide(id).to_string();
        let (at, node) = (places.rect_of(&area)?, places.node_of(&area)?);
        let (track, knob) = (node.find(slider::TRACK)?.rect, node.find(slider::KNOB)?.rect.w);
        self.sliding = Some(Sliding { id, track: Rect::new(at.x + track.x, at.y + track.y, track.w, track.h), knob });
        self.slide(x)
    }

    pub fn follow(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Outcome> {
        match *event {
            Event::Hover { x, .. } => return self.slide(x as i32),
            Event::Release { y, .. } => {
                self.sliding = None;
                self.let_go();
                return self.leave_row(y as i32);
            }
            Event::Click { x, y } => {
                let popup = self.popup.take()?;
                if popup.holds(x as i32, y as i32) {
                    self.popup = Some(popup);
                    return None;
                }
                return popup.picked(x as i32, y as i32).map(Outcome::Touched);
            }
            Event::Submit { ref focus } if focus.is(NAME, search_menu::FIELD) => {
                ctx.state.focus = None;
                let Some(Popup::Search { id, search, .. }) = self.popup.take() else { return None };
                return search.first().map(|index| Outcome::Touched(Touch { id, change: Change::Picked(index as u32) }));
            }
            Event::Cancel { ref focus } if focus.is(NAME, search_menu::FIELD) => {
                ctx.state.focus = None;
                self.popup = None;
            }
            Event::Submit { ref focus } if self.takes_enter(ctx) => {
                let id = self.focused(ctx)?;
                self.typed.clone_from(&focus.text);
                return Some(Outcome::Touched(Touch { id, change: Change::Submitted(focus.text.clone()) }));
            }
            Event::Submit { ref focus } | Event::Cancel { ref focus } if self.owns(focus) => {
                if matches!(event, Event::Cancel { .. }) {
                    self.draft = None;
                }
                ctx.state.focus = None;
            }
            Event::FocusNext { owner: NAME, field, backward } => {
                let at = self.seat.index(field)?;
                let next = if backward { at.checked_sub(1) } else { Some(at + 1) };
                if let Some(&id) = next.and_then(|next| self.fields.get(next)) {
                    self.focus(ctx, id);
                }
            }
            _ => {}
        }
        None
    }

    pub fn has_popup(&self) -> bool {
        self.popup.is_some()
    }


    fn open_menu(&mut self, ctx: &mut Ctx, places: &dyn Places, id: u32) {
        let name = Name::Widget(id).to_string();
        let (Some(node), Some(rect), Some(boot)) = (places.node_of(&name), places.rect_of(&name), ctx.state.boot.clone()) else { return };
        if node.items.is_empty() {
            return;
        }
        let selected = ui::dropmenu::selection(node);
        if node.items.len() >= search_menu::SEARCHED_FROM {
            let search = Search::new(node.clone(), rect, selected);
            if let Some(window) = search.window(ctx) {
                ctx.state.focus = Some(Focus::new(NAME, search_menu::FIELD, ""));
                self.popup = Some(Popup::Search { id, window, search: Box::new(search) });
            }
            return;
        }
        let window = drop_list(&boot.content.ui, &mut ctx.state.text, node, rect, selected, ctx.state.ui.desktop);
        self.popup = Some(Popup::Menu { id, window });
    }

    pub fn searching(&self) -> Option<&str> {
        if let Some(Popup::Search { search, .. }) = &self.popup { Some(search.text()) } else { None }
    }

    pub fn click(&mut self, ctx: &mut Ctx, places: &dyn Places, path: &[String]) -> Option<Outcome> {
        let clicked = |id| Touch { id, change: Change::Clicked };
        match Name::touched(path)? {
            Name::Field(id) => {
                if self.focused(ctx) != Some(id) {
                    self.focus(ctx, id);
                }
                None
            }
            Name::Option(id, index) => {
                self.find(id).filter(|widget| widget.is_enabled && !matches!(widget.kind, Kind::Number { .. }))?;
                let change = self.clothes.picked(id, index).map_or(Change::Picked(index), Change::Worn);
                Some(Outcome::Touched(Touch { id, change }))
            }
            Name::Widget(id) => {
                let part = self.widgets_part(id);
                let Some(widget) = self.find(id) else {
                    let part = part?;
                    if matches!(part.value, PartValue::Picked { .. }) {
                        self.open_menu(ctx, places, id);
                        return None;
                    }
                    if matches!(part.value, PartValue::Canvas(_)) {
                        return None;
                    }
                    return Some(Outcome::Touched(clicked(id)));
                };
                if !widget.is_enabled {
                    return None;
                }
                match &widget.kind {
                    Kind::Slot(_) => self.click_slot(ctx, id),
                    Kind::Rich(_) => self.click_line(id, places.rect_of(&Name::Widget(id).to_string()), ctx.state.ui.mouse),
                    Kind::Input { .. } => {
                        self.focus(ctx, id);
                        None
                    }
                    Kind::Button { question, .. } | Kind::DressedButton { question, .. } if !question.is_empty() => {
                        Some(Outcome::Asked { question: question.clone(), touch: clicked(id) })
                    }
                    Kind::Choice { .. } => {
                        self.open_menu(ctx, places, id);
                        None
                    }
                    Kind::Color { .. } => {
                        let window = palette::open(ctx, places.rect_of(&Name::Widget(id).to_string())?)?;
                        self.popup = Some(Popup::Palette { id, window });
                        None
                    }
                    Kind::Text { .. } | Kind::ItalicText { .. } | Kind::Code(_) | Kind::Progress { .. } | Kind::Canvas(_) | Kind::Key(_) => None,
                    _ => Some(Outcome::Touched(clicked(id))),
                }
            }
            Name::Slide(_) | Name::Picture(_) | Name::TabIcon(..) | Name::Rows(_) | Name::View(_) | Name::Held(_) | Name::Grip(..) | Name::Sorted(..) | Name::Clothes(_) => None,
        }
    }

    fn widgets_part(&self, id: u32) -> Option<Part> {
        let mut found = None;
        visit(&self.widgets, &mut |widget| {
            if let Some(part) = parts(widget).iter().find(|part| part.id == id) {
                found = Some(part.clone());
            }
        });
        found.filter(|part| part.is_enabled && part.is_shown)
    }

    pub fn paint(&mut self, ctx: &mut Ctx, plugin: &Cover) -> Painted<'_> {
        for file in self.pages.iter().flat_map(|(_, page)| &page.images) {
            plugin.images().texture(&mut ctx.state.assets, plugin.package(), file);
        }
        self.pictures.draw(ctx.state, plugin);
        self.canvases.paint(ctx.state, plugin);
        self.lines.paint(&mut ctx.state.text);
        self.clothes.paint(ctx.state);
        let pictures = self.pictures.bitmaps().chain(self.canvases.bitmaps()).chain(self.lines.bitmaps()).chain(self.clothes.bitmaps());
        Painted { pictures: pictures.collect(), prints: self.canvases.prints().collect() }
    }

    pub fn draw_popup(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(Popup::Search { window, search, .. }) = &mut self.popup
            && let Some(text) = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, search_menu::FIELD)).map(|focus| focus.text.clone())
            && search.typed(&text)
            && let Some(found) = search.window(ctx)
        {
            *window = found;
        }
        let Some(popup) = &mut self.popup else { return };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(popup.window_mut(), &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use plugin_host::{About, Package};
    use plugins::ui::{Memory, Ui};

    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;

    #[test]
    fn a_field_for_a_password_is_found_wherever_it_is() {
        let widget = |kind| Widget::new(1, kind);
        let field = |is_secret| {
            let [label, value, placeholder] = [(); 3].map(|()| String::new());
            widget(Kind::Input { label, value, placeholder, longest: 0, lines: 1, is_secret })
        };
        let view = |file: &'static str| widget(Kind::View { file: file.into(), parts: Vec::new() });
        let asks = |widgets: &[Widget]| {
            asks_for_a_password(widgets, |file| Some(if file == "login.html" { "<input type='PASSWORD'/>" } else { "<input/>" }))
        };
        assert!(asks(&[widget(Kind::Row(vec![field(true)]))]) && asks(&[view("login.html")]));
        assert!(!asks(&[field(false), view("card.html")]));
    }

    #[test]
    fn what_is_drawn_in_a_canvas_does_not_build_the_window_again() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let plugin = Cover::new(Package::empty(About::default()), "en");
        let drawn = |radius: u32, width: u32| {
            Ui::draw(&mut Memory::default(), None, |ui| _ = ui.canvas(width, 100, |draw| _ = draw.circle((50, 50), radius)))
        };
        let mut board = Board::new();
        assert_eq!(board.show(&mut ctx, &plugin, drawn(5, 100)), Layout::New);
        assert!(board.has_canvases(), "it is seen from the first frame");
        assert_eq!(board.show(&mut ctx, &plugin, drawn(9, 100)), Layout::Same);
        assert_eq!(board.show(&mut ctx, &plugin, drawn(9, 120)), Layout::New);
    }

    fn log_with(rows: Vec<Node>, scroll: i32) -> Node {
        let rows = Node { children: rows, ..Node::default() };
        let items =
            Node { tags: vec!["_ITEMLIST".into()], rect: Rect::new(0, 0, 200, 100), extent: 400, scroll, children: vec![rows], ..Node::default() };
        Node { children: vec![Node { name: Name::Rows(3).to_string().into(), children: vec![items], ..Node::default() }], ..Node::default() }
    }

    fn log_board() -> Board {
        Board { widgets: vec![Widget::new(3, Kind::ListFromBottom { height: 100, rows: Vec::new() })], ..Board::new() }
    }

    #[test]
    fn rows_put_above_a_list_from_the_bottom_leave_the_one_being_read_in_its_place() {
        let row = |number: i32, y: i32| Node { name: format!("row{number}").into(), rect: Rect::new(0, y, 200, 20), ..Node::default() };
        let old = log_with((0..20).map(|number| row(number, number * 20)).collect(), 45);
        let mut new = log_with((0..30).map(|at| row(at - 10, at * 20)).collect(), 45);
        assert!(Board::keep_rows_in_place(&old, &mut new, &log_board()));
        assert_eq!(lists::items(&new, &Name::Rows(3).to_string()).map(|items| items.scroll), Some(245));
    }

    #[test]
    fn a_list_from_the_bottom_tells_once_that_the_player_reached_its_top() {
        let mut board = log_board();
        let top = Some(Touch { id: 3, change: Change::Clicked });
        assert_eq!(board.reached_top(&log_with(Vec::new(), 120)), None);
        assert_eq!(board.reached_top(&log_with(Vec::new(), 0)), top);
        assert_eq!(board.reached_top(&log_with(Vec::new(), 0)), None, "it is told once");
        assert_eq!(board.reached_top(&log_with(Vec::new(), 30)), None);
        assert_eq!(board.reached_top(&log_with(Vec::new(), 0)), top, "and again after the player left the top");
    }

    #[test]
    fn a_list_from_the_bottom_follows_its_end_until_the_player_scrolls_up() {
        const LOG: u32 = 3;
        let board = Board { widgets: vec![Widget::new(LOG, Kind::ListFromBottom { height: 100, rows: Vec::new() })], ..Board::new() };
        let tree = |scroll| {
            let items = Node { tags: vec!["_ITEMLIST".into()], rect: Rect::new(0, 0, 200, 100), extent: 400, scroll, ..Node::default() };
            let list = Node { name: Name::Rows(LOG).to_string().into(), children: vec![items], ..Node::default() };
            Node { children: vec![list], ..Node::default() }
        };
        let kept = |old: Option<i32>| {
            let mut old = old.map_or_else(Node::default, tree);
            let mut new = tree(0);
            Board::keep_scroll(&mut old, &mut new, &board);
            lists::items_mut(&mut new, &Name::Rows(LOG).to_string()).map(|items| items.scroll)
        };
        assert_eq!(kept(None), Some(AT_THE_END), "it opens at its end");
        assert_eq!(kept(Some(300)), Some(AT_THE_END), "it follows the rows that arrive");
        assert_eq!(kept(Some(120)), Some(120), "it stays where the player scrolled up to");
    }

    #[test]
    fn a_slider_stops_at_its_steps() {
        assert_eq!(stepped(0.52, 0.0, 10.0, 1.0), 5.0);
        assert_eq!(stepped(0.5, 0.0, 1.0, 0.0), 0.5);
        assert_eq!((stepped(0.0, 3.0, 9.0, 4.0), stepped(1.0, 3.0, 9.0, 4.0)), (3.0, 9.0));
    }
}
