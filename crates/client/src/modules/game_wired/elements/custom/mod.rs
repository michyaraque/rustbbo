mod actions;
mod actions_performed;
mod addons;
mod chests;
mod cinematics;
mod conditions;
mod context_menu;
mod contracts;
mod definitions;
mod groups;
mod highlight;
mod level_up;
mod link_dataframe;
mod messages;
mod place_furni;
mod placeholders;
mod progress;
mod projectile;
mod rewards;
mod room_selectors;
mod speech;
#[cfg(test)]
mod tests;
mod time;
mod trax;
mod triggers;
mod ui;
mod users;
mod variable_fx;
mod variables;

use proto::messages::WiredDefinition;

use super::super::controls::{Converter, NumberInput, SliderSection, TextInput};
use super::super::form::{
    Avatar, Block, Caption, Checks, Control, ControlId, DetachedId, Dropdown, DropdownOption, DropdownWidth, Form, Ink, List, Radio,
    RadioItem, Text, collapsible, section,
};
use super::super::input_sources::SourceBase;
use super::super::sources;
use crate::modules::game_wired::message_editor::Preview;
use crate::modules::game_wired::varpick::History;

pub struct Def<'a> {
    pub def: &'a WiredDefinition,
    pub context: super::EditContext<'a>,
}

impl Def<'_> {
    pub fn int(&self, i: usize) -> i32 {
        self.def.int_params.get(i).copied().unwrap_or(0)
    }

    pub fn flag(&self, i: usize) -> bool {
        self.int(i) == 1
    }

    pub fn string(&self) -> &str {
        &self.def.string_param
    }

    pub fn variable(&self, i: usize) -> &str {
        self.def.variable_ids.get(i).map_or(crate::modules::game_wired::variables::NO_VARIABLE_ID, String::as_str)
    }

    pub fn variables(&self) -> &[proto::messages::WiredVariable] {
        self.context.variables.unwrap_or(&[])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    None,
    Link(&'static str),
    Confirm { title: &'static str, body: &'static str, undo: (ControlId, i32) },
    Alert { title: &'static str, body: &'static str },
    CaptureHandItem,
    CaptureFigure,
    SynchronizeSharedAddons,
    InsertText { area: ControlId, text: String },
    GenerateApiKey { read: bool },
    Copy { text: String, notice: &'static str },
    Area(super::super::area::AreaRequest),
    PreferNeighborhood(super::super::neighborhood::Size),
    PreviewSample(i32),
    StopSamplePreview,
    RememberVariable(ControlId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captured {
    HandItem(i32),
    Figure(String),
    AreaReady,
    Area(crate::scene::area_selection::Area),
    ApiKey { read: bool, key: String },
}

pub trait Logic: Sized {
    fn build(form: &mut Form) -> Self;
    fn edit_start(&mut self, def: &Def, form: &mut Form);
    fn int_params(&self, form: &Form) -> Vec<i32>;

    fn string_param(&self, _form: &Form) -> String {
        String::new()
    }

    fn variable_ids(&self, _form: &Form) -> Vec<String> {
        Vec::new()
    }

    fn changed(&mut self, _form: &mut Form, _control: ControlId) -> Request {
        Request::None
    }

    fn pressed(&mut self, _form: &mut Form, _control: ControlId) -> Request {
        Request::None
    }

    fn detached_closed(&mut self, form: &mut Form, detached: DetachedId) -> Request {
        form.show_detached(detached, false);
        Request::None
    }

    fn opened(&self) -> Request {
        Request::None
    }

    fn closed(&self) -> Request {
        Request::None
    }

    fn width_modifier(&self) -> Option<f32> {
        None
    }

    fn adjust_sources(&self, _form: &Form, _def: &mut WiredDefinition) {}

    fn captured(&mut self, _form: &mut Form, _value: Captured) {}

    fn area(&self) -> Option<(ControlId, crate::scene::area_selection::Area)> {
        None
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        sources::FURNI
    }

    fn set_merged_type(&mut self, _form: &mut Form, _id: usize, _target: i32) {}

    fn source_disabled(&self, _form: &Form, _base: SourceBase, _id: usize) -> bool {
        false
    }

    fn wants_guilds(&self) -> bool {
        false
    }

    fn time_based(&self) -> bool {
        false
    }

    fn confirmation(&self, _form: &Form) -> Option<(&'static str, &'static str)> {
        None
    }

    fn initial_variable_name(&self, _def: &WiredDefinition) -> Option<String> {
        None
    }

    fn header_sources(&self) -> Option<ControlId> {
        None
    }

    fn guilds(&mut self, _form: &mut Form, _guilds: &[proto::messages::GroupEntry]) {}

    fn validate(&self, _form: &Form) -> Option<String> {
        None
    }

    fn message_preview(&self, _form: &Form) -> Option<(ControlId, Preview)> {
        None
    }

    fn form_problem(&self, _form: &Form) -> Option<Caption> {
        None
    }

    fn finalize(&mut self, _form: &mut Form, _history: &mut History) {}
}

macro_rules! customs {
    ($($name:ident => $ty:ty),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Kind { $($name),* }

        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum Custom { $($name($ty)),* }

        impl Kind {
            pub fn build(self, form: &mut Form) -> Custom {
                match self { $(Self::$name => Custom::$name(<$ty as Logic>::build(form))),* }
            }
        }

        impl Custom {
            pub fn edit_start(&mut self, def: &Def, form: &mut Form) {
                match self { $(Self::$name(l) => l.edit_start(def, form)),* }
            }

            pub fn int_params(&self, form: &Form) -> Vec<i32> {
                match self { $(Self::$name(l) => l.int_params(form)),* }
            }

            pub fn string_param(&self, form: &Form) -> String {
                match self { $(Self::$name(l) => l.string_param(form)),* }
            }

            pub fn variable_ids(&self, form: &Form) -> Vec<String> {
                match self { $(Self::$name(l) => l.variable_ids(form)),* }
            }

            pub fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                match self { $(Self::$name(l) => l.changed(form, control)),* }
            }

            pub fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
                match self { $(Self::$name(l) => l.pressed(form, control)),* }
            }

            pub fn detached_closed(&mut self, form: &mut Form, detached: DetachedId) -> Request {
                match self { $(Self::$name(l) => l.detached_closed(form, detached)),* }
            }

            pub fn opened(&self) -> Request {
                match self { $(Self::$name(l) => l.opened()),* }
            }

            pub fn closed(&self) -> Request {
                match self { $(Self::$name(l) => l.closed()),* }
            }

            pub fn width_modifier(&self) -> Option<f32> {
                match self { $(Self::$name(l) => l.width_modifier()),* }
            }

            pub fn adjust_sources(&self, form: &Form, def: &mut WiredDefinition) {
                match self { $(Self::$name(l) => l.adjust_sources(form, def)),* }
            }

            pub fn captured(&mut self, form: &mut Form, value: Captured) {
                match self { $(Self::$name(l) => l.captured(form, value)),* }
            }

            pub fn area(&self) -> Option<(ControlId, crate::scene::area_selection::Area)> {
                match self { $(Self::$name(l) => l.area()),* }
            }

            pub fn merged_type(&self, form: &Form, id: usize) -> i32 {
                match self { $(Self::$name(l) => l.merged_type(form, id)),* }
            }

            pub fn set_merged_type(&mut self, form: &mut Form, id: usize, target: i32) {
                match self { $(Self::$name(l) => l.set_merged_type(form, id, target)),* }
            }

            pub fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
                match self { $(Self::$name(l) => l.source_disabled(form, base, id)),* }
            }

            pub fn wants_guilds(&self) -> bool {
                match self { $(Self::$name(l) => l.wants_guilds()),* }
            }

            pub fn time_based(&self) -> bool {
                match self { $(Self::$name(l) => l.time_based()),* }
            }

            pub fn confirmation(&self, form: &Form) -> Option<(&'static str, &'static str)> {
                match self { $(Self::$name(l) => l.confirmation(form)),* }
            }

            pub fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
                match self { $(Self::$name(l) => l.initial_variable_name(def)),* }
            }

            pub fn header_sources(&self) -> Option<ControlId> {
                match self { $(Self::$name(l) => l.header_sources()),* }
            }

            pub fn guilds(&mut self, form: &mut Form, guilds: &[proto::messages::GroupEntry]) {
                match self { $(Self::$name(l) => l.guilds(form, guilds)),* }
            }

            pub fn validate(&self, form: &Form) -> Option<String> {
                match self { $(Self::$name(l) => l.validate(form)),* }
            }

            pub fn message_preview(&self, form: &Form) -> Option<(ControlId, Preview)> {
                match self { $(Self::$name(l) => l.message_preview(form)),* }
            }

            pub fn form_problem(&self, form: &Form) -> Option<Caption> {
                match self { $(Self::$name(l) => l.form_problem(form)),* }
            }

            pub fn finalize(&mut self, form: &mut Form, history: &mut History) {
                match self { $(Self::$name(l) => l.finalize(form, history)),* }
            }
        }
    };
}

customs! {
    ClockReachTime => triggers::ClockReachTime,
    TransactionCompleted => triggers::TransactionCompleted,
    TransactionFailed => triggers::TransactionFailed,
    RoomInitialized => triggers::RoomInitialized,
    GiveScore => actions::GiveScore,
    GiveScoreToTeam => actions::GiveScoreToTeam,
    FreezeUser => actions::FreezeUser,
    BotFollowAvatar => actions::BotFollowAvatar,
    BotChangeFigure => actions::BotChangeFigure,
    SetFurniTransparency => actions::SetFurniTransparency,
    AdjustClock => actions::AdjustClock,
    GiveEffect => actions::GiveEffect,
    OverrideHeight => actions::OverrideHeight,
    SetClickSettings => actions::SetClickSettings,
    WriteToLogs => actions::WriteToLogs,
    MoveAsGroup => actions::MoveAsGroup,
    WearingEffect => conditions::WearingEffect,
    FacingDirection => conditions::FacingDirection,
    SendSignal => actions::SendSignal,
    CancelTransaction => actions::CancelTransaction,
    ResetRewardTrack => actions::ResetRewardTrack,
    BotGiveHandItem => actions::BotGiveHandItem,
    ClockTimeMatches => conditions::ClockTimeMatches,
    LevelMatches => conditions::LevelMatches,
    InputSourceQuantity => conditions::InputSourceQuantity,
    TriggererMatches => conditions::TriggererMatches,
    HasHandItem => conditions::HasHandItem,
    DateRangeActive => conditions::DateRangeActive,
    RemoveVariable => variables::RemoveVariable,
    HasVariable => variables::HasVariable,
    VariableValue => variables::VariableValue,
    ChangeVariable => variables::ChangeVariable,
    GiveVariable => variables::GiveVariable,
    VariableAge => variables::VariableAge,
    FurniVariableFilter => variables::FurniVariableFilter,
    UserVariableFilter => variables::UserVariableFilter,
    FurniWithVariable => variables::FurniWithVariable,
    UsersWithVariable => variables::UsersWithVariable,
    VariableUpdate => variables::VariableUpdate,
    FurniSelectorFilter => chests::FurniSelectorFilter,
    UserSelectorFilter => chests::UserSelectorFilter,
    RemoteSelector => chests::RemoteSelector,
    UsersWithHandItem => chests::UsersWithHandItem,
    UsersByName => chests::UsersByName,
    ChestHasAmount => chests::ChestHasAmount,
    ChestHasItemTypes => chests::ChestHasItemTypes,
    GiveCurrencyFromChest => chests::GiveCurrencyFromChest,
    GiveItemsFromChest => chests::GiveItemsFromChest,
    ConditionEvaluation => addons::ConditionEvaluation,
    JumpStrength => addons::JumpStrength,
    AchievementEnabler => addons::AchievementEnabler,
    TextConnector => addons::TextConnector,
    AddonImport => addons::AddonImport,
    AddonShare => addons::AddonShare,
    LinkSpeaker => addons::LinkSpeaker,
    VariablesWebApi => addons::VariablesWebApi,
    ActorIsGroupMember => groups::ActorIsGroupMember,
    UsersInGroup => groups::UsersInGroup,
    GroupMembershipChange => groups::GroupMembershipChange,
    OfferGroupMembership => groups::OfferGroupMembership,
    RevokeGroupMembership => groups::RevokeGroupMembership,
    RenamePet => users::RenamePet,
    UserWalkToFurni => users::UserWalkToFurni,
    MoveTowards => users::MoveTowards,
    SetSandboxUserEffect => users::SetSandboxUserEffect,
    SetUserEffect => users::SetUserEffect,
    UserEffectMatches => users::UserEffectMatches,
    WiredUIIsOpen => ui::WiredUIIsOpen,
    ReceiveUIInput => ui::ReceiveUIInput,
    SetSpeechVisibility => speech::SetSpeechVisibility,
    SetFurniHighlight => highlight::SetFurniHighlight,
    OpenWiredUI => cinematics::OpenWiredUI,
    CloseWiredUI => cinematics::CloseWiredUI,
    StartCinematic => cinematics::StartCinematic,
    EndCinematic => cinematics::EndCinematic,
    CinematicShake => cinematics::CinematicShake,
    CinematicZoom => cinematics::CinematicZoom,
    CinematicMove => cinematics::CinematicMove,
    CinematicFollow => cinematics::CinematicFollow,
    CinematicCloseSpeech => cinematics::CinematicCloseSpeech,
    CinematicDarkness => cinematics::CinematicDarkness,
    CinematicFx => cinematics::CinematicFx,
    CinematicSpeech => cinematics::CinematicSpeech,
    PlayTraxSound => trax::PlayTraxSound,
    UserClicksContextMenu => ui::UserClicksContextMenu,
    PerformAction => actions_performed::PerformAction,
    IsPerformingAction => actions_performed::IsPerformingAction,
    UsersPerformingAction => actions_performed::UsersPerformingAction,
    TimeMatches => time::TimeMatches,
    DateMatches => time::DateMatches,
    FurniVariable => definitions::FurniVariable,
    UserVariable => definitions::UserVariable,
    GlobalVariable => definitions::GlobalVariable,
    ContextVariable => definitions::ContextVariable,
    ReferenceVariable => definitions::ReferenceVariable,
    QuestVariable => definitions::QuestVariable,
    QuestChainVariable => definitions::QuestChainVariable,
    EchoVariable => definitions::EchoVariable,
    DailyTaskVariable => definitions::DailyTaskVariable,
    PointerVariable => definitions::PointerVariable,
    RelativeFurniMove => progress::RelativeFurniMove,
    ProgressAchievement => progress::ProgressAchievement,
    ProgressRewardTrack => progress::ProgressRewardTrack,
    ReceiveLinkMessage => progress::ReceiveLinkMessage,
    UsernamePlaceholder => placeholders::UsernamePlaceholder,
    FurniNamePlaceholder => placeholders::FurniNamePlaceholder,
    VariableCapturer => placeholders::VariableCapturer,
    ChestItemTypeScanner => placeholders::ChestItemTypeScanner,
    VariableTimeUtil => placeholders::VariableTimeUtil,
    VariablePlaceholder => placeholders::VariablePlaceholder,
    GlobalPlaceholder => placeholders::GlobalPlaceholder,
    Chat => messages::Chat,
    BotTalk => messages::BotTalk,
    BotTalkDirectToAvatar => messages::BotTalkDirectToAvatar,
    SendLinkMessage => messages::SendLinkMessage,
    ContextMenuAddon => context_menu::ContextMenuAddon,
    VariableFxHealthPoints => variable_fx::HealthPoints,
    VariableFxProgressBar => variable_fx::ProgressBar,
    VariableFxLevellingProgress => variable_fx::LevellingProgress,
    VariableFxStatusBar => variable_fx::StatusBar,
    VariableFxBossBar => variable_fx::BossBar,
    VariableFxNumberDisplay => variable_fx::NumberDisplay,
    VariableLevelUp => level_up::VariableLevelUp,
    Projectile => projectile::Projectile,
    InArea => room_selectors::InArea,
    PlaceFurni => place_furni::PlaceFurni,
    InNeighborhood => room_selectors::InNeighborhood,
    GiveReward => rewards::GiveReward,
    InitiateTransaction => contracts::InitiateTransaction,
    CustomContract => contracts::CustomContract,
    SendLinkDataframe => link_dataframe::SendLinkDataframe,
    ReceiveLinkDataframe => link_dataframe::ReceiveLinkDataframe,
}

fn furni_or_users(users: bool) -> i32 {
    if users { sources::USERS } else { sources::FURNI }
}

pub fn p(name: &str) -> Caption {
    Caption::params(name)
}

pub fn slider(form: &mut Form, key: &str, param: &str, converter: Converter, range: (i32, i32, i32), number: bool) -> (ControlId, Block) {
    form.slider_block(SliderSection::new(key, param, converter, range.0, range.1, range.2, number))
}

pub fn radio(form: &mut Form, options: &[(i32, Caption)], columns: usize) -> ControlId {
    let items = options.iter().map(|(id, c)| RadioItem::text(*id, c.clone())).collect();
    form.add(Control::Radio(Radio::grid(items, columns)))
}

pub fn checks(form: &mut Form, options: Vec<(i32, Caption)>) -> ControlId {
    form.add(Control::Checks(Checks::new(options)))
}

pub fn dropdown(form: &mut Form, options: Vec<(i32, Caption)>) -> ControlId {
    let mut d = Dropdown::new(DropdownWidth::Flexible);
    d.reinit(options.into_iter().map(|(id, c)| DropdownOption::new(id, c)).collect(), 0);
    form.add(Control::Dropdown(d))
}

pub fn number(form: &mut Form, n: NumberInput) -> ControlId {
    form.add(Control::Number(n))
}

pub fn named_number(form: &mut Form, n: NumberInput, name: &str) -> (ControlId, Block) {
    let id = number(form, n);
    let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(Caption::key(name)) };
    (id, Block::List(List::line(vec![Block::Text(label), Block::Control(id)])))
}

pub fn input(form: &mut Form, max_chars: usize, tooltip: Option<&str>) -> ControlId {
    let mut t = TextInput::new(max_chars);
    t.tooltip = tooltip.map(str::to_string);
    form.add(Control::Input(t))
}

pub fn avatar(form: &mut Form) -> ControlId {
    form.add(Control::Avatar(Avatar::default()))
}

pub fn avatar_figure(form: &Form, id: ControlId) -> String {
    form.avatar(id).map(|a| a.figure.clone()).unwrap_or_default()
}

pub fn set_avatar(form: &mut Form, id: ControlId, figure: &str) {
    if let Some(a) = form.avatar_mut(id) {
        a.figure = figure.to_string();
    }
}

pub fn usage_info(key: &str) -> Block {
    let text = super::super::form::Text::multiline(Caption::key(key)).colored(Ink::Soft);
    section(p("general_box_info"), Block::Text(text))
}

pub fn expanded_usage_info(form: &mut Form, key: &str) -> Block {
    let text = Text::multiline(Caption::key(key)).colored(Ink::Soft);
    let open = form.add(Control::Expand(true));
    collapsible(p("general_box_info"), Block::Text(text), open)
}

pub fn radio_value(form: &Form, id: ControlId) -> i32 {
    form.radio(id).map_or(0, |r| r.selected)
}

pub fn set_radio(form: &mut Form, id: ControlId, value: i32) {
    if let Some(r) = form.radio_mut(id) {
        r.select(value);
    }
}

pub fn slider_value(form: &Form, id: ControlId) -> i32 {
    form.slider(id).map_or(0, SliderSection::value)
}

pub fn set_slider(form: &mut Form, id: ControlId, value: i32) {
    if let Some(s) = form.slider_mut(id) {
        s.set_value(value);
    }
}

pub fn number_value(form: &Form, id: ControlId) -> i32 {
    form.number(id).map_or(0, |n| n.value)
}

pub fn set_number(form: &mut Form, id: ControlId, value: i32) {
    if let Some(n) = form.number_mut(id) {
        n.set_value(value);
    }
}

pub fn dropdown_value(form: &Form, id: ControlId) -> i32 {
    form.dropdown(id).map_or(0, |d| d.selected)
}

pub fn set_dropdown(form: &mut Form, id: ControlId, value: i32) {
    if let Some(d) = form.dropdown_mut(id)
        && d.options.iter().any(|o| o.id == value)
    {
        d.selected = value;
    }
}

pub fn checked(form: &Form, id: ControlId, option: i32) -> bool {
    form.checks(id).is_some_and(|c| c.get(option))
}

pub fn set_checked(form: &mut Form, id: ControlId, option: i32, on: bool) {
    if let Some(c) = form.checks_mut(id) {
        c.set(option, on);
    }
}

pub fn text(form: &Form, id: ControlId) -> String {
    form.input(id).map(|t| t.text.clone()).unwrap_or_default()
}

pub fn set_text(form: &mut Form, id: ControlId, value: &str) {
    if let Some(t) = form.input_mut(id) {
        t.set(value);
    }
}

pub fn hand_items(form: &mut Form, codes: &[i32]) -> ControlId {
    dropdown(form, codes.iter().map(|&c| (c, Caption::key(format!("handitem{c}")))).collect())
}

pub fn select_hand_item(form: &mut Form, id: ControlId, code: i32) {
    let Some(d) = form.dropdown_mut(id) else { return };
    if code >= 0 && !d.options.iter().any(|o| o.id == code) {
        d.options.push(DropdownOption::new(code, Caption::key(format!("handitem{code}"))));
    }
    let options = std::mem::take(&mut d.options);
    d.reinit(options, code);
}
