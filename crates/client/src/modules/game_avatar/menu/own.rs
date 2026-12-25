use crate::host::{Ctx, Event};
use crate::modules::game_avatar::unit_effect::EFFECT_RIDE;

const MAX_HAND_ITEM: u32 = 999_999;
pub const MAX_SIGN: i32 = 17;
const ROOM_CONTROLLER: i32 = 1;
const EFFECT_SHALLOW_WATER: u32 = 30;
const EFFECT_DEEP_WATER: u32 = 29;
const EFFECT_SWIMMING: u32 = 185;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
    ClubDances,
    NameChange,
    Expressions,
    Signs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    pub expressions_menu: bool,
    pub signs: bool,
    pub sitting: bool,
    pub hand_item_drop: bool,
    pub effects_widget_disabled: bool,
    pub expression_67: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewer {
    pub club: bool,
    pub vip: bool,
    pub effect_on: bool,
    pub effect: u32,
    pub posture_stand: bool,
    pub swim_posture: bool,
    pub resting: bool,
    pub can_stand_up: bool,
    pub dancing: bool,
    pub name_change: bool,
    pub controller: i32,
    pub owner: bool,
    pub carry: u32,
    pub wired_inspect: bool,
    pub settings: Settings,
}

impl Viewer {
    fn riding(&self) -> bool {
        self.effect == EFFECT_RIDE
    }

    fn swimming(&self) -> bool {
        self.swim_posture || matches!(self.effect, EFFECT_SHALLOW_WATER | EFFECT_DEEP_WATER | EFFECT_SWIMMING)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    pub name: &'static str,
    pub enabled: bool,
    pub vip: bool,
}

pub fn initial_mode(v: &Viewer, minimized: bool) -> Mode {
    if v.dancing && v.club && !v.effect_on {
        Mode::ClubDances
    } else if v.name_change && minimized {
        Mode::NameChange
    } else {
        Mode::Normal
    }
}

pub fn buttons(mode: Mode, v: &Viewer) -> Vec<Button> {
    let mut out = Vec::new();
    let mut show = |name: &'static str, visible: bool, enabled: bool, vip: bool| {
        if visible {
            out.push(Button { name, enabled: enabled || vip, vip });
        }
    };
    let riding = v.riding();
    match mode {
        Mode::Normal => {
            show("change_name", v.name_change, true, false);
            show("decorate", v.club && (v.controller >= ROOM_CONTROLLER || v.owner), true, false);
            show("change_looks", true, true, false);
            let can_dance = !riding && !v.resting;
            show("dance_menu", v.club && can_dance, !v.effect_on, false);
            show("dance", !v.club && !v.dancing && can_dance, !v.effect_on, false);
            show("dance_stop", !v.club && v.dancing && !riding, true, false);
            if !v.settings.effects_widget_disabled {
                show("effects", !riding, true, false);
            }
            show("handitem", v.carry > 0 && v.carry < MAX_HAND_ITEM && v.settings.hand_item_drop, true, false);
            show(if v.settings.expressions_menu { "expressions" } else { "wave" }, true, true, false);
            show("signs", v.settings.signs, true, false);
            show("wired_inspect", v.wired_inspect, true, false);
        }
        Mode::ClubDances => {
            show("dance_stop", true, v.dancing, false);
            for name in ["dance_1", "dance_2", "dance_3", "dance_4", "back"] {
                show(name, true, true, false);
            }
        }
        Mode::NameChange => {
            show("change_name", true, true, false);
            show("more", true, true, false);
        }
        Mode::Expressions => {
            let swimming = v.swimming();
            let vip_action = !v.effect_on && !swimming && v.vip;
            show("wave", true, !swimming, false);
            show("laugh", true, vip_action, !v.vip);
            show("blow", true, vip_action, !v.vip);
            show("67", v.settings.expression_67, vip_action, !v.vip);
            show("idle", true, true, false);
            if v.settings.sitting && !swimming && !riding {
                show("sit", v.posture_stand, true, false);
                show("stand", v.can_stand_up, true, false);
            }
            show("back", true, true, false);
        }
        Mode::Signs => {
            show("signs_grid", true, true, false);
            show("back", true, true, false);
        }
    }
    out
}

pub enum Outcome {
    Switch(Mode),
    MoreButtons,
    Done,
    Kept,
}

pub fn sign_of(button: &str) -> Option<i32> {
    let (kind, number) = button.rsplit_once('_')?;
    (kind == "sign").then(|| number.parse().unwrap_or(0))
}

pub fn act(ctx: &mut Ctx, button: &str, expression_67: bool) -> Outcome {
    let int = |n: i32| {
        move |w: &mut proto::wire::Writer| {
            w.int(n);
        }
    };
    if let Some(sign) = sign_of(button) {
        if (0..=MAX_SIGN).contains(&sign) {
            ctx.send("Sign", int(sign));
        }
        return Outcome::Done;
    }
    match button {
        "expressions" => return Outcome::Switch(Mode::Expressions),
        "dance_menu" => return Outcome::Switch(Mode::ClubDances),
        "signs" => return Outcome::Switch(Mode::Signs),
        "back" => return Outcome::Switch(Mode::Normal),
        "more" => return Outcome::MoreButtons,
        "change_looks" => ctx.emit(Event::OpenAvatarEditor),
        "wave" => ctx.send("AvatarExpression", int(1)),
        "blow" => ctx.send("AvatarExpression", int(2)),
        "laugh" => ctx.send("AvatarExpression", int(3)),
        "idle" => ctx.send("AvatarExpression", int(5)),
        "67" if expression_67 => ctx.send("AvatarExpression", int(67)),
        "sit" => ctx.send("ChangePosture", int(1)),
        "stand" => ctx.send("ChangePosture", int(0)),
        "dance" => ctx.send("Dance", int(1)),
        "dance_stop" => ctx.send("Dance", int(0)),
        "dance_1" | "dance_2" | "dance_3" | "dance_4" => ctx.send("Dance", int(button[6..].parse().unwrap_or(1))),
        "handitem" => ctx.send("DropCarryItem", |_| {}),
        "jump" | "67" => {}
        "change_name" => ctx.emit(Event::StartNameChange),
        "effects" => ctx.emit(Event::RequestEffects),
        "decorate" => {
            if let Some(room) = ctx.state.room.as_mut() {
                room.decorating = true;
            }
        }
        _ => return Outcome::Kept,
    }
    Outcome::Done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(buttons: &[Button]) -> Vec<&'static str> {
        buttons.iter().map(|b| b.name).collect()
    }

    fn viewer() -> Viewer {
        Viewer {
            posture_stand: true,
            settings: Settings { expressions_menu: true, signs: true, sitting: true, ..Settings::default() },
            ..Viewer::default()
        }
    }

    #[test]
    fn expressions_offer_sit_or_stand_by_posture() {
        let standing = buttons(Mode::Expressions, &viewer());
        assert_eq!(names(&standing), vec!["wave", "laugh", "blow", "idle", "sit", "back"]);
        let seated = Viewer { posture_stand: false, can_stand_up: true, ..viewer() };
        let seated = names(&buttons(Mode::Expressions, &seated));
        assert!(seated.contains(&"stand") && !seated.contains(&"sit"));
        assert_eq!(names(&buttons(Mode::Normal, &viewer())), vec!["change_looks", "dance", "effects", "expressions", "signs"]);
    }

    #[test]
    fn vip_expressions_stay_clickable_with_the_vip_icon_for_others() {
        let laugh = buttons(Mode::Expressions, &viewer())[1];
        assert_eq!(laugh, Button { name: "laugh", enabled: true, vip: true });
        let vip = Viewer { vip: true, effect_on: true, ..viewer() };
        assert_eq!(buttons(Mode::Expressions, &vip)[1], Button { name: "laugh", enabled: false, vip: false });
    }

    #[test]
    fn nobody_is_offered_to_dance_while_sitting_or_lying() {
        for club in [false, true] {
            let resting = Viewer { club, resting: true, ..viewer() };
            assert!(!names(&buttons(Mode::Normal, &resting)).iter().any(|name| name.starts_with("dance")), "club {club}");
        }
    }

    #[test]
    fn club_members_get_the_dance_menu_and_open_it_while_dancing() {
        let club = Viewer { club: true, dancing: true, ..viewer() };
        assert!(names(&buttons(Mode::Normal, &club)).contains(&"dance_menu"));
        assert_eq!(initial_mode(&club, false), Mode::ClubDances);
        let riding = Viewer { effect: EFFECT_RIDE, ..club };
        assert!(!names(&buttons(Mode::Normal, &riding)).contains(&"dance_menu"));
        let names_only = Viewer { name_change: true, ..viewer() };
        assert_eq!(initial_mode(&names_only, true), Mode::NameChange);
    }

    #[test]
    fn signs_come_from_the_grid_item_names() {
        assert_eq!((sign_of("sign_14"), sign_of("sign_0"), sign_of("signs"), sign_of("dance_1")), (Some(14), Some(0), None, None));
        assert_eq!(names(&buttons(Mode::Signs, &viewer())), vec!["signs_grid", "back"]);
    }

    #[test]
    fn the_hand_item_button_needs_a_real_item_and_the_setting() {
        let carrying = Viewer { carry: 2, settings: Settings { hand_item_drop: true, ..viewer().settings }, ..viewer() };
        assert!(names(&buttons(Mode::Normal, &carrying)).contains(&"handitem"));
        let empty_hand = Viewer { carry: MAX_HAND_ITEM, ..carrying };
        assert!(!names(&buttons(Mode::Normal, &empty_hand)).contains(&"handitem"));
    }
}
