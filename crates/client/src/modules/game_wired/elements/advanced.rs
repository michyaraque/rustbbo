use proto::messages::WiredKind::{self, Action, Addon, Condition, Selector, Trigger};

use self::Title::{Each, FirstThen, Numbered};
use super::super::form::Caption;

const FURNI_TITLE: &str = "sources.furni.title";
const USERS_TITLE: &str = "sources.users.title";
const MERGED_TITLE: &str = "sources.merged.title";
const REFERENCE: &str = "sources.merged.title.variables_reference";
const VARIABLES: &str = "sources.merged.title.variables";
const VIEWERS: &str = "cinematic.viewers";
const ROWS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Title {
    Each(&'static str),
    FirstThen(&'static str, &'static str),
    Numbered(&'static str),
}

impl Title {
    pub fn caption(self, index: usize) -> Caption {
        match self {
            Each(key) => Caption::params(key),
            FirstThen(first, rest) => Caption::params(if index == 0 { first } else { rest }),
            Numbered(prefix) => Caption::params(format!("{prefix}.{index}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypePicker {
    Header,
    Own,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Merged {
    pub furni: Option<usize>,
    pub users: Option<usize>,
    pub title: &'static str,
    pub picker: TypePicker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Advanced {
    kind: WiredKind,
    code: i32,
    pub furni: Title,
    pub users: Title,
    pub merged: &'static [Merged],
    pub always: bool,
}

impl Advanced {
    pub fn of(kind: WiredKind, code: i32) -> Self {
        TABLE.iter().find(|a| a.kind == kind && a.code == code).copied().unwrap_or(plain(kind, code))
    }
}

const fn plain(kind: WiredKind, code: i32) -> Advanced {
    Advanced { kind, code, furni: Each(FURNI_TITLE), users: Each(USERS_TITLE), merged: &[], always: false }
}

const fn own(furni: Option<usize>, users: usize, title: &'static str) -> Merged {
    Merged { furni, users: Some(users), title, picker: TypePicker::Own }
}

const fn headed(furni: Option<usize>, users: usize, title: &'static str) -> Merged {
    Merged { picker: TypePicker::Header, ..own(furni, users, title) }
}

const fn rows(furni_offset: usize, title: &'static str) -> [Merged; ROWS] {
    let mut rows = [own(None, 0, title); ROWS];
    let mut i = 0;
    while i < ROWS {
        rows[i] = own(Some(i + furni_offset), i, title);
        i += 1;
    }
    rows
}

const LINK_ROWS: [Merged; ROWS] = rows(1, REFERENCE);
const PREDICATES: [Merged; ROWS] = rows(0, MERGED_TITLE);

const TABLE: &[Advanced] = &[
    Advanced { users: Each("sources.users.title.bots"), ..plain(Trigger, 13) },
    Advanced { users: Each("sources.users.title.bots"), ..plain(Trigger, 14) },
    Advanced { furni: Each("link.endpoints"), always: true, ..plain(Trigger, 29) },
    Advanced { furni: FirstThen("link.endpoints", "link.source_furni"), ..plain(Trigger, 30) },
    Advanced { furni: Each("sources.furni.title.wired_ui"), always: true, ..plain(Trigger, 32) },
    Advanced { furni: Each("sources.furni.title.wired_ui"), always: true, ..plain(Trigger, 33) },
    Advanced { furni: Numbered("sources.furni.title.mv"), ..plain(Action, 16) },
    Advanced { users: FirstThen("sources.users.title.bots", "sources.users.title"), ..plain(Action, 21) },
    Advanced { users: FirstThen("sources.users.title.bots", "sources.users.title"), ..plain(Action, 22) },
    Advanced { users: FirstThen("sources.users.title.bots", "sources.users.title"), ..plain(Action, 23) },
    Advanced { users: FirstThen("sources.users.title.bots", "sources.users.title"), ..plain(Action, 24) },
    Advanced { users: FirstThen("sources.users.title.bots", "sources.users.title"), ..plain(Action, 25) },
    Advanced { users: FirstThen("sources.users.title.bots", "sources.users.title"), ..plain(Action, 26) },
    Advanced { users: FirstThen("sources.users.title.bots", "sources.users.title"), ..plain(Action, 27) },
    Advanced {
        furni: FirstThen("sources.furni.title.signal_antenna", "sources.furni.title.signal_forward"),
        users: Each("sources.users.title.signal_forward"),
        ..plain(Action, 30)
    },
    Advanced { furni: Numbered("sources.furni.title.mv"), always: true, ..plain(Action, 34) },
    Advanced { furni: Each("sources.furni.title.mv.0"), users: Each("sources.furni.title.mv_user"), always: true, ..plain(Action, 35) },
    Advanced {
        merged: &[own(Some(0), 0, "sources.merged.title.variables_destination"), own(Some(1), 1, REFERENCE)],
        always: true,
        ..plain(Action, 39)
    },
    Advanced { merged: &[own(Some(0), 0, VARIABLES)], always: true, ..plain(Action, 40) },
    Advanced {
        merged: &[own(Some(0), 0, "sources.merged.title.variables_destination"), own(Some(1), 1, REFERENCE)],
        always: true,
        ..plain(Action, 41)
    },
    Advanced { furni: Each("sources.furni.title.mv.1"), users: Each("sources.furni.title.mv_user2"), always: true, ..plain(Action, 43) },
    Advanced {
        furni: Each("sources.furni.title.chests"),
        users: Each("sources.users.title.reward_user"),
        merged: &[own(Some(1), 1, REFERENCE)],
        always: true,
        ..plain(Action, 45)
    },
    Advanced {
        furni: Each("sources.furni.title.chests"),
        users: Each("sources.users.title.reward_user"),
        merged: &[own(Some(1), 1, REFERENCE)],
        always: true,
        ..plain(Action, 46)
    },
    Advanced {
        furni: FirstThen("sources.furni.title.chests", "sources.furni.title.contracts"),
        merged: &[own(Some(2), 1, REFERENCE)],
        always: true,
        ..plain(Action, 47)
    },
    Advanced { merged: &[own(Some(0), 1, MERGED_TITLE)], ..plain(Action, 51) },
    Advanced {
        furni: Each("sources.furni.title.place_furni"),
        merged: &[headed(Some(1), 0, "sources.merged.title.custom_target"), own(Some(2), 1, REFERENCE)],
        ..plain(Action, 55)
    },
    Advanced { always: true, ..plain(Action, 56) },
    Advanced {
        furni: Each("sources.furni.title.mv.0"),
        merged: &[headed(Some(1), 0, "sources.merged.title.target_location")],
        always: true,
        ..plain(Action, 57)
    },
    Advanced { merged: &[own(Some(0), 1, REFERENCE)], always: true, ..plain(Action, 58) },
    Advanced { always: true, ..plain(Action, 59) },
    Advanced {
        merged: &[headed(Some(0), 1, "sources.merged.title.target"), own(None, 0, "visualization.visibility_audience")],
        always: true,
        ..plain(Action, 61)
    },
    Advanced {
        merged: &[headed(Some(0), 1, "sources.merged.title.target"), own(None, 0, "visualization.visibility_audience")],
        always: true,
        ..plain(Action, 62)
    },
    Advanced { furni: Each("link.endpoints"), ..plain(Action, 63) },
    Advanced {
        furni: FirstThen("link.endpoints", "link.source_furni"),
        users: Each("link.source_users"),
        merged: &LINK_ROWS,
        ..plain(Action, 64)
    },
    Advanced { furni: Each("sources.furni.title.wired_ui"), always: true, ..plain(Action, 67) },
    Advanced { furni: Each("sources.furni.title.wired_ui"), always: true, ..plain(Action, 68) },
    Advanced { users: Each(VIEWERS), always: true, ..plain(Action, 70) },
    Advanced { users: Each(VIEWERS), always: true, ..plain(Action, 71) },
    Advanced { merged: &[headed(Some(0), 1, "cinematic.subject"), own(None, 0, VIEWERS)], always: true, ..plain(Action, 72) },
    Advanced { merged: &[headed(Some(0), 1, "cinematic.subject"), own(None, 0, VIEWERS)], always: true, ..plain(Action, 73) },
    Advanced { users: Each(VIEWERS), always: true, ..plain(Action, 74) },
    Advanced { users: Each(VIEWERS), always: true, ..plain(Action, 75) },
    Advanced { users: Each(VIEWERS), always: true, ..plain(Action, 76) },
    Advanced { users: Each("sources.users.title.pets"), always: true, ..plain(Action, 77) },
    Advanced { furni: Each("sources.furni.title.mv.1"), users: Each("sources.furni.title.mv_user2"), always: true, ..plain(Action, 78) },
    Advanced {
        users: Each(VIEWERS),
        merged: &[own(Some(0), 1, REFERENCE), own(Some(1), 2, REFERENCE), headed(Some(2), 3, "darkness.target")],
        always: true,
        ..plain(Action, 79)
    },
    Advanced {
        merged: &[headed(Some(0), 1, "cinematic.speech.speakers"), own(None, 0, VIEWERS), own(Some(1), 2, REFERENCE)],
        always: true,
        ..plain(Action, 80)
    },
    Advanced {
        furni: Each("sources.furni.title.mv.0"),
        merged: &[headed(Some(1), 0, "sources.merged.title.target_location")],
        always: true,
        ..plain(Action, 81)
    },
    Advanced { users: Each("speech_visibility.audience"), always: true, ..plain(Action, 82) },
    Advanced { furni: Each("user_effect.fx_furniture"), ..plain(Action, 83) },
    Advanced {
        furni: Each("trax_sound.custom_pack"),
        users: Each("trax_sound.audience"),
        merged: &[own(Some(1), 1, REFERENCE)],
        ..plain(Action, 85)
    },
    Advanced { merged: &[headed(Some(0), 1, "cinematic.speech.speakers"), own(None, 0, VIEWERS)], always: true, ..plain(Action, 86) },
    Advanced { furni: Numbered("sources.furni.title.match"), always: true, ..plain(Condition, 8) },
    Advanced { users: Numbered("sources.users.title.match"), ..plain(Condition, 26) },
    Advanced { merged: &[headed(Some(0), 0, MERGED_TITLE)], always: true, ..plain(Condition, 38) },
    Advanced { merged: &[own(Some(0), 0, VARIABLES)], always: true, ..plain(Condition, 40) },
    Advanced { merged: &[own(Some(0), 0, VARIABLES), own(Some(1), 1, REFERENCE)], always: true, ..plain(Condition, 42) },
    Advanced { merged: &[own(Some(0), 0, VARIABLES), own(Some(1), 1, REFERENCE)], always: true, ..plain(Condition, 43) },
    Advanced { furni: Each("sources.furni.title.chests"), merged: &[own(Some(1), 0, REFERENCE)], always: true, ..plain(Condition, 45) },
    Advanced {
        furni: FirstThen("sources.furni.title.item_types", "sources.furni.title.chests"),
        merged: &[own(Some(2), 0, REFERENCE)],
        always: true,
        ..plain(Condition, 46)
    },
    Advanced { furni: Each("sources.furni.title.wired_ui"), always: true, ..plain(Condition, 47) },
    Advanced { always: true, ..plain(Condition, 48) },
    Advanced { furni: Each("user_effect.fx_furniture"), ..plain(Condition, 49) },
    Advanced { furni: Numbered("sources.furni.title.physics"), users: Numbered("sources.users.title.physics"), ..plain(Addon, 7) },
    Advanced { users: Each("sources.users.title.carry"), always: true, ..plain(Addon, 8) },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Addon, 10) },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Addon, 11) },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Addon, 12) },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Addon, 13) },
    Advanced { merged: &[own(Some(0), 0, VARIABLES)], always: true, ..plain(Addon, 15) },
    Advanced { furni: FirstThen("sources.furni.title.item_types", "sources.furni.title.chests"), always: true, ..plain(Addon, 18) },
    Advanced { always: true, ..plain(Addon, 19) },
    Advanced {
        furni: FirstThen("sources.furni.title.payment", "sources.furni.title.reward"),
        merged: &[
            own(Some(2), 0, "sources.merged.title.variables_reference_payment"),
            own(Some(3), 1, "sources.merged.title.variables_reference_reward"),
        ],
        ..plain(Addon, 20)
    },
    Advanced {
        furni: Each("sources.furni.title.projectile"),
        users: Each("sources.users.title.shooter"),
        merged: &[
            own(Some(1), 0, "sources.merged.title.variable_time_per_tile"),
            own(Some(2), 2, "sources.merged.title.variable_animation_distance"),
        ],
        ..plain(Addon, 21)
    },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Addon, 22) },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Addon, 1005) },
    Advanced { merged: &PREDICATES, ..plain(Addon, 2004) },
    Advanced { merged: &[headed(Some(0), 0, "sources.merged.title.neighborhood")], always: true, ..plain(Selector, 6) },
    Advanced { merged: &[headed(Some(0), 0, "sources.merged.title.neighborhood")], always: true, ..plain(Selector, 12) },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Selector, 17) },
    Advanced { merged: &[own(Some(0), 0, REFERENCE)], ..plain(Selector, 18) },
];
