use proto::messages::WiredKind;

use super::super::controls::Converter;
use super::custom::Kind;
use super::{Field, Inputs, RadioOption, SliderSpec, Spec};

pub(super) const fn plain(kind: WiredKind, code: i32) -> Spec {
    Spec {
        kind,
        code,
        negative_code: None,
        inputs: Inputs::None,
        state_snapshot: false,
        width_modifier: 1.0,
        force_hide_pick_furni: false,
        force_furni_selection: false,
        no_delay: false,
        scrolling: false,
    }
}

pub(super) const fn with(kind: WiredKind, code: i32, inputs: Inputs) -> Spec {
    Spec { inputs, ..plain(kind, code) }
}

pub(super) const fn fields(kind: WiredKind, code: i32, fields: &'static [Field]) -> Spec {
    with(kind, code, Inputs::Fields(fields))
}

pub(super) const fn custom(kind: WiredKind, code: i32, logic: Kind) -> Spec {
    with(kind, code, Inputs::Custom(logic))
}

pub(super) const fn negated(spec: Spec, negative: i32) -> Spec {
    Spec { negative_code: Some(negative), ..spec }
}

pub(super) const fn snapshot(spec: Spec) -> Spec {
    Spec { state_snapshot: true, ..spec }
}

pub(super) const fn opt(id: i32, caption: &'static str) -> RadioOption {
    RadioOption { id, caption, icon: None, new_line: false }
}

pub(super) const fn line(id: i32, caption: &'static str) -> RadioOption {
    RadioOption { new_line: true, ..opt(id, caption) }
}

pub(super) const fn icon(id: i32, icon: &'static str) -> RadioOption {
    RadioOption { icon: Some(icon), ..opt(id, "") }
}

pub(super) const fn labelled(id: i32, caption: &'static str, icon: &'static str) -> RadioOption {
    RadioOption { icon: Some(icon), ..opt(id, caption) }
}

pub(super) const fn radio(title: &'static str, options: &'static [RadioOption], param: usize, default: i32) -> Field {
    Field::Radio { title, options, columns: 1, param, default }
}

pub(super) const fn grid(title: &'static str, options: &'static [RadioOption], columns: usize, param: usize, default: i32) -> Field {
    Field::Radio { title, options, columns, param, default }
}

pub(super) const fn checks(title: &'static str, options: &'static [&'static str], param: usize) -> Field {
    Field::Checks { title, options, param }
}

pub(super) const fn text(title: &'static str, max_chars: usize) -> Field {
    Field::Text { title, max_chars }
}

pub(super) const fn bar(key: &'static str, name: &'static str, converter: Converter, range: (i32, i32, i32), number: bool) -> SliderSpec {
    SliderSpec { key, param: name, converter, min: range.0, max: range.1, step: range.2, number }
}

pub(super) const fn slider(slider: SliderSpec, param: usize, default: Option<i32>) -> Field {
    Field::Slider { slider, param, default, offset: 0 }
}

pub(super) const fn time(key: &'static str, converter: Converter, max: i32, offset: i32) -> Field {
    Field::Slider { slider: bar(key, "", converter, (1, max, 1), true), param: 0, default: None, offset }
}

pub(super) const COMPARISONS: [RadioOption; 3] =
    [opt(0, "wiredfurni.params.comparison.0"), opt(1, "wiredfurni.params.comparison.1"), opt(2, "wiredfurni.params.comparison.2")];

pub(super) const fn comparison(param: usize) -> Field {
    radio("wiredfurni.params.comparison_selection", &COMPARISONS, param, 0)
}
pub(super) const ALTITUDE: SliderSpec = bar("wiredfurni.params.setaltitude", "altitude", Converter::Hundredth, (0, 8000, 1), true);
pub(super) const REQUIRE_ALL: &str = "wiredfurni.params.requireall";
pub(super) const TEAM: &str = "wiredfurni.params.team";
pub(super) const BOT_NAME: Field = text("wiredfurni.params.bot.name", 32);
pub(super) const SELECT_OPTIONS: &str = "wiredfurni.params.select_options";
pub(super) const TEAMS: [RadioOption; 4] = [
    opt(1, "wiredfurni.params.team.1"),
    opt(2, "wiredfurni.params.team.2"),
    opt(3, "wiredfurni.params.team.3"),
    opt(4, "wiredfurni.params.team.4"),
];
pub(super) const ANY_TEAM: [RadioOption; 5] = [line(0, "wiredfurni.params.team.any"), TEAMS[0], TEAMS[1], TEAMS[2], TEAMS[3]];
pub(super) const STATE_CONDITIONS: Field = checks(
    "wiredfurni.params.conditions",
    &[
        "wiredfurni.params.condition.state",
        "wiredfurni.params.condition.direction",
        "wiredfurni.params.condition.position",
        "wiredfurni.params.condition.altitude",
    ],
    0,
);
pub(super) const DIRECTIONS: [RadioOption; 8] = [
    icon(0, "move_0"),
    icon(1, "move_1"),
    icon(2, "move_2"),
    icon(3, "move_3"),
    icon(4, "move_4"),
    icon(5, "move_5"),
    icon(6, "move_6"),
    icon(7, "move_7"),
];
pub(super) const MOVE_USER: [RadioOption; 9] = {
    let mut options = [line(-1, "wiredfurni.params.movefurni.0"); 9];
    let mut i = 0;
    while i < 8 {
        options[i + 1] = DIRECTIONS[i];
        i += 1;
    }
    options
};
pub(super) const ROTATE_USER: [RadioOption; 11] = {
    let mut options = [line(-1, "wiredfurni.params.rotatefurni.0"); 11];
    let mut i = 0;
    while i < 8 {
        options[i + 1] = DIRECTIONS[i];
        i += 1;
    }
    options[9] = icon(9, "rotate_cw");
    options[10] = icon(10, "rotate_ccw");
    options
};
