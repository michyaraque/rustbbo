use super::super::super::input_sources::SourceBase;
use super::super::super::sources;
use super::super::super::controls::{Converter, NumberInput};
use super::super::super::form::{Block, Caption, Control, ControlId, Form, List, Text, section};
use super::{Def, Logic, Request, checked, checks, dropdown, dropdown_value, furni_or_users, input, named_number, number, number_value, p, radio, radio_value, set_checked, set_dropdown, set_number, set_radio, set_slider, set_text, slider, slider_value, text, usage_info};

const SCORE_UNLIMITED: i32 = 11;
const DEFAULT_NUMBER_WIDTH: i32 = 45;
const BOT_NAME_LENGTH: usize = 32;
const BOT_NAME_TOOLTIP: &str = "wiredfurni.tooltip.bot.name";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveScore {
    points: ControlId,
    times: ControlId,
    operation: ControlId,
}

impl Logic for GiveScore {
    fn build(form: &mut Form) -> Self {
        let (points, points_block) = slider(form, "wiredfurni.params.setpoints2", "", Converter::Integer, (1, 1000, 1), true);
        let (times, times_block) = slider(
            form,
            "wiredfurni.params.settimesingame",
            "times",
            Converter::CountOrUnlimited(SCORE_UNLIMITED),
            (1, SCORE_UNLIMITED, 1),
            false,
        );
        let operation = radio(form, &[(0, p("points_operation.0")), (1, p("points_operation.1"))], 1);
        form.blocks.extend([points_block, times_block, section(p("points_operation"), Block::Control(operation))]);
        Self { points, times, operation }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let (mut points, times) = (def.int(0), def.int(1));
        let mut negative = 0;
        if points < 0 {
            points = -points;
            negative = 1;
        }
        form.set_visible(self.times, times != 0);
        set_radio(form, self.operation, negative);
        set_slider(form, self.points, points);
        set_slider(form, self.times, if times == 0 { SCORE_UNLIMITED } else { times });
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let points = slider_value(form, self.points);
        let points = if radio_value(form, self.operation) == 1 { -points } else { points };
        let times = slider_value(form, self.times);
        vec![points, if times == SCORE_UNLIMITED { 0 } else { times }]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveScoreToTeam {
    score: GiveScore,
    team: ControlId,
}

impl Logic for GiveScoreToTeam {
    fn build(form: &mut Form) -> Self {
        let score = GiveScore::build(form);
        let teams: Vec<(i32, Caption)> = (1..=4).map(|t| (t, p(&format!("team.{t}")))).collect();
        let team = radio(form, &teams, 2);
        form.blocks.push(section(p("team"), Block::Control(team)));
        Self { score, team }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.score.edit_start(def, form);
        set_radio(form, self.team, def.def.int_params.get(2).copied().unwrap_or(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = self.score.int_params(form);
        params.push(radio_value(form, self.team));
        params
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeUser {
    effect: ControlId,
    cancel: ControlId,
}

impl Logic for FreezeUser {
    fn build(form: &mut Form) -> Self {
        let effect = dropdown(form, (0..=4).map(|d| (d, p(&format!("freeze.effect.{d}")))).collect());
        let cancel = checks(form, vec![(0, p("freeze.cancel_on_teleport"))]);
        let list = List::vertical(vec![Block::Control(effect), Block::Control(cancel)]);
        form.blocks.push(section(p("freeze.effect_selection"), Block::List(list)));
        Self { effect, cancel }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.effect, def.int(0));
        set_checked(form, self.cancel, 0, def.flag(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![dropdown_value(form, self.effect), i32::from(checked(form, self.cancel, 0))]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotFollowAvatar {
    name: ControlId,
    follow: ControlId,
}

impl Logic for BotFollowAvatar {
    fn build(form: &mut Form) -> Self {
        let name = input(form, BOT_NAME_LENGTH, Some(BOT_NAME_TOOLTIP));
        let follow = radio(form, &[(1, p("start.following")), (0, p("stop.following"))], 1);
        let list = List::vertical(vec![Block::Control(name), Block::Control(follow)]);
        form.blocks.push(section(p("bot.name"), Block::List(list)));
        Self { name, follow }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_text(form, self.name, def.string());
        set_radio(form, self.follow, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.follow)]
    }

    fn string_param(&self, form: &Form) -> String {
        text(form, self.name)
    }
}

const BOT_FIGURE_DELIMITER: char = '\t';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotChangeFigure {
    name: ControlId,
    preview: ControlId,
    capture: ControlId,
}

impl Logic for BotChangeFigure {
    fn build(form: &mut Form) -> Self {
        let name = input(form, BOT_NAME_LENGTH, Some(BOT_NAME_TOOLTIP));
        let preview = super::avatar(form);
        let capture = form.add(Control::Button(p("capture.figure")));
        let list = List::vertical(vec![Block::Center(Box::new(Block::Control(preview))), Block::Control(capture)]);
        form.blocks.extend([
            section(p("bot.name"), Block::Control(name)),
            section(p("capture.figure"), Block::List(list)),
        ]);
        Self { name, preview, capture }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let mut parts = def.string().split(BOT_FIGURE_DELIMITER);
        set_text(form, self.name, parts.next().unwrap_or_default());
        super::set_avatar(form, self.preview, parts.next().unwrap_or_default());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        format!(
            "{}{BOT_FIGURE_DELIMITER}{}",
            text(form, self.name),
            super::avatar_figure(form, self.preview)
        )
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.capture { Request::CaptureFigure } else { Request::None }
    }

    fn captured(&mut self, form: &mut Form, value: super::Captured) {
        let super::Captured::Figure(figure) = value else { return };
        super::set_avatar(form, self.preview, &figure);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjustClock {
    seconds: ControlId,
    minutes: ControlId,
    operator: ControlId,
}

impl Logic for AdjustClock {
    fn build(form: &mut Form) -> Self {
        let (seconds, seconds_block) = slider(form, "wiredfurni.params.clock_seconds", "seconds", Converter::Pulses, (0, 119, 1), false);
        let (minutes, minutes_block) = slider(form, "wiredfurni.params.clock_minutes", "minutes", Converter::Integer, (0, 99, 1), false);
        let operator = radio(form, &[(0, p("operator.0")), (1, p("operator.1")), (2, p("operator.2"))], 1);
        form.blocks.extend([section(p("choose_type"), Block::Control(operator)), minutes_block, seconds_block]);
        Self { seconds, minutes, operator }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_slider(form, self.seconds, def.int(0) * 2 + def.int(2));
        set_slider(form, self.minutes, def.int(1));
        set_radio(form, self.operator, def.int(3));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let seconds = slider_value(form, self.seconds);
        vec![seconds.div_euclid(2), slider_value(form, self.minutes), seconds.rem_euclid(2), radio_value(form, self.operator)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveEffect {
    effect: ControlId,
    priority: ControlId,
    kind: ControlId,
}

impl Logic for GiveEffect {
    fn build(form: &mut Form) -> Self {
        let effect = number(form, NumberInput::new(13, 0, 10_000, DEFAULT_NUMBER_WIDTH, 0, false));
        let priority = number(form, NumberInput::new(2, 0, 2, DEFAULT_NUMBER_WIDTH, 0, false));
        let kind = radio(form, &[(0, p("give_effect.type.0")), (1, p("give_effect.type.1"))], 2);
        form.blocks.extend([
            section(p("give_effect.id"), Block::Control(effect)),
            section(p("give_effect.priority"), Block::Control(priority)),
            section(p("give_effect.type"), Block::Control(kind)),
        ]);
        Self { effect, priority, kind }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.effect, def.int(0));
        set_number(form, self.priority, def.int(1));
        set_radio(form, self.kind, i32::from(def.flag(2)));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.effect), number_value(form, self.priority), radio_value(form, self.kind)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideHeight {
    kind: ControlId,
    height: ControlId,
}

impl OverrideHeight {
    fn refresh(&self, form: &mut Form) {
        let disabled = radio_value(form, self.kind) == 1;
        form.set_section_disabled(self.height, disabled);
    }
}

impl Logic for OverrideHeight {
    fn build(form: &mut Form) -> Self {
        let kind = radio(form, &[(0, p("override_height.type.0")), (1, p("override_height.type.1"))], 1);
        let (height, height_block) = slider(form, "wiredfurni.params.override_height.height", "", Converter::Integer, (0, 8000, 1), true);
        form.blocks.extend([section(p("override_height.type"), Block::Control(kind)), height_block]);
        Self { kind, height }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_slider(form, self.height, def.int(0));
        set_radio(form, self.kind, i32::from(def.flag(1)));
        self.refresh(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![slider_value(form, self.height), radio_value(form, self.kind)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.kind {
            self.refresh(form);
        }
        Request::None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetClickSettings {
    user: ControlId,
    furni: ControlId,
}

impl Logic for SetClickSettings {
    fn build(form: &mut Form) -> Self {
        let user = dropdown(form, (0..3).map(|i| (i, p(&format!("click_settings.user.{i}")))).collect());
        let furni = dropdown(form, (0..2).map(|i| (i, p(&format!("click_settings.furni.{i}")))).collect());
        form.blocks.extend([section(p("click_settings.user"), Block::Control(user)), section(p("click_settings.furni"), Block::Control(furni))]);
        Self { user, furni }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.user, def.int(0));
        set_dropdown(form, self.furni, def.int(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![dropdown_value(form, self.user), dropdown_value(form, self.furni)]
    }
}

const LOG_MESSAGE_LENGTH: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteToLogs {
    level: ControlId,
    message: ControlId,
}

impl Logic for WriteToLogs {
    fn build(form: &mut Form) -> Self {
        let level = dropdown(form, (0..4).map(|i| (i, p(&format!("write_to_logs.log_level.{i}")))).collect());
        let message = input(form, LOG_MESSAGE_LENGTH, None);
        form.blocks.extend([
            section(p("write_to_logs.log_level.title"), Block::Control(level)),
            section(p("write_to_logs.log_message.title"), Block::Control(message)),
        ]);
        Self { level, message }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_dropdown(form, self.level, def.int(0));
        set_text(form, self.message, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![dropdown_value(form, self.level)]
    }

    fn string_param(&self, form: &Form) -> String {
        text(form, self.message)
    }
}

const GROUP_OFFSET: (i32, i32) = (-64, 64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveAsGroup {
    users: bool,
    x: ControlId,
    y: ControlId,
}

impl Logic for MoveAsGroup {
    fn build(form: &mut Form) -> Self {
        let offset = || NumberInput::new(0, GROUP_OFFSET.0, GROUP_OFFSET.1, DEFAULT_NUMBER_WIDTH, 0, false);
        let (x, x_row) = named_number(form, offset(), "wiredfurni.params.place_furni.offsets.x");
        let (y, y_row) = named_number(form, offset(), "wiredfurni.params.place_furni.offsets.y");
        form.blocks.extend([
            usage_info(form, "wiredfurni.params.move_as_group.usage_info"),
            section(p("place_furni.offsets"), Block::List(List::vertical(vec![x_row, y_row]))),
        ]);
        Self { users: true, x, y }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.users = def.flag(0);
        set_number(form, self.x, def.int(1));
        set_number(form, self.y, def.int(2));
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.users)
    }

    fn set_merged_type(&mut self, _form: &mut Form, _id: usize, target: i32) {
        self.users = target == sources::USERS;
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(self.users), number_value(form, self.x), number_value(form, self.y)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendSignal {
    options: ControlId,
}

impl Logic for SendSignal {
    fn build(form: &mut Form) -> Self {
        let options = checks(form, vec![(0, p("signal.split_furni")), (1, p("signal.split_users"))]);
        form.blocks.push(section(p("signal.send_options"), Block::Control(options)));
        Self { options }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_checked(form, self.options, 0, def.flag(0));
        set_checked(form, self.options, 1, def.flag(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(checked(form, self.options, 0)), i32::from(checked(form, self.options, 1))]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        let Some(option) = (control == self.options).then(|| form.checks(control).and_then(|c| c.last_toggled)).flatten() else {
            return Request::None;
        };
        if !checked(form, control, option) {
            return Request::None;
        }
        Request::Confirm {
            title: "${wiredfurni.params.signal_warning.title}",
            body: "${wiredfurni.params.signal_warning.desc}",
            undo: (control, option),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelTransaction {
    criteria: ControlId,
}

impl Logic for CancelTransaction {
    fn build(form: &mut Form) -> Self {
        let criteria =
            radio(form, &[(0, p("cancel_transaction.match_criteria.0")), (1, p("cancel_transaction.match_criteria.1"))], 1);
        form.blocks.extend([
            usage_info(form, "wiredfurni.params.cancel_transaction.usage_info"),
            section(p("cancel_transaction.match_criteria"), Block::Control(criteria)),
        ]);
        Self { criteria }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.criteria, def.int(0));
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Furni && id == 0 && radio_value(form, self.criteria) == 1
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.criteria)]
    }
}

const TRACK_ID_LENGTH: usize = 100;
const TRACK_ID_RESTRICT: &str = "^\t";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetRewardTrack {
    track: ControlId,
}

impl Logic for ResetRewardTrack {
    fn build(form: &mut Form) -> Self {
        let track = input(form, TRACK_ID_LENGTH, None);
        if let Some(t) = form.input_mut(track) {
            t.restrict = Some(TRACK_ID_RESTRICT);
        }
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(Caption::key("wiredfurni.params.reward_track.track_id")) };
        let row = List::line(vec![Block::Text(label), Block::Control(track)]);
        form.blocks.push(section(p("reward_track.reset.track"), Block::List(row)));
        Self { track }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_text(form, self.track, def.string());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        text(form, self.track)
    }
}

const TRANSPARENCY_SELECTED_USERS: i32 = 0;
const TRANSPARENCY_EVERYONE: i32 = 1;
const TRANSPARENCY_INVISIBLE: i32 = 100;
const TRANSPARENCY_EVERYONE_INFO: (&str, &str) = (
    "wiredfurni.params.furni_visualization.audience.everyone_info.title",
    "wiredfurni.params.furni_visualization.audience.everyone_info.body",
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFurniTransparency {
    audience: ControlId,
    visibility: ControlId,
    click_through: ControlId,
    easing: ControlId,
    target_users: bool,
    everyone_info_shown: bool,
}

impl Logic for SetFurniTransparency {
    fn build(form: &mut Form) -> Self {
        let audience = dropdown(
            form,
            vec![
                (TRANSPARENCY_SELECTED_USERS, p("furni_visualization.audience.selected_users")),
                (TRANSPARENCY_EVERYONE, p("furni_visualization.audience.everyone")),
            ],
        );
        let visibility = radio(
            form,
            &[
                (0, p("set_furni_transparency.visible")),
                (TRANSPARENCY_INVISIBLE, p("set_furni_transparency.invisible")),
            ],
            1,
        );
        let click_through = checks(form, vec![(0, p("set_furni_transparency.allow_click_through"))]);
        let easing = dropdown(
            form,
            (0..=4).map(|i| (i, p(&format!("set_furni_transparency.easing.{i}")))).collect(),
        );
        form.blocks.extend([
            section(p("furni_visualization.audience"), Block::Control(audience)),
            section(p("set_furni_transparency.visibility"), Block::Control(visibility)),
            section(p("set_furni_transparency.click_handling"), Block::Control(click_through)),
            section(p("set_furni_transparency.easing"), Block::Control(easing)),
        ]);
        Self { audience, visibility, click_through, easing, target_users: false, everyone_info_shown: false }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.target_users = def.flag(4);
        let everyone = def.flag(0);
        self.everyone_info_shown = everyone;
        set_dropdown(form, self.audience, if everyone { TRANSPARENCY_EVERYONE } else { TRANSPARENCY_SELECTED_USERS });
        set_radio(form, self.visibility, if def.int(1) == TRANSPARENCY_INVISIBLE { TRANSPARENCY_INVISIBLE } else { 0 });
        set_checked(form, self.click_through, 0, def.flag(2));
        set_dropdown(form, self.easing, def.int(3));
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
        }
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Merged && id == 1 && dropdown_value(form, self.audience) == TRANSPARENCY_EVERYONE
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![
            i32::from(dropdown_value(form, self.audience) == TRANSPARENCY_EVERYONE),
            radio_value(form, self.visibility),
            i32::from(checked(form, self.click_through, 0)),
            dropdown_value(form, self.easing),
            i32::from(self.target_users),
        ]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.audience
            && dropdown_value(form, self.audience) == TRANSPARENCY_EVERYONE
            && !self.everyone_info_shown
        {
            self.everyone_info_shown = true;
            return Request::Alert { title: TRANSPARENCY_EVERYONE_INFO.0, body: TRANSPARENCY_EVERYONE_INFO.1 };
        }
        Request::None
    }
}

const BOT_HAND_ITEMS: [i32; 11] = [0, 2, 5, 7, 8, 9, 10, 27, 1126, 1127, 1128];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotGiveHandItem {
    usage: ControlId,
    name: ControlId,
    item: ControlId,
    capture: ControlId,
}

impl Logic for BotGiveHandItem {
    fn build(form: &mut Form) -> Self {
        let usage = checks(form, vec![(0, p("bot.usage"))]);
        let name = input(form, BOT_NAME_LENGTH, Some(BOT_NAME_TOOLTIP));
        let item = super::hand_items(form, &BOT_HAND_ITEMS);
        let capture = form.add(Control::Button(p("capture.handitem")));
        form.blocks.extend([
            section(p("bot.name"), Block::List(List::vertical(vec![Block::Control(usage), Block::Control(name)]))),
            section(p("handitem"), Block::List(List::vertical(vec![Block::Control(item), Block::Control(capture)]))),
        ]);
        Self { usage, name, item, capture }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let used = !def.string().is_empty();
        set_text(form, self.name, def.string());
        set_checked(form, self.usage, 0, used);
        form.set_visible(self.name, used);
        super::select_hand_item(form, self.item, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let item = dropdown_value(form, self.item);
        vec![if item == -1 { 0 } else { item }]
    }

    fn string_param(&self, form: &Form) -> String {
        if checked(form, self.usage, 0) { text(form, self.name) } else { String::new() }
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.usage {
            let used = checked(form, self.usage, 0);
            form.set_visible(self.name, used);
        }
        Request::None
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.capture { Request::CaptureHandItem } else { Request::None }
    }

    fn captured(&mut self, form: &mut Form, value: super::Captured) {
        let super::Captured::HandItem(item) = value else { return };
        super::select_hand_item(form, self.item, item);
    }
}
