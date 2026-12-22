use proto::messages::{Specifics, WiredDefinition, WiredKind, WiredVariable, fx_extra};

use super::super::super::super::form::{Control, ControlId, Form};
use super::super::super::super::sources::{FURNI, GLOBAL, USERS};
use super::super::super::super::variable_fx::ids::{ColorType, RendererType, Width};
use super::super::super::tests::def;
use super::super::super::{EditContext, Element, find};
use super::super::{Custom, Request};
use super::VariableFx;

const HEALTH: i32 = 1200;
const PROGRESS: i32 = 1201;
const LEVELLING: i32 = 1202;
const STATUS: i32 = 1203;
const BOSS: i32 = 1204;
const NUMBER: i32 = 1205;

struct Editing {
    element: Element,
    form: Form,
}

fn variables() -> Vec<WiredVariable> {
    let variable = |id: &str, name: &str, target: i32, has_value: bool| WiredVariable {
        id: id.into(),
        name: name.into(),
        target,
        has_value,
        ..WiredVariable::default()
    };
    vec![
        variable("10", "points", USERS, true),
        variable("11", "badge", USERS, false),
        variable("12", "door", FURNI, true),
        variable("13", "round", GLOBAL, true),
    ]
}

fn definition(code: i32, ints: &[i32], text: &str, ids: &[&str]) -> WiredDefinition {
    let mut d = def(code, ints.to_vec(), text, Specifics::Addon);
    d.variable_ids = ids.iter().map(|id| id.to_string()).collect();
    d
}

fn open(code: i32, ints: &[i32], text: &str, ids: &[&str]) -> Editing {
    let mut form = Form::default();
    let mut element = find(WiredKind::Addon, code).unwrap().build(&mut form);
    let variables = variables();
    let context = EditContext { variables: Some(&variables), ..EditContext::default() };
    element.edit_start(&definition(code, ints, text, ids), context, &mut form);
    Editing { element, form }
}

impl Editing {
    fn fx(&self) -> &VariableFx {
        let Element::Custom(custom) = &self.element else { panic!() };
        match custom.as_ref() {
            Custom::VariableFxHealthPoints(fx) => &fx.0,
            Custom::VariableFxProgressBar(fx) => &fx.0,
            Custom::VariableFxLevellingProgress(fx) => &fx.0,
            Custom::VariableFxStatusBar(fx) => &fx.0,
            Custom::VariableFxBossBar(fx) => &fx.0,
            Custom::VariableFxNumberDisplay(fx) => &fx.0,
            _ => panic!(),
        }
    }

    fn ints(&self) -> Vec<i32> {
        self.element.int_params(&self.form)
    }

    fn saved(&self) -> (Vec<i32>, String, Vec<String>) {
        (self.ints(), self.element.string_param(&self.form), self.element.variable_ids(&self.form))
    }

    fn change(&mut self, id: ControlId, edit: impl FnOnce(&mut Control)) -> Request {
        edit(self.form.control_mut(id).unwrap());
        self.element.changed(&mut self.form, Some(id))
    }

    fn pick(&mut self, id: ControlId, option: i32) -> Request {
        self.change(id, |c| match c {
            Control::Dropdown(d) => d.selected = option,
            Control::Radio(r) => r.select(option),
            Control::SourceType(t) => assert!(t.select(option)),
            Control::Hierarchy(h) => h.select(&option.to_string()),
            _ => panic!(),
        })
    }

    fn type_number(&mut self, id: ControlId, text: &str) -> Request {
        self.change(id, |c| {
            let Control::Number(n) = c else { panic!() };
            n.edit(text);
        })
    }
}

fn control(form: &Form, nth: usize, wanted: fn(&Control) -> bool) -> ControlId {
    ControlId(form.controls.iter().enumerate().filter(|(_, c)| wanted(c)).nth(nth).unwrap().0)
}

fn dropdown(form: &Form, nth: usize) -> ControlId {
    control(form, nth, |c| matches!(c, Control::Dropdown(_)))
}

fn number(form: &Form, nth: usize) -> ControlId {
    control(form, nth, |c| matches!(c, Control::Number(_)))
}

fn hierarchy(form: &Form, nth: usize) -> ControlId {
    control(form, nth, |c| matches!(c, Control::Hierarchy(_)))
}

fn button(form: &Form, nth: usize) -> ControlId {
    control(form, nth, |c| matches!(c, Control::Button(_)))
}

const PROGRESS_INTS: [i32; 23] = [1, 4, 1, 5, 1, 2500, 1, 102, 3, 2, -1, -20, 0, 80, 1, 1, 1, GLOBAL, -1, -7, 0, 0, 9];

#[test]
fn every_category_reads_back_what_it_was_given() {
    let cases: [(i32, Vec<i32>, &str, [&str; 3]); 7] = [
        (HEALTH, vec![0, 3, 2, 15, 0, 1500, 2, -1, 4, 13, 0, 1, 0, 6, 0, 1, FURNI, FURNI, 0, 0, 12, 0, -3], "", ["n", "12", "11"]),
        (HEALTH, vec![1, 0, 0, 0, 1, 20_000, 1, 1002, 3, 12, 0, 0, 0, 5, 0, 0, USERS, USERS, 0, 0, 0, 0, 0], "", ["n", "n", ""]),
        (PROGRESS, PROGRESS_INTS.to_vec(), "", ["10", "13", "10"]),
        (LEVELLING, vec![1, 1, 1, 2, 0, 3000, 0, 1001, 1, 20, 0, 0, 0, 100, 0, 0, USERS, USERS, 0, 0, 7, 4, 2], "", ["", "", ""]),
        (STATUS, vec![1, 2, 0, 0, 0, 3000, 22, -1, 0, 4, 0, 0, 0, 10, 0, 0, USERS, GLOBAL, 0, 0, 30, 0, 1], "", ["n", "n", ""]),
        (BOSS, vec![1, 2, 0, 0, 0, 3000, 1, 1000, 100, 100, 0, 10, 0, 500, 0, 0, USERS, USERS, 0, 0, 0, 0, 0], "", ["n", "n", ""]),
        (NUMBER, vec![0, 2, 0, 0, 0, 3000, 2, 104, -1, 200, -1, -5, -1, -9, 0, 0, FURNI, FURNI, 0, 0, 0, 2, 0], "ranch.egg", ["", "", ""]),
    ];
    for (code, ints, text, ids) in cases {
        let editing = open(code, &ints, text, &ids);
        let expected = (ints, text.to_string(), ids.map(String::from).to_vec());
        assert_eq!(editing.saved(), expected, "addon {code}");
        assert_eq!(editing.element.validate(&editing.form), None);
    }
}

#[test]
fn invalid_settings_fall_back_to_the_defaults_of_the_style() {
    let ints = [7, 9, 5, 99, 0, 10, 40, 6, 77, 55, 0, 50, 0, 20, 0, 0, 3, 3, 0, 4, 200, 8, 0];
    let editing = open(PROGRESS, &ints, "ignored", &["", "", "10"]);
    let expected = vec![1, 2, 0, 15, 0, 1500, 0, 6, 2, 0, 0, 50, 0, 100, 0, 0, USERS, USERS, 0, 0, 0, 0, 0];
    assert_eq!(editing.saved(), (expected, String::new(), vec!["n".into(), "n".into(), String::new()]));
    let unknown_icon = open(NUMBER, &[1, 2, 0, 0, 0, 3000, 0, 1, -1, 201, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 7, 0], "retired", &["", "", ""]);
    assert_eq!((unknown_icon.ints()[21], unknown_icon.saved().1), (0, String::new()));
}

#[test]
fn each_category_offers_only_its_own_settings() {
    let dropdowns = |code: i32| open(code, &[1], "", &[]).form.controls.iter().filter(|c| matches!(c, Control::Dropdown(_))).count();
    assert_eq!([HEALTH, PROGRESS, LEVELLING, STATUS, BOSS, NUMBER].map(dropdowns), [4, 4, 5, 5, 3, 3]);
    assert!(open(BOSS, &[1], "", &[]).fx().ranges.is_some());
    assert!(open(LEVELLING, &[1], "", &[]).fx().ranges.is_none());
    assert!(open(NUMBER, &[1], "", &[]).fx().ranges.is_none());
}

#[test]
fn segments_lock_the_width_and_vanish_with_the_style() {
    let mut editing = open(PROGRESS, &PROGRESS_INTS, "", &["10", "13", "10"]);
    let (width, segments, style) = (dropdown(&editing.form, 1), dropdown(&editing.form, 2), hierarchy(&editing.form, 0));
    editing.pick(segments, 12);
    assert_eq!(editing.ints()[20], 12);
    assert!(!editing.form.enabled_controls().contains(&width));
    editing.pick(style, 2);
    let ints = editing.ints();
    assert_eq!((ints[6], ints[9], ints[20]), (2, RendererType::StripedProgress.id(), 0));
    assert!(editing.form.enabled_controls().contains(&width));
    assert!(!editing.form.enabled_controls().contains(&segments));
}

#[test]
fn the_preview_follows_the_settings() {
    let mut editing = open(NUMBER, &[1, 2, 0, 0, 0, 3000, 1, 1, -1, 200, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0], "eye", &["", "", ""]);
    let preview = control(&editing.form, 0, |c| matches!(c, Control::FxPreview(_)));
    let config = |e: &mut Editing| e.form.fx_preview_mut(preview).unwrap().config().unwrap().clone();
    let shown = config(&mut editing);
    assert_eq!((shown.category_id, shown.style_id, shown.color_id), (5, 1, ColorType::Green.id()));
    assert_eq!((fx_extra(&shown.extra, "icon"), fx_extra(&shown.extra, "icon_alignment")), (Some("eye"), Some("right")));
    let color = dropdown(&editing.form, 0);
    editing.pick(color, ColorType::Gold.id());
    assert_eq!(config(&mut editing).color_id, ColorType::Gold.id());
    let mut levelling = open(LEVELLING, &[1, 2, 0, 0, 0, 3000, 0, 1001, 1, 20, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 7, 4, 0], "", &[]);
    let preview = control(&levelling.form, 0, |c| matches!(c, Control::FxPreview(_)));
    let shown = levelling.form.fx_preview_mut(preview).unwrap().config().unwrap();
    assert_eq!((fx_extra(&shown.extra, "sub_renderer"), fx_extra(&shown.extra, "segments")), (Some("4"), Some("7")));
    assert_eq!((shown.default_max_value, shown.width_id), (100, Width::Small.id()));
}

#[test]
fn another_source_resets_what_it_cannot_target() {
    let mut editing =
        open(PROGRESS, &[1, 1, 0, 0, 0, 3000, 0, 1, 2, 0, 0, 0, 0, 10, 1, 1, 1, GLOBAL, 0, 0, 0, 0, 0], "", &["10", "13", ""]);
    let sources = editing.element.header_sources().unwrap();
    editing.pick(sources, FURNI);
    let (ints, _, ids) = editing.saved();
    assert_eq!((ints[0], ints[1], ints[16], ints[17]), (FURNI, 2, FURNI, GLOBAL));
    assert_eq!(ids, vec!["n", "13", ""]);
    let audience = editing.fx().visibility.clone();
    assert!(audience.owns(dropdown(&editing.form, 3)));
    assert_eq!(editing.form.dropdown(dropdown(&editing.form, 3)).unwrap().options.len(), 2);
}

#[test]
fn choosing_a_variable_audience_goes_through_the_popup() {
    let mut editing = open(PROGRESS, &[1, 2, 0, 0, 0, 3000, 0, 1, 2, 0, 0, 0, 0, 10, 0, 0, 1, 1, 0, 0, 0, 0, 0], "", &["", "", ""]);
    let audience = dropdown(&editing.form, 3);
    editing.pick(audience, 3);
    assert!(editing.form.detached[0].visible);
    assert_eq!(editing.ints()[1], 2);
    let picker = editing.fx().popup.picker();
    let (save, value) = (button(&editing.form, 0), number(&editing.form, 3));
    assert!(!editing.form.enabled_controls().contains(&save));
    let points = variables().remove(0);
    editing.change(picker, |c| {
        let Control::Variable(p) = c else { panic!() };
        p.select_silently(Some(points));
    });
    assert!(editing.form.enabled_controls().contains(&save));
    assert!(!editing.form.enabled_controls().contains(&value));
    let by_value = ControlId(picker.0 + 1);
    editing.change(by_value, |c| {
        let Control::Checks(checks) = c else { panic!() };
        checks.set(0, true);
    });
    editing.type_number(value, "0x10");
    let request = editing.element.pressed(&mut editing.form, save);
    assert_eq!(request, Request::RememberVariable(picker));
    assert!(!editing.form.detached[0].visible);
    let (ints, _, ids) = editing.saved();
    assert_eq!((ints[1], ints[18], ints[19]), (4, 0, 16));
    assert_eq!(ids[2], "10");
    editing.pick(audience, 2);
    assert_eq!((editing.ints()[1], editing.ints()[19], editing.saved().2[2].as_str()), (2, 0, ""));
}

#[test]
fn half_typed_numbers_keep_the_last_valid_value() {
    let mut editing = open(PROGRESS, &PROGRESS_INTS, "", &["10", "13", "10"]);
    let duration = number(&editing.form, 2);
    editing.type_number(duration, "4");
    assert_eq!(editing.form.number(duration).unwrap().text, "4");
    assert_eq!(editing.ints()[5], 2500);
    editing.type_number(duration, "4000");
    assert_eq!(editing.ints()[5], 4000);
    let max = number(&editing.form, 1);
    editing.type_number(max, "-30");
    assert_eq!((editing.ints()[11], editing.ints()[13]), (-20, 100));
}
