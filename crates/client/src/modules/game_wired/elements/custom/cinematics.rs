use super::super::super::input_sources::SourceBase;
use super::super::super::sources;
use super::super::super::controls::NumberInput;
use super::super::super::form::{Block, Caption, Checks, Control, ControlId, Form, List, Radio, RadioItem, Text, collapsible, keyed, section};
use super::super::super::value::Init;
use super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::{Def, Logic, Request, checked, checks, dropdown, dropdown_value, furni_or_users, named_number, number_value, p, set_checked, set_dropdown, set_number};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::History;

const EASING_INSTANT: i32 = 0;
const EASING_LINEAR: i32 = 1;
const EASINGS: [i32; 4] = [EASING_LINEAR, 2, 3, 4];
const OPTION_LITERAL: i32 = 0;
const ACTION_REMOVE: i32 = 1;

fn duration(initial: i32, min: i32, max: i32) -> NumberInput {
    NumberInput::new(initial, min, max, 45, 0, false)
}

fn zoom_input() -> NumberInput {
    NumberInput::new(200, 50, 1600, 45, 2, false)
}

fn vertical(items: Vec<Block>) -> Block {
    Block::List(List::vertical(items))
}

fn option(form: &mut Form, caption: &str) -> ControlId {
    checks(form, vec![(0, p(caption))])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicFollow {
    target_users: bool,
}

impl Logic for CinematicFollow {
    fn build(_form: &mut Form) -> Self {
        Self { target_users: false }
    }

    fn edit_start(&mut self, def: &Def, _form: &mut Form) {
        self.target_users = def.flag(0);
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
        }
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        vec![i32::from(self.target_users)]
    }
}

pub type CinematicCloseSpeech = CinematicFollow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicMove {
    duration: ControlId,
    easing: ControlId,
    target_users: bool,
}

impl Logic for CinematicMove {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) = named_number(form, duration(800, 100, 20_000), "wiredfurni.params.cinematic.duration");
        let easing = dropdown(form, EASINGS.iter().map(|&e| (e, p(&format!("cinematic.easing.{e}")))).collect());
        form.blocks.push(section(p("cinematic.movement"), vertical(vec![Block::Control(easing), duration_row])));
        Self { duration, easing, target_users: false }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0).clamp(100, 20_000));
        let easing = def.int(1);
        set_dropdown(form, self.easing, if easing == EASING_INSTANT { EASING_LINEAR } else { easing });
        self.target_users = def.flag(2);
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), dropdown_value(form, self.easing), i32::from(self.target_users)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicShake {
    duration: ControlId,
    strength: ControlId,
}

impl Logic for CinematicShake {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) = named_number(form, duration(1000, 0, 60_000), "wiredfurni.params.cinematic.duration");
        let (strength, strength_row) =
            named_number(form, NumberInput::new(8, 1, 20, 45, 0, false), "wiredfurni.params.cinematic.shake_strength");
        form.blocks.push(section(p("cinematic.shake"), vertical(vec![duration_row, strength_row])));
        Self { duration, strength }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0));
        set_number(form, self.strength, def.int(1).clamp(1, 20));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), number_value(form, self.strength)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicZoom {
    duration: ControlId,
    zoom: ControlId,
}

impl Logic for CinematicZoom {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) = named_number(form, duration(800, 0, 20_000), "wiredfurni.params.cinematic.duration");
        let (zoom, zoom_row) = named_number(form, zoom_input(), "wiredfurni.params.cinematic.zoom");
        form.blocks.push(section(p("cinematic.camera"), vertical(vec![duration_row, zoom_row])));
        Self { duration, zoom }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0));
        set_number(form, self.zoom, def.int(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), number_value(form, self.zoom)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndCinematic {
    duration: ControlId,
    stop_effects: ControlId,
}

impl Logic for EndCinematic {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) =
            named_number(form, duration(800, 0, 20_000), "wiredfurni.params.cinematic.zoom_back_duration");
        let stop_effects = option(form, "cinematic.stop_effects");
        form.blocks.push(section(p("cinematic.camera"), vertical(vec![duration_row, Block::Control(stop_effects)])));
        Self { duration, stop_effects }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0));
        set_checked(form, self.stop_effects, 0, def.flag(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), i32::from(checked(form, self.stop_effects, 0))]
    }
}

const ALLOW_WALKING: i32 = 0;
const KEEP_SPEECH: i32 = 1;
const ALLOW_ZOOM: i32 = 2;
const FURNI_INTERACTION: i32 = 3;
const ALLOW_SKIP: i32 = 4;
const CLICK_USERS: i32 = 5;
const CLICK_FURNI: i32 = 6;
const PERMISSION_PARAMS: [(i32, usize); 7] =
    [(ALLOW_WALKING, 0), (KEEP_SPEECH, 7), (ALLOW_ZOOM, 2), (FURNI_INTERACTION, 5), (ALLOW_SKIP, 6), (CLICK_USERS, 8), (CLICK_FURNI, 9)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartCinematic {
    permissions: ControlId,
    allow_chat: ControlId,
    zoom: ControlId,
    duration: ControlId,
}

impl Logic for StartCinematic {
    fn build(form: &mut Form) -> Self {
        let allow_chat = option(form, "cinematic.allow_chat");
        let info = Text::multiline(p("cinematic.allow_skip.info")).colored(form.metrics().soft_text_color);
        let permissions = Checks::new(vec![
            (ALLOW_SKIP, p("cinematic.allow_skip")),
            (ALLOW_WALKING, p("cinematic.allow_walking")),
            (KEEP_SPEECH, p("cinematic.keep_room_speech_visible")),
            (ALLOW_ZOOM, p("cinematic.allow_zoom")),
            (CLICK_USERS, p("cinematic.allow_clicking_users")),
            (CLICK_FURNI, p("cinematic.allow_clicking_furni")),
            (FURNI_INTERACTION, p("cinematic.allow_furniture_interaction")),
        ])
        .with_under(ALLOW_SKIP, Block::Text(info))
        .with_under(KEEP_SPEECH, Block::Control(allow_chat));
        let permissions = form.add(Control::Checks(permissions));
        let (zoom, zoom_row) = named_number(form, zoom_input(), "wiredfurni.params.cinematic.initial_zoom");
        let (duration, duration_row) = named_number(form, duration(800, 0, 20_000), "wiredfurni.params.cinematic.zoom_duration");
        form.blocks.extend([
            section(p("cinematic.permissions"), Block::Control(permissions)),
            section(p("cinematic.camera"), vertical(vec![zoom_row, duration_row])),
        ]);
        Self { permissions, allow_chat, zoom, duration }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        for (option, param) in PERMISSION_PARAMS {
            set_checked(form, self.permissions, option, def.flag(param));
        }
        set_checked(form, self.allow_chat, 0, def.flag(7) && def.flag(1));
        set_number(form, self.zoom, def.int(3));
        set_number(form, self.duration, def.int(4));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = vec![0; 10];
        for (option, param) in PERMISSION_PARAMS {
            params[param] = i32::from(checked(form, self.permissions, option));
        }
        params[1] = i32::from(checked(form, self.permissions, KEEP_SPEECH) && checked(form, self.allow_chat, 0));
        params[3] = number_value(form, self.zoom);
        params[4] = number_value(form, self.duration);
        params
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.permissions && !checked(form, self.permissions, KEEP_SPEECH) {
            set_checked(form, self.allow_chat, 0, false);
        }
        Request::None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicDarkness {
    action: ControlId,
    amount: ControlId,
    radius: ControlId,
    shape: ControlId,
    edge: ControlId,
    transition: ControlId,
    target_users: bool,
}

fn darkness(form: &mut Form, name: &str, options: &[i32]) -> ControlId {
    dropdown(form, options.iter().map(|o| (*o, p(&format!("darkness.{name}.{o}")))).collect())
}

fn without_splitter(block: Block) -> Block {
    match block {
        Block::Section(mut s) => {
            s.splitter = false;
            Block::Section(s)
        }
        other => other,
    }
}

impl CinematicDarkness {
    fn refresh(&self, form: &mut Form) {
        let removing = dropdown_value(form, self.action) == ACTION_REMOVE;
        for id in [self.amount, self.shape, self.edge] {
            form.set_section_disabled(id, removing);
        }
    }

    fn init(def: &Def, form: &mut Form, id: ControlId, first: usize, variable: usize) {
        let option = def.int(first);
        let variable_id = if option == OPTION_LITERAL { NO_VARIABLE_ID } else { def.variable(variable) };
        let init = Init { variable_id, target: def.int(first + 2), option, literal: def.int(first + 1), primary: None, same_holder: false };
        init_value(def, form, id, &GLOBAL_AND_CONTEXT, init);
    }
}

impl Logic for CinematicDarkness {
    fn build(form: &mut Form) -> Self {
        let action = darkness(form, "action", &[0, 1]);
        let (amount, amount_block) = value_section(form, Some("darkness.amount"), (0, 100), false, (0, 1));
        let (radius, radius_block) = value_section(form, Some("darkness.radius"), (1, 25), false, (1, 2));
        let shape = darkness(form, "shape", &[0, 1, 2, 3]);
        let edge = darkness(form, "edge", &[0, 1, 2]);
        let transition = darkness(form, "transition", &[0, 1]);
        let light = vertical(vec![without_splitter(amount_block), without_splitter(radius_block)]);
        form.blocks.extend([
            section(p("darkness.action"), Block::Control(action)),
            keyed(section(p("darkness.light"), light), amount),
            section(p("darkness.shape"), Block::Control(shape)),
            section(p("darkness.edge"), Block::Control(edge)),
            section(p("darkness.transition"), Block::Control(transition)),
        ]);
        Self { action, amount, radius, shape, edge, transition, target_users: false }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.target_users = def.flag(10);
        set_dropdown(form, self.action, def.int(0));
        Self::init(def, form, self.amount, 1, 0);
        Self::init(def, form, self.radius, 4, 1);
        set_dropdown(form, self.shape, def.int(7));
        set_dropdown(form, self.edge, def.int(8));
        set_dropdown(form, self.transition, def.int(9));
        self.refresh(form);
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.target_users)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 2 {
            self.target_users = target == sources::USERS;
        }
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Merged && id == 2 && dropdown_value(form, self.action) == ACTION_REMOVE
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (amount_option, amount, amount_target, _) = value_of(form, self.amount);
        let (radius_option, radius, radius_target, _) = value_of(form, self.radius);
        vec![
            dropdown_value(form, self.action),
            amount_option,
            amount,
            amount_target,
            radius_option,
            radius,
            radius_target,
            dropdown_value(form, self.shape),
            dropdown_value(form, self.edge),
            dropdown_value(form, self.transition),
            i32::from(self.target_users),
        ]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.amount), value_id(form, self.radius)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.action {
            self.refresh(form);
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.amount, history);
        finalize_value(form, self.radius, history);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredUIOption {
    option: ControlId,
}

impl WiredUIOption {
    fn build(form: &mut Form, caption: &str, title: &str, collapsed: bool) -> Self {
        let option = checks(form, vec![(0, Caption::key(caption))]);
        let block = if collapsed {
            let open = form.add(Control::Expand(false));
            collapsible(Caption::key(title), Block::Control(option), open)
        } else {
            section(Caption::key(title), Block::Control(option))
        };
        form.blocks.push(block);
        Self { option }
    }
}

macro_rules! wired_ui_option {
    ($name:ident, $caption:expr, $title:expr, $collapsed:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(WiredUIOption);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(WiredUIOption::build(form, $caption, $title, $collapsed))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                set_checked(form, self.0.option, 0, def.int(0) != 0);
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                vec![i32::from(checked(form, self.0.option, 0))]
            }
        }
    };
}

wired_ui_option!(OpenWiredUI, "wiredfurni.params.open_ui.option", "wired.ui.replacement", false);
wired_ui_option!(CloseWiredUI, "wiredfurni.params.close_ui.option", "wired.ui.window_id", true);

const FX_TYPES: [i32; 9] = [0, 1, 2, 3, 4, 5, 6, 8, 9];
const FX_POISON: i32 = 1;
const FX_DIZZY: i32 = 2;
const FX_FLASH: i32 = 3;
const FX_SHOCK: i32 = 5;
const FX_LOW_HEALTH: i32 = 6;
const FX_CLEAR: i32 = 8;
const FX_BLUR: i32 = 9;
const FX_TIMED: i32 = 0;
const FX_STAY: i32 = 1;
const FX_MIN_DURATION: i32 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicFx {
    effect: ControlId,
    warning: ControlId,
    mode: ControlId,
    duration: ControlId,
    strength: ControlId,
    shake: ControlId,
}

impl CinematicFx {
    fn stays(&self, form: &Form) -> bool {
        [FX_POISON, FX_DIZZY, FX_LOW_HEALTH, FX_BLUR].contains(&dropdown_value(form, self.effect))
    }

    fn effect_changed(&self, form: &mut Form) {
        let effect = dropdown_value(form, self.effect);
        form.set_visible(self.warning, [FX_DIZZY, FX_FLASH, FX_BLUR].contains(&effect));
        form.set_visible(self.strength, effect != FX_CLEAR);
        form.set_visible(self.shake, effect == FX_SHOCK);
        let stays = self.stays(form);
        if let Some(r) = form.radio_mut(self.mode) {
            if r.selected == FX_STAY && !stays {
                r.select(FX_TIMED);
            }
            if let Some(item) = r.items.iter_mut().find(|i| i.id == FX_STAY) {
                item.disabled = !stays;
            }
        }
    }
}

impl Logic for CinematicFx {
    fn build(form: &mut Form) -> Self {
        let effect = dropdown(form, FX_TYPES.iter().map(|&t| (t, p(&format!("cinematic.fx.{t}")))).collect());
        let warning = form.add(Control::Anchor);
        let text = Text { key: Some(warning), ..Text::multiline(p("cinematic.fx.camera_control_warning")).colored(form.metrics().warning_text_color) };
        let duration = form.add(Control::Number(NumberInput::new(1000, FX_MIN_DURATION, 60_000, 45, 0, false)));
        let items = vec![
            RadioItem { beside: Some(Block::Control(duration)), ..RadioItem::text(FX_TIMED, p("cinematic.duration")) },
            RadioItem::text(FX_STAY, p("cinematic.fx.duration.stay_active")),
        ];
        let mode = form.add(Control::Radio(Radio::grid(items, 1)));
        let strength = form.add(Control::Number(NumberInput::new(50, 0, 100, 45, 0, false)));
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(p("cinematic.fx.strength")) };
        let strength_row = Block::List(List::line(vec![Block::Text(label), Block::Control(strength)]).keyed(strength));
        let shake = option(form, "cinematic.fx.shake");
        form.blocks.push(section(p("cinematic.fx.type"), vertical(vec![Block::Control(effect), Block::Text(text)])));
        form.blocks.push(section(p("cinematic.fx.settings"), vertical(vec![Block::Control(mode), strength_row, Block::Control(shake)])));
        Self { effect, warning, mode, duration, strength, shake }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.effect, def.int(0));
        let duration = def.int(1);
        set_number(form, self.duration, if duration > 0 { duration.max(FX_MIN_DURATION) } else { FX_MIN_DURATION });
        if let Some(r) = form.radio_mut(self.mode) {
            r.select(FX_TIMED);
        }
        set_number(form, self.strength, def.int(2));
        set_checked(form, self.shake, 0, def.flag(3));
        self.effect_changed(form);
        if duration == 0
            && self.stays(form)
            && let Some(r) = form.radio_mut(self.mode)
        {
            r.select(FX_STAY);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let timed = form.radio(self.mode).is_none_or(|r| r.selected == FX_TIMED);
        vec![
            dropdown_value(form, self.effect),
            if timed { number_value(form, self.duration) } else { 0 },
            number_value(form, self.strength),
            i32::from(checked(form, self.shake, 0)),
        ]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.effect {
            self.effect_changed(form);
        }
        Request::None
    }
}

const SPEECH_HEIGHT: i32 = 58;
const SPEECH_MAX_LINES: usize = 8;
const SPEECH_MAX_CHARS: usize = 400;
const SPEECH_DURATION_WIDTH: i32 = 65;
const OPERATION_WIDTH: i32 = 100;
const COMPLETIONS: [&str; 5] = ["next", "timeout", "replaced", "wired", "speaker_left"];
const SPEECH_TARGETS: [i32; 2] = [crate::modules::game_wired::sources::GLOBAL, crate::modules::game_wired::sources::CONTEXT];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicSpeech {
    target_users: bool,
    message: super::messages::MessageField,
    show_next: ControlId,
    next_delay: ControlId,
    timeout: ControlId,
    timeout_delay: ControlId,
    reveal: ControlId,
    side: ControlId,
    variable: ControlId,
    operation: ControlId,
    value: ControlId,
    when: ControlId,
}

impl CinematicSpeech {
    fn operand(&self, form: &Form) -> bool {
        !super::variables::NO_OPERAND.contains(&dropdown_value(form, self.operation))
    }

    fn refresh(&self, form: &mut Form) {
        let operand = self.operand(form);
        form.set_section_disabled(self.value, !operand);
    }
}

impl Logic for CinematicSpeech {
    fn build(form: &mut Form) -> Self {
        let usage = super::messages::usage_info(form, "wiredfurni.params.cinematic.speech.usage");
        let (message, row) = super::messages::MessageField::build(form, SPEECH_HEIGHT, SPEECH_MAX_LINES, SPEECH_MAX_CHARS, None);
        let timeout_delay = form.add(Control::Number(NumberInput::new(4000, 1000, 60_000, SPEECH_DURATION_WIDTH, 0, false)));
        let next_delay = form.add(Control::Number(NumberInput::new(1000, 0, 60_000, SPEECH_DURATION_WIDTH, 0, false)));
        let show_next = form.add(Control::Checks(Checks::new(vec![(0, p("cinematic.speech.show_next"))]).with_beside(0, Block::Control(next_delay))));
        let timeout = form.add(Control::Checks(Checks::new(vec![(0, p("cinematic.speech.timeout"))]).with_beside(0, Block::Control(timeout_delay))));
        let reveal = option(form, "cinematic.speech.reveal");
        let side = dropdown(form, vec![(0, p("cinematic.speech.speaker_side.0")), (1, p("cinematic.speech.speaker_side.1"))]);
        let variable = form.add(Control::Variable(Box::new(
            crate::modules::game_wired::varpick::VariablePicker::new(&ui::layout::Node::default(), 0).with_illumina_style(),
        )));
        let mut operations = super::super::super::form::Dropdown::new(super::super::super::form::DropdownWidth::Fixed(OPERATION_WIDTH));
        operations.show_more = Some(p("variables.operation.advanced"));
        operations.reinit(super::variables::operations(), -1);
        let operation = form.add(Control::Dropdown(operations));
        let (value, value_block) = value_section(form, Some("variables.reference_value"), (i32::MIN, i32::MAX), false, (1, 2));
        let when = form.add(Control::Checks(Checks::new(COMPLETIONS.iter().enumerate().map(|(i, k)| (i as i32, p(&format!("cinematic.speech.completion.{k}")))).collect())));
        let soft = form.metrics().soft_text_color;
        let completion = vertical(vec![
            Block::Text(Text::multiline(p("cinematic.speech.completion.info")).colored(soft)),
            Block::Control(variable),
            Block::List(List::row(vec![Block::Control(operation), value_block])),
            Block::Text(Text { bold: true, ..Text::multiline(p("cinematic.speech.completion.when")) }),
            Block::Control(when),
        ]);
        let open = form.add(Control::Expand(false));
        let side_label = Block::Text(Text::multiline(p("cinematic.speech.speaker_side")));
        form.blocks.extend([
            usage,
            section(p("message"), row),
            section(p("cinematic.speech.lifetime"), vertical(vec![Block::Control(show_next), Block::Control(timeout)])),
            section(p("cinematic.speech.visual_settings"), vertical(vec![Block::Control(reveal), side_label, Block::Control(side)])),
            collapsible(p("cinematic.speech.completion"), completion, open),
        ]);
        Self { target_users: false, message, show_next, next_delay, timeout, timeout_delay, reveal, side, variable, operation, value, when }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.target_users = def.flag(0);
        self.message.start(def, form, def.string());
        set_checked(form, self.timeout, 0, def.int(1) != 0);
        set_number(form, self.timeout_delay, def.int(2));
        set_checked(form, self.reveal, 0, def.int(3) != 0);
        set_checked(form, self.show_next, 0, def.int(4) != 0);
        set_number(form, self.next_delay, def.int(5));
        if let Some(p) = form.variable_mut(self.variable) {
            p.init(def.variables(), crate::modules::game_wired::varpick::PickFilter::CanWrite, def.variable(0), crate::modules::game_wired::sources::USERS);
        }
        let init = Init { variable_id: def.variable(1), target: def.int(9), option: def.int(7), literal: def.int(8), primary: None, same_holder: false };
        init_value(def, form, self.value, &SPEECH_TARGETS, init);
        if let Some(d) = form.dropdown_mut(self.operation) {
            d.reinit(super::variables::operations(), def.int(6));
        }
        let mask = def.int(11);
        for i in 0..COMPLETIONS.len() as i32 {
            set_checked(form, self.when, i, mask & (1 << i) != 0);
        }
        set_dropdown(form, self.side, def.int(10));
        self.refresh(form);
    }

    fn string_param(&self, form: &Form) -> String {
        self.message.text(form)
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.value);
        let mask = (0..COMPLETIONS.len() as i32).filter(|&i| checked(form, self.when, i)).fold(0, |m, i| m | (1 << i));
        vec![
            i32::from(self.target_users),
            i32::from(checked(form, self.timeout, 0)),
            number_value(form, self.timeout_delay),
            i32::from(checked(form, self.reveal, 0)),
            i32::from(checked(form, self.show_next, 0)),
            number_value(form, self.next_delay),
            dropdown_value(form, self.operation),
            if self.operand(form) { option } else { 0 },
            number,
            target,
            dropdown_value(form, self.side),
            mask,
        ]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let picked = form.variable(self.variable).map_or_else(|| NO_VARIABLE_ID.to_string(), |p| p.selected_id());
        vec![picked, value_id(form, self.value)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.operation {
            self.refresh(form);
        }
        self.message.changed(form, control)
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.pressed(form, control)
    }

    fn message_preview(&self, form: &Form) -> Option<(ControlId, crate::modules::game_wired::message_editor::Preview)> {
        use super::messages::{NOTIFICATION_INFO, WIDE_BUBBLE};
        self.message.preview(form, NOTIFICATION_INFO, crate::modules::game_chat::bubble::ChatKind::Speak, WIDE_BUBBLE, Some(String::new()))
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.variable) {
            p.finalize(history);
        }
        finalize_value(form, self.value, history);
    }
}
