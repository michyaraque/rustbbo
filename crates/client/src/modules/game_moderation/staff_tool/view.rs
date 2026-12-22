use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::super::field::{Field, Typing};
use super::super::look::{Look, has};
use super::super::shelf::Tool;
use crate::host::Ctx;

pub const DURATION: &str = "duration_selector";
const MAIN: &str = "main_view";
const SUBVIEWS: &str = "subview_wrapper";
const BAN: &str = "ban_radio";
const UNBAN: &str = "unban_radio";
const GIVE_COINS: &str = "add_coins_btn";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Ban,
    HotelAlert,
    Warning,
    Coins,
    Furni,
}

impl Tab {
    const ALL: [Self; 5] = [Self::Ban, Self::HotelAlert, Self::Warning, Self::Coins, Self::Furni];

    fn view(self) -> &'static str {
        match self {
            Self::Ban => "ban_view",
            Self::HotelAlert => "hotel_alert_view",
            Self::Warning => "send_warning_view",
            Self::Coins => "give_coins_view",
            Self::Furni => "give_furni_view",
        }
    }

    fn opener(self) -> &'static str {
        match self {
            Self::Ban => "ban_user_btn",
            Self::HotelAlert => "hotel_alert_btn",
            Self::Warning => "send_warning_btn",
            Self::Coins => "give_coins_btn",
            Self::Furni => "give_furni_btn",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    BanUser,
    HotelAlert,
    WarningUser,
    Warning,
    FurniUser,
    Product,
}

impl Input {
    const ALL: [Self; 6] = [Self::BanUser, Self::HotelAlert, Self::WarningUser, Self::Warning, Self::FurniUser, Self::Product];

    fn name(self) -> &'static str {
        match self {
            Self::BanUser => "ban_username_input",
            Self::HotelAlert => "hotel_alert_input",
            Self::WarningUser => "warning_username_input",
            Self::Warning => "warning_input",
            Self::FurniUser => "give_furni_username_input",
            Self::Product => "product_name_input",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    Coins,
    Furni,
}

impl Counter {
    fn input(self) -> &'static str {
        match self {
            Self::Coins => "amount_coins_input",
            Self::Furni => "amount_furni_input",
        }
    }

    fn most(self) -> i32 {
        match self {
            Self::Coins => 99_999,
            Self::Furni => 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffClick {
    Close,
    Return,
    Open(Tab),
    Perform(Tab),
    Input(Input),
    Step(Counter, i32),
    Radio(&'static str),
    Durations,
}

pub struct StaffWindow {
    pub window: Window,
    inputs: [Field; Input::ALL.len()],
    dirty: bool,
}

fn within_views(name: &str) -> Option<StaffClick> {
    if let Some(input) = Input::ALL.into_iter().find(|input| input.name() == name) {
        return Some(StaffClick::Input(input));
    }
    Some(match name {
        "return_btn" => StaffClick::Return,
        "ban_btn" => StaffClick::Perform(Tab::Ban),
        "send_hotel_alert_btn" => StaffClick::Perform(Tab::HotelAlert),
        "send_warning_btn" => StaffClick::Perform(Tab::Warning),
        GIVE_COINS => StaffClick::Perform(Tab::Coins),
        "add_furni_btn" => StaffClick::Perform(Tab::Furni),
        "plus_btn_coins" => StaffClick::Step(Counter::Coins, 1),
        "minus_btn_coins" => StaffClick::Step(Counter::Coins, -1),
        "plus_btn_furni" => StaffClick::Step(Counter::Furni, 1),
        "minus_btn_furni" => StaffClick::Step(Counter::Furni, -1),
        BAN => StaffClick::Radio(BAN),
        UNBAN => StaffClick::Radio(UNBAN),
        DURATION => StaffClick::Durations,
        _ => return None,
    })
}

pub fn classify(path: &[String]) -> Option<StaffClick> {
    if has(path, "header_button_close") {
        return Some(StaffClick::Close);
    }
    if has(path, MAIN) {
        return Tab::ALL.into_iter().find(|tab| has(path, tab.opener())).map(StaffClick::Open);
    }
    path.iter().rev().find_map(|name| within_views(name))
}

impl Tool for StaffWindow {
    type Key = ();

    fn key(&self) -> &() {
        &()
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        if std::mem::take(&mut self.dirty) {
            look.arrange(&mut self.window);
        }
    }
}

impl StaffWindow {
    pub fn new(root: Node) -> Self {
        let mut inputs: [Field; Input::ALL.len()] = Default::default();
        for (field, input) in inputs.iter_mut().zip(Input::ALL) {
            field.set(root.find(input.name()).map_or("", |node| &node.caption));
        }
        let mut staff = Self { window: Window::new(root), inputs, dirty: true };
        staff.show(None);
        staff.choose_radio(BAN);
        staff
    }

    pub fn show(&mut self, shown: Option<Tab>) {
        self.window.show(MAIN, shown.is_none());
        self.window.show(SUBVIEWS, shown.is_some());
        for tab in Tab::ALL {
            self.window.show(tab.view(), shown == Some(tab));
        }
        self.dirty = true;
    }

    pub fn text(&self, input: Input) -> &str {
        &self.inputs[input as usize].text
    }

    pub fn write(&mut self, input: Input, text: &str) {
        self.inputs[input as usize].set(text);
    }

    pub fn write_coins_user(&mut self, name: &str) {
        self.window.caption("give_coins_username_input", name);
    }

    pub fn focus(&mut self, ctx: &mut Ctx, typing: &mut Typing, input: Input) {
        typing.focus(ctx, &self.window, input.name(), &mut self.inputs[input as usize]);
    }

    pub fn sync(&mut self, ctx: &Ctx, typing: &Typing) {
        for (field, input) in self.inputs.iter_mut().zip(Input::ALL) {
            typing.sync(ctx, &mut self.window, input.name(), field);
        }
    }

    pub fn choose_radio(&mut self, chosen: &str) {
        for radio in [BAN, UNBAN] {
            self.window.select(radio, radio == chosen);
        }
    }

    pub fn prepare_ban(&mut self, name: &str) -> String {
        self.write(Input::BanUser, name);
        self.choose_radio(BAN);
        let Some(menu) = self.window.node_mut(DURATION) else { return String::new() };
        let longest = menu.items.len().saturating_sub(1);
        ui::dropmenu::select(menu, longest);
        menu.items.get(longest).cloned().unwrap_or_default()
    }

    pub fn set_amount(&mut self, counter: Counter, amount: i32) {
        self.window.caption(counter.input(), amount.to_string());
    }

    pub fn step(&mut self, counter: Counter, by: i32) {
        let amount: i32 = self.window.root.find(counter.input()).and_then(|node| node.caption.parse().ok()).unwrap_or(0);
        let allowed = if by > 0 { amount < counter.most() } else { amount > 1 };
        if allowed {
            self.set_amount(counter, amount + by);
        }
    }

    pub fn allow_coins(&mut self, allowed: bool) {
        self.window.enable(GIVE_COINS, allowed);
    }

    pub fn is_unban_chosen(&self) -> bool {
        self.window.root.find(UNBAN).is_some_and(|radio| radio.state == State::Selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_same_button_name_opens_a_view_or_acts_inside_it() {
        assert_eq!(classify(&path(&[MAIN, "send_warning_btn"])), Some(StaffClick::Open(Tab::Warning)));
        assert_eq!(classify(&path(&[SUBVIEWS, "send_warning_view", "send_warning_btn"])), Some(StaffClick::Perform(Tab::Warning)));
        assert_eq!(classify(&path(&[SUBVIEWS, "return_btn"])), Some(StaffClick::Return));
        assert_eq!(classify(&path(&[SUBVIEWS, "ban_view", "ban_username_input"])), Some(StaffClick::Input(Input::BanUser)));
    }

    #[test]
    fn amounts_stay_between_one_and_their_most() {
        let amount = |name: &str, value: &str| Node { name: name.into(), caption: value.into(), ..Node::default() };
        let root = Node { children: vec![amount("amount_furni_input", "99"), amount("amount_coins_input", "1")], ..Node::default() };
        let mut staff = StaffWindow::new(root);
        let caption = |staff: &StaffWindow, index: usize| staff.window.root.children[index].caption.clone();
        staff.step(Counter::Furni, 1);
        staff.step(Counter::Furni, 1);
        staff.step(Counter::Coins, -1);
        assert_eq!((caption(&staff, 0).as_str(), caption(&staff, 1).as_str()), ("100", "1"));
    }

    #[test]
    fn a_ban_is_always_about_oneself_and_as_long_as_possible() {
        let menu = Node { name: DURATION.into(), items: vec!["1 Hour".into(), "Permanent".into()], ..Node::default() };
        let radio = |name: &str| Node { kind: "radiobutton".into(), name: name.into(), ..Node::default() };
        let mut staff = StaffWindow::new(Node { children: vec![menu, radio(BAN), radio(UNBAN)], ..Node::default() });
        staff.choose_radio(UNBAN);
        assert!(staff.is_unban_chosen());
        assert_eq!(staff.prepare_ban("Alma"), "Permanent");
        assert!(!staff.is_unban_chosen() && staff.text(Input::BanUser) == "Alma");
    }
}
