use proto::messages::TryPhoneNumber;
use ui::layout::Node;

use super::countries::{Country, countries};
use super::field::Field;
use crate::content::UiContent;
use crate::host::{Ctx, Event, Frame, State};
use crate::windows::dropdown::DropPopup;
use crate::windows::view_panel::{Layer, Panel, has, is_close, template};
use crate::windows::{WindowPainter, droplist, panel};

const VIEW: &str = "phonenumber_collect";
const ITEM_VIEW: &str = "phonenumber_country_menu_item";
const COUNTRIES: &str = "phone.number.collect.countries";
const PREFERRED: &str = "phone.number.preferred.countries";
const SUMMARY: &str = "collect_summary";
const SUMMARY_TEXT: &str = "phone.number.collect.summary";
const INPUT: &str = "phone_number_input";
const MAX_CHARS: usize = 30;
const OK: &str = "ok_button";
const NEVER: &str = "never_link";
const SKIP: &str = "skip_link";
const CLOSE: &str = "header_button_close";
const LIST: &str = "country_list";
const ITEM_NAME: &str = "country_code";
const NOT_SELECTED: &str = "NOT_SELECTED";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Minimize,
    NeverAgain,
    Submit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Editable,
    Sending,
}

pub struct Collect {
    panel: Panel,
    field: Field,
    form: Form,
    countries: Vec<Country>,
    selected: Option<usize>,
    item: Node,
    popup: Option<DropPopup>,
}

fn filled(item: &Node, country: &Country) -> Node {
    let mut node = item.clone();
    if let Some(label) = node.find_mut(ITEM_NAME) {
        label.caption.clone_from(&country.name);
    }
    node
}

impl Collect {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let boot = ctx.state.boot.clone()?;
        let (texts, variables) = (&boot.gamedata.texts, &boot.gamedata.variables);
        let item = template(ctx.state, ITEM_VIEW)?;
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?.centred();
        panel.html(ctx.state, SUMMARY, &texts.get(SUMMARY_TEXT).unwrap_or_default());
        let field = Field::new(&mut panel.window, INPUT, MAX_CHARS);
        let countries = countries(&texts.get(COUNTRIES).unwrap_or_default(), &variables.get(PREFERRED).unwrap_or_default());
        let mut collect = Self { panel, field, form: Form::Editable, countries, selected: None, item, popup: None };
        collect.select(0);
        collect.set_form(Form::Editable);
        Some(collect)
    }

    fn select(&mut self, index: usize) {
        let Some(country) = self.countries.get(index) else { return };
        self.selected = Some(index);
        if let Some(menu) = self.panel.window.node_mut(LIST) {
            droplist::show(menu, filled(&self.item, country));
        }
        self.panel.resettle();
    }

    fn set_form(&mut self, form: Form) {
        self.form = form;
        let editable = form == Form::Editable;
        for link in [NEVER, SKIP] {
            self.panel.show(link, editable);
        }
        for control in [INPUT, CLOSE, LIST] {
            self.panel.window.enable(control, editable);
        }
        self.allow_sending();
    }

    fn allow_sending(&mut self) {
        let ready = self.form == Form::Editable && !self.field.is_pristine() && !self.field.text().is_empty();
        self.panel.window.enable(OK, ready);
    }

    pub fn refused(&mut self, state: &mut State) {
        self.field.clear(state);
        self.set_form(Form::Editable);
    }

    pub fn close(self, state: &mut State) {
        self.field.release(state);
    }

    pub fn submit(&mut self, state: &mut State) -> TryPhoneNumber {
        let country = self.selected.and_then(|index| self.countries.get(index)).map_or(NOT_SELECTED, |country| &country.code);
        let request = TryPhoneNumber { country: country.to_owned(), number: self.field.text().to_owned() };
        self.field.release(state);
        self.set_form(Form::Sending);
        request
    }

    fn popup_event(&mut self, event: &Event) -> bool {
        let Some(popup) = self.popup.as_mut() else { return false };
        match *event {
            Event::Hover { x, y } => popup.window.hover(x as i32, y as i32, false),
            Event::Wheel { steps, x, y } => panel::wheel(&mut popup.window, steps, x as i32, y as i32),
            Event::Click { x, y } => {
                let picked = popup.picked(x as i32, y as i32);
                let inside = popup.window.contains(x as i32, y as i32);
                if picked.is_some() || !inside {
                    self.popup = None;
                }
                if let Some(index) = picked {
                    self.select(index);
                }
                return inside;
            }
            _ => return false,
        }
        true
    }

    fn open_popup(&mut self, ui: &UiContent, desktop: (i32, i32)) {
        let items = self.countries.iter().map(|country| filled(&self.item, country)).collect();
        self.popup = droplist::open(ui, &self.panel.window, LIST, items, self.selected, desktop);
    }

    pub fn event(&mut self, state: &mut State, event: &Event) -> Option<Click> {
        if self.popup_event(event) {
            return None;
        }
        let path = self.panel.clicked(&state.ui, event)?;
        if is_close(&path) || has(&path, SKIP) {
            return Some(Click::Minimize);
        }
        if has(&path, NEVER) {
            return Some(Click::NeverAgain);
        }
        if has(&path, OK) {
            return Some(Click::Submit);
        }
        if has(&path, INPUT) {
            self.field.click(state, &mut self.panel.window);
        } else if has(&path, LIST) && !self.countries.is_empty() {
            let boot = state.boot.clone()?;
            self.open_popup(&boot.content.ui, state.screen.size());
        }
        None
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.field.sync(ctx.state, &mut self.panel.window);
        self.allow_sending();
        self.panel.draw(ctx, frame, &[]);
        let state = &mut *ctx.state;
        if let (Some(popup), Some(boot)) = (self.popup.as_mut(), state.boot.as_ref()) {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut popup.window, &mut state.ui);
        }
    }
}
