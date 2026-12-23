mod fields;
mod popup;

use plugins::ui::{Change, Kind, Part, PartValue, Touch, Widget};
use render::Quad;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::{Rect, State as Look};
use ui::window::Window;

use self::fields::fields;
use self::popup::Popup;
use super::letters::Ground;
use super::markup::{BODY, OWNER, scroll_name};
use super::measures::Measures;
use super::names::Name;
use super::page::Page;
use super::pictures::{Pictures, Subject};
use super::seat::Seat;
use super::tabs::ASIDE_LIST;
use super::{page, palette};
use crate::host::{Ctx, Event, Frame};
use crate::modules::client_plugins::NAME;
use crate::modules::client_plugins::cover::Cover;
use crate::widgets::slider;
use crate::windows::{WindowPainter, disable_section, drop_list, lists, panel};

const BUTTONS: [&str; 2] = ["button", "button_thick"];

/// What the user did with a view.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Touched(Touch),
    Asked { question: String, touch: Touch },
}

/// Where the nodes of a view are on the screen, whatever window they are in.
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

struct Sliding {
    id: u32,
    track: Rect,
    knob: i32,
}

/// The widgets of a view of a plugin: what they show and what the user does with them.
pub struct Board {
    seat: Seat,
    widgets: Vec<Widget>,
    fields: Vec<u32>,
    pictures: Pictures,
    pages: Vec<(u32, Page)>,
    popup: Option<Popup>,
    sliding: Option<Sliding>,
    typed: String,
    /// The field that is drawn as the one with the keyboard.
    marked: Option<u32>,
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

impl Board {
    pub fn new() -> Self {
        Self {
            seat: Seat::take(),
            widgets: Vec::new(),
            fields: Vec::new(),
            pictures: Pictures::default(),
            pages: Vec::new(),
            popup: None,
            sliding: None,
            typed: String::new(),
            marked: None,
        }
    }

    pub fn shows(&self, widgets: &[Widget]) -> bool {
        self.widgets == widgets
    }

    pub fn fill(&mut self, ctx: &mut Ctx, plugin: &Cover, widgets: Vec<Widget>) {
        self.widgets = widgets;
        self.pictures.clear();
        self.pictures.put(OWNER.to_owned(), Subject::Owner, true);
        self.pages.clear();
        let (pictures, pages) = (&mut self.pictures, &mut self.pages);
        visit(&self.widgets, &mut |widget| {
            pictures.show(widget);
            if let Kind::View { file, parts } = &widget.kind {
                let html = plugin.package().view(file);
                match html.map(|html| page::compose(ctx.state, html, parts, plugin)) {
                    Some(Ok(page)) => pages.push((widget.id, page)),
                    Some(Err(e)) => log::warn!("the view {file} of plugin {} cannot be shown: {e}", plugin.about().id),
                    None => log::warn!("plugin {} has no views/{file}", plugin.about().id),
                }
            }
        });
        self.fields = fields(&self.widgets).iter().map(|field| field.id).collect();
    }

    fn compose(
        &self,
        ctx: &mut Ctx,
        plugin: &Cover,
        ground: Ground,
        write: impl FnOnce(&mut Measures, &[Widget]) -> Vec<markup::html::Element>,
    ) -> Option<Node> {
        let boot = ctx.state.boot.clone()?;
        let picture = |file: &str| plugin.images().size(file);
        let view = |id: u32| self.pages.iter().find(|(page, _)| *page == id).map(|(_, page)| (page.node.rect.w, page.node.rect.h));
        let mut measures =
            Measures { ui: &boot.content.ui, text: &mut ctx.state.text, picture: &picture, view: &view, is_part: false, ground };
        let elements = write(&mut measures, &self.widgets);
        match ctx.state.views.compose(elements, &boot.content.ui, &mut ctx.state.text) {
            Ok(mut root) => {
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

    /// The title of what has a field for a password always says which plugin asks for it.
    fn title(&self, plugin: &Cover, title: &str) -> String {
        let name = plugin.name();
        let is_told = title.contains(name) || !asks_for_a_password(&self.widgets, |file| plugin.package().view(file));
        if is_told { title.to_owned() } else { format!("{name}: {title}") }
    }

    pub fn frame(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, size: (i32, Option<i32>)) -> Option<Node> {
        let title = &self.title(plugin, title);
        self.compose(ctx, plugin, Ground::Window, |measures, widgets| measures.window(title, size, widgets))
    }

    pub fn question(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, width: i32) -> Option<Node> {
        self.compose(ctx, plugin, Ground::Window, |measures, widgets| measures.question(title, width, widgets))
    }

    pub fn card(&self, ctx: &mut Ctx, plugin: &Cover, title: &str, width: i32) -> Option<Node> {
        let title = &self.title(plugin, title);
        self.compose(ctx, plugin, Ground::Card, |measures, widgets| measures.card(title, widgets, width))
    }

    pub fn body(&self, ctx: &mut Ctx, plugin: &Cover, width: i32) -> Option<Node> {
        self.compose(ctx, plugin, Ground::Window, |measures, widgets| measures.body(widgets, width))
    }

    fn dress(&self, root: &mut Node) {
        for (id, page) in &self.pages {
            if let Some(node) = root.find_mut(&Name::View(*id).to_string()) {
                node.children = vec![page.node.clone()];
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
    }

    /// Gives to a new drawing of the view what the old one had: how far each list was scrolled.
    pub fn keep_scroll(old: &mut Node, new: &mut Node, widgets: &Board) {
        let mut names = vec![scroll_name(&widgets.widgets), ASIDE_LIST.to_owned()];
        visit(&widgets.widgets, &mut |widget| {
            if matches!(widget.kind, Kind::List { .. }) {
                names.push(Name::Rows(widget.id).to_string());
            }
        });
        for name in names {
            let scroll = lists::items_mut(old, &name).map(|items| items.scroll).filter(|&scroll| scroll > 0);
            if let (Some(scroll), Some(items)) = (scroll, lists::items_mut(new, &name)) {
                items.scroll = scroll;
            }
        }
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

    /// The user presses the mouse over this part of the view.
    pub fn press(&mut self, places: &dyn Places, path: &[String], x: i32) -> Option<Outcome> {
        let Some(Name::Slide(id)) = Name::touched(path) else { return None };
        if !self.find(id)?.is_enabled {
            return None;
        }
        let area = Name::Slide(id).to_string();
        let (at, node) = (places.rect_of(&area)?, places.node_of(&area)?);
        let (track, knob) = (node.find(slider::TRACK)?.rect, node.find(slider::KNOB)?.rect.w);
        self.sliding = Some(Sliding { id, track: Rect::new(at.x + track.x, at.y + track.y, track.w, track.h), knob });
        self.slide(x)
    }

    /// Follows what does not depend on the window the view is in: sliders, open menus and the keyboard.
    pub fn follow(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Outcome> {
        match *event {
            Event::Hover { x, y } => {
                if let Some(popup) = &mut self.popup {
                    popup.window_mut().hover(x as i32, y as i32, false);
                }
                return self.slide(x as i32);
            }
            Event::Release { .. } => self.sliding = None,
            Event::Wheel { steps, x, y } => {
                if let Some(popup) = &mut self.popup {
                    panel::wheel(popup.window_mut(), steps, x as i32, y as i32);
                }
            }
            Event::Click { x, y } => {
                let popup = self.popup.take()?;
                return popup.picked(x as i32, y as i32).map(Outcome::Touched);
            }
            Event::Submit { ref focus } | Event::Cancel { ref focus } if self.owns(focus) => {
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
        let window = drop_list(&boot.content.ui, &mut ctx.state.text, node, rect, selected, ctx.state.ui.desktop);
        self.popup = Some(Popup::Menu { id, window });
    }

    /// The user clicks this part of the view.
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
                self.find(id).filter(|widget| widget.is_enabled)?;
                Some(Outcome::Touched(Touch { id, change: Change::Picked(index) }))
            }
            Name::Widget(id) => {
                let part = self.widgets_part(id);
                let Some(widget) = self.find(id) else {
                    let part = part?;
                    if matches!(part.value, PartValue::Picked { .. }) {
                        self.open_menu(ctx, places, id);
                        return None;
                    }
                    return Some(Outcome::Touched(clicked(id)));
                };
                if !widget.is_enabled {
                    return None;
                }
                match &widget.kind {
                    Kind::Button { question, .. } if !question.is_empty() => {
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
                    Kind::Text { .. } | Kind::Progress { .. } => None,
                    _ => Some(Outcome::Touched(clicked(id))),
                }
            }
            Name::Slide(_) | Name::Picture(_) | Name::TabIcon(..) | Name::Rows(_) | Name::View(_) => None,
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

    pub fn paint(&mut self, ctx: &mut Ctx, plugin: &Cover) -> Vec<(&str, &[Quad])> {
        for file in self.pages.iter().flat_map(|(_, page)| &page.images) {
            plugin.images().texture(&mut ctx.state.assets, plugin.package(), file);
        }
        self.pictures.draw(ctx.state, plugin);
        self.pictures.bitmaps().collect()
    }

    pub fn draw_popup(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(popup) = &mut self.popup else { return };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(popup.window_mut(), &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_slider_stops_at_its_steps() {
        assert_eq!(stepped(0.52, 0.0, 10.0, 1.0), 5.0);
        assert_eq!(stepped(0.5, 0.0, 1.0, 0.0), 0.5);
        assert_eq!((stepped(0.0, 3.0, 9.0, 4.0), stepped(1.0, 3.0, 9.0, 4.0)), (3.0, 9.0));
    }
}
