use assets::gamedata::Variables;
use proto::messages::RentableSpaceStatus;
use ui::window::Window;

use crate::content::localization::fill;
use crate::host::State;
use crate::modules::game_furni::dialog::Dialog;
use crate::modules::game_messenger::time::friendly_key;

const VIEW: &str = "rentablespace";
const RENT: &str = "rent_view";
const RENTED: &str = "rented_view";
const ERROR: &str = "error_view";
const RENT_BUTTON: &str = "rent_button";
const CANCEL_BUTTON: &str = "cancel_rent_button";
const REFUSAL: &str = "cant_rent_error";
const TIME_THRESHOLD: f64 = 3.0;
const NOT_ENOUGH_CREDITS: i32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Rent,
    Cancel,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" | "error_button_close" => Some(Click::Close),
        RENT_BUTTON => Some(Click::Rent),
        CANCEL_BUTTON => Some(Click::Cancel),
        _ => None,
    })
}

fn reason_key(code: i32) -> Option<&'static str> {
    Some(match code {
        100 => "already_rented",
        101 => "not_rented",
        102 => "not_rented_by_you",
        103 => "can_rent_only_one_space",
        NOT_ENOUGH_CREDITS => "not_enough_credits",
        201 => "not_enough_duckets",
        202 => "no_permission",
        203 => "no_habboclub",
        300 => "disabled",
        400 => "generic",
        _ => return None,
    })
}

fn reason(texts: &Variables, code: i32) -> String {
    reason_key(code).and_then(|key| texts.get(&format!("rentablespace.widget.error_reason_{key}"))).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Available,
    Refused(i32),
}

impl Offer {
    pub fn of(status: &RentableSpaceStatus, credits: i32) -> Self {
        match status.refusal {
            0 if status.price <= credits => Self::Available,
            0 => Self::Refused(NOT_ENOUGH_CREDITS),
            code => Self::Refused(code),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tenancy {
    Cancellable,
    Fixed,
}

#[derive(Debug, Clone, Copy)]
struct Heights {
    frame: i32,
    rent: i32,
    rented: i32,
}

impl Heights {
    fn of(window: &Window) -> Self {
        let height = |name| window.root.find(name).map_or(0, |node| node.rect.h);
        Self { frame: window.root.rect.h, rent: height(RENT), rented: height(RENTED) }
    }

    fn grown(self, now: Self) -> i32 {
        self.frame + (now.rent - self.rent).max(0) + now.rented - self.rented
    }
}

fn centre_buttons(window: &mut Window) {
    for list in [RENT, RENTED] {
        let Some(list) = window.node_mut(list) else { continue };
        let width = list.rect.w;
        for button in list.children.iter_mut().filter(|child| [RENT_BUTTON, CANCEL_BUTTON].contains(&&*child.name)) {
            button.rect.x = (width / 2 - button.rect.w / 2).max(0);
        }
    }
}

pub struct SpaceView {
    pub dialog: Dialog,
    layout: Heights,
}

impl SpaceView {
    pub fn open(state: &mut State) -> Option<Self> {
        let mut window = Window::new(state.instantiate(VIEW)?);
        let layout = Heights::of(&window);
        window.enable(RENT_BUTTON, false);
        Some(Self { dialog: Dialog::centered(window, state), layout })
    }

    fn settle(&mut self, state: &mut State) {
        self.dialog.fit(state);
        let window = &mut self.dialog.window;
        let height = self.layout.grown(Heights::of(window));
        let width = window.root.rect.w;
        window.root.resize(width, height);
        centre_buttons(window);
    }

    fn switch(&mut self, shown: &str) {
        for part in [RENT, RENTED, ERROR] {
            self.dialog.window.show(part, part == shown);
        }
    }

    pub fn show_offer(&mut self, state: &mut State, price: i32, offer: Offer) {
        let Some(boot) = state.boot.clone() else { return };
        self.switch(RENT);
        let window = &mut self.dialog.window;
        window.caption("price_label", format!("{price} x"));
        match offer {
            Offer::Available => {
                window.show(REFUSAL, false);
                window.enable(RENT_BUTTON, true);
            }
            Offer::Refused(code) => {
                window.caption(REFUSAL, reason(&boot.gamedata.texts, code));
                window.show(REFUSAL, true);
            }
        }
        self.settle(state);
    }

    pub fn show_tenant(&mut self, state: &mut State, status: &RentableSpaceStatus, tenancy: Tenancy) {
        let Some(boot) = state.boot.clone() else { return };
        self.switch(RENTED);
        let window = &mut self.dialog.window;
        window.caption("renter_name", status.renter_name.as_str());
        let (key, amount) = friendly_key(f64::from(status.seconds_left), "", TIME_THRESHOLD);
        let left = boot.gamedata.texts.get(&key).unwrap_or(key);
        window.caption("time_remaining_label", fill(&left, "amount", &amount.to_string()));
        window.show(CANCEL_BUTTON, tenancy == Tenancy::Cancellable);
        self.settle(state);
    }

    pub fn show_error(&mut self, state: &mut State, code: i32) {
        let Some(boot) = state.boot.clone() else { return };
        self.switch(ERROR);
        self.dialog.window.caption("error_message", reason(&boot.gamedata.texts, code));
        self.settle(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_space_is_offered_only_to_those_who_can_pay_it() {
        let status =
            |refusal| RentableSpaceStatus { rented: false, refusal, renter_id: -1, renter_name: String::new(), seconds_left: 0, price: 20 };
        assert_eq!(Offer::of(&status(0), 20), Offer::Available);
        assert_eq!(Offer::of(&status(0), 19), Offer::Refused(NOT_ENOUGH_CREDITS));
        assert_eq!(Offer::of(&status(203), 500), Offer::Refused(203));
    }

    #[test]
    fn the_frame_only_shrinks_with_the_tenancy() {
        let layout = Heights { frame: 224, rent: 216, rented: 97 };
        assert_eq!(layout.grown(Heights { frame: 170, rent: 166, rented: 97 }), 224);
        assert_eq!(layout.grown(Heights { frame: 170, rent: 230, rented: 132 }), 273);
    }

    #[test]
    fn unknown_reasons_stay_empty() {
        let texts = Variables::parse("rentablespace.widget.error_reason_disabled=Closed");
        assert_eq!((reason(&texts, 300), reason(&texts, 999)), ("Closed".into(), String::new()));
    }
}
