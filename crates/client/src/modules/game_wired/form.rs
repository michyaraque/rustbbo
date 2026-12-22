use super::controls::{Delay, DelayMode, NumberInput, SliderSection, TextInput};
use super::fx_preview::FxPreview;
use super::palette::Palette;
use super::input_sources::{PickSlot, SourceControl};
use super::sources::SourceTypes;
use super::style::{Metrics, StyleKind};
use super::trax::{PackGrid, SamplePad};
use super::value::ValueOrVariable;
use crate::modules::game_wired::varpick::VariablePicker;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlId(pub usize);

impl ControlId {
    pub fn avatar_slot(self) -> String {
        format!("wired_{}_avatar", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caption {
    Key(String),
    Raw(String),
    Params { key: String, params: Vec<(&'static str, String)> },
    Replaced { key: String, replacements: Vec<(String, String)> },
    Joined(Vec<Caption>),
    Filled { key: String, params: Vec<(&'static str, Caption)> },
}

impl Caption {
    pub fn key(key: impl Into<String>) -> Self {
        Self::Key(key.into())
    }

    pub fn params(key: impl Into<String>) -> Self {
        Self::Key(format!("wiredfurni.params.{}", key.into()))
    }

    pub fn localized<F: Fn(&str) -> Option<String>>(&self, text: &F) -> String {
        let named = |key: &String| text(key).unwrap_or_else(|| key.clone());
        match self {
            Self::Raw(raw) => raw.clone(),
            Self::Key(key) => named(key),
            Self::Replaced { key, replacements } => replacements.iter().fold(named(key), |text, (from, to)| text.replace(from.as_str(), to)),
            Self::Joined(parts) => parts.iter().map(|p| p.localized(text)).collect::<Vec<_>>().join(" "),
            Self::Params { key, params } => params.iter().fold(named(key), |text, (name, value)| text.replace(&format!("%{name}%"), value)),
            Self::Filled { key, params } => {
                params.iter().fold(named(key), |filled, (name, value)| filled.replace(&format!("%{name}%"), &value.localized(text)))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioItem {
    pub id: i32,
    pub caption: Caption,
    pub icon: Option<&'static str>,
    pub new_line: bool,
    pub under: Option<Block>,
    pub beside: Option<Block>,
    pub disabled: bool,
}

impl RadioItem {
    pub fn text(id: i32, caption: Caption) -> Self {
        Self { id, caption, icon: None, new_line: false, under: None, beside: None, disabled: false }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Radio {
    pub items: Vec<RadioItem>,
    pub columns: usize,
    pub selected: i32,
}

impl Radio {
    pub fn new(options: Vec<(i32, Caption)>) -> Self {
        Self::grid(options.into_iter().map(|(id, caption)| RadioItem::text(id, caption)).collect(), 1)
    }

    pub fn grid(items: Vec<RadioItem>, columns: usize) -> Self {
        let mut radio = Self { items, columns, selected: 0 };
        radio.select(0);
        radio
    }

    pub fn select(&mut self, id: i32) {
        if self.items.iter().any(|o| o.id == id) {
            self.selected = id;
        }
    }

    pub fn is_disabled(&self, id: i32) -> bool {
        self.items.iter().any(|o| o.id == id && o.disabled)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checks {
    pub options: Vec<(i32, Caption)>,
    pub selected: Vec<bool>,
    pub disabled: Vec<bool>,
    pub under: Vec<Option<Block>>,
    pub beside: Vec<Option<Block>>,
    pub icons: Vec<Option<String>>,
    pub columns: usize,
    pub last_toggled: Option<i32>,
}

impl Checks {
    pub fn new(options: Vec<(i32, Caption)>) -> Self {
        let options: Vec<(i32, Caption)> =
            options.into_iter().enumerate().map(|(i, (id, c))| (if id == -1 { i as i32 } else { id }, c)).collect();
        let selected = vec![false; options.len()];
        let disabled = vec![false; options.len()];
        let under = vec![None; options.len()];
        let beside = vec![None; options.len()];
        let icons = vec![None; options.len()];
        Self { options, selected, disabled, under, beside, icons, columns: 1, last_toggled: None }
    }

    pub fn bare() -> Self {
        Self::new(vec![(0, Caption::Raw(String::new()))])
    }

    pub fn is_bare(&self) -> bool {
        matches!(self.options.as_slice(), [(_, Caption::Raw(text))] if text.is_empty())
    }

    pub fn with_beside(mut self, id: i32, block: Block) -> Self {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.beside[i] = Some(block);
        }
        self
    }

    pub fn with_under(mut self, id: i32, block: Block) -> Self {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.under[i] = Some(block);
        }
        self
    }

    pub fn is_disabled(&self, id: i32) -> bool {
        self.options.iter().position(|(o, _)| *o == id).is_some_and(|i| self.disabled[i])
    }

    pub fn set_disabled(&mut self, id: i32, disabled: bool) {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.disabled[i] = disabled;
        }
    }

    pub fn get(&self, id: i32) -> bool {
        self.options.iter().position(|(o, _)| *o == id).is_some_and(|i| self.selected[i])
    }

    pub fn set(&mut self, id: i32, on: bool) {
        if let Some(i) = self.options.iter().position(|(o, _)| *o == id) {
            self.selected[i] = on;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropdownOption {
    pub id: i32,
    pub caption: Caption,
    pub advanced: bool,
}

impl DropdownOption {
    pub fn new(id: i32, caption: Caption) -> Self {
        Self { id, caption, advanced: false }
    }

    pub fn advanced(id: i32, caption: Caption) -> Self {
        Self { id, caption, advanced: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Same,
    Changed,
    ShowMore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropdownWidth {
    Flexible,
    Fixed(i32),
    OfText(Caption, i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropdown {
    pub options: Vec<DropdownOption>,
    pub selected: i32,
    pub width: DropdownWidth,
    pub disabled: bool,
    pub show_more: Option<Caption>,
    pub advanced_shown: bool,
}

impl Dropdown {
    pub fn new(width: DropdownWidth) -> Self {
        Self { options: Vec::new(), selected: -1, width, disabled: false, show_more: None, advanced_shown: false }
    }

    pub fn reinit(&mut self, options: Vec<DropdownOption>, selected: i32) {
        let found = options.iter().find(|o| o.id == selected);
        self.advanced_shown = found.is_some_and(|o| o.advanced);
        self.selected = if found.is_some() { selected } else { -1 };
        self.options = options;
    }

    pub fn shown(&self) -> impl Iterator<Item = &DropdownOption> {
        self.options.iter().filter(|o| !o.advanced || self.advanced_shown)
    }

    pub fn items(&self) -> Vec<Caption> {
        let mut items: Vec<Caption> = self.shown().map(|o| o.caption.clone()).collect();
        if let Some(more) = self.show_more.as_ref().filter(|_| !self.advanced_shown && self.options.iter().any(|o| o.advanced)) {
            items.push(more.clone());
        }
        items
    }

    pub fn index(&self) -> Option<usize> {
        self.shown().position(|o| o.id == self.selected)
    }

    pub fn pick(&mut self, index: usize) -> Pick {
        let Some(id) = self.shown().nth(index).map(|o| o.id) else {
            if index == self.shown().count() && self.items().len() > index {
                self.advanced_shown = true;
                return Pick::ShowMore;
            }
            return Pick::Same;
        };
        let changed = id != self.selected;
        self.selected = id;
        if changed { Pick::Changed } else { Pick::Same }
    }

    pub fn collapsed(&mut self) {
        let selected_advanced = self.options.iter().find(|o| o.id == self.selected).is_some_and(|o| o.advanced);
        if self.advanced_shown && !selected_advanced {
            self.advanced_shown = false;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Avatar {
    pub figure: String,
}

#[derive(Debug, Clone)]
pub enum Control {
    Radio(Radio),
    Checks(Checks),
    Input(TextInput),
    Slider(SliderSection),
    Delay(Delay),
    Dropdown(Dropdown),
    Number(NumberInput),
    Button(Caption),
    Container(Box<Block>),
    Asset(AssetButton),
    Toggle(ToggleAsset),
    Floor(Box<super::neighborhood::FloorDrawing>),
    Link(Caption),
    Expand(bool),
    Variable(Box<VariablePicker>),
    Value(Box<ValueOrVariable>),
    SourceType(SourceTypes),
    Source(Box<SourceControl>),
    Avatar(Avatar),
    Palette(Palette),
    Embed(Box<ui::layout::Node>),
    Hierarchy(super::hierarchy::Hierarchy),
    PackIcon(i32),
    Samples(SamplePad),
    Packs(PackGrid),
    FxPreview(Box<FxPreview>),
    Label(Text),
    Picture(&'static str),
    MessageToolbar(super::message_editor::Toolbar),
    MessagePreview(Option<(i32, i32)>),
    Rule(Box<super::contracts::RuleEditor>),
    ItemIcon,
    Anchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetButton {
    pub asset: &'static str,
    pub tooltip: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleAsset {
    pub asset: &'static str,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderOption {
    Number(ControlId),
    DelayMode(ControlId),
    Expand(ControlId),
    SourceType(ControlId),
    Picks(ControlId),
    Text(Caption),
    Fill(ControlId),
    Link(ControlId),
    Icon(ControlId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleSource {
    Fixed(Caption),
    Slider(ControlId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: TitleSource,
    pub header: bool,
    pub splitter: bool,
    pub title_y_offset: i32,
    pub left: Option<HeaderOption>,
    pub right: Vec<HeaderOption>,
    pub child: Box<Block>,
    pub expand: Option<ControlId>,
    pub key: Option<ControlId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMode {
    Stretch,
    Multiline,
    Overflow,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TextWidth {
    #[default]
    Auto,
    AtLeast(i32),
    Exact(i32),
    Widest(Vec<Caption>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub caption: Caption,
    pub mode: TextMode,
    pub bold: bool,
    pub underline: bool,
    pub font_size: Option<i32>,
    pub color: Option<u32>,
    pub width: TextWidth,
    pub y: i32,
    pub html: bool,
    pub lines: Option<i32>,
    pub half: bool,
    pub key: Option<ControlId>,
}

impl Text {
    pub fn multiline(caption: Caption) -> Self {
        Self {
            caption,
            mode: TextMode::Multiline,
            bold: false,
            underline: false,
            font_size: None,
            color: None,
            width: TextWidth::Auto,
            y: 0,
            html: false,
            lines: None,
            half: false,
            key: None,
        }
    }

    pub fn stretch(caption: Caption) -> Self {
        Self { mode: TextMode::Stretch, ..Self::multiline(caption) }
    }

    pub fn overflow(caption: Caption) -> Self {
        Self { mode: TextMode::Overflow, ..Self::multiline(caption) }
    }

    pub fn colored(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub vertical: bool,
    pub center: bool,
    pub spacing: Option<i32>,
    pub disabled: bool,
    pub padding: i32,
    pub items: Vec<Block>,
    pub key: Option<ControlId>,
}

impl List {
    pub fn vertical(items: Vec<Block>) -> Self {
        Self { vertical: true, center: false, spacing: None, disabled: false, padding: 0, items, key: None }
    }

    pub fn row(items: Vec<Block>) -> Self {
        Self { vertical: false, center: true, spacing: None, disabled: false, padding: 0, items, key: None }
    }

    pub fn line(items: Vec<Block>) -> Self {
        Self { center: false, ..Self::row(items) }
    }

    pub fn padded(mut self, padding: i32) -> Self {
        self.padding = padding;
        self
    }

    pub fn keyed(mut self, key: ControlId) -> Self {
        self.key = Some(key);
        self
    }

    pub fn spaced(mut self, spacing: i32) -> Self {
        self.spacing = Some(spacing);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderButton {
    Snapshot,
    VariableMenu(String),
    ViewLogs,
    ApiDocs,
}

impl HeaderButton {
    pub fn caption(&self) -> &'static str {
        match self {
            Self::Snapshot => "wiredfurni.applysnapshot",
            Self::VariableMenu(_) => "wiredfurni.view_in_menu",
            Self::ViewLogs => "wiredfurni.params.write_to_logs.view",
            Self::ApiDocs => "wiredfurni.params.web_api.link",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Header { name: String, key: &'static str, button: Option<HeaderButton>, sources: Option<ControlId> },
    Section(Section),
    Text(Text),
    Control(ControlId),
    Center(Box<Block>),
    Footer { save_disabled: bool },
    List(List),
    Columns(Vec<Block>),
    Spacer,
    Gap(i32),
    Bordered(Box<Block>),
    Padded(Padded),
    Splitter,
    Right(Box<Block>),
    VerticalSplitter,
    Image(&'static str),
    Advanced(Advanced),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advanced {
    pub expand: ControlId,
    pub always: bool,
    pub items: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PickButtons {
    pub active: PickSlot,
    pub hovered: Option<ControlId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaddedFrame {
    Plain,
    Border,
    Surrounding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Padded {
    pub frame: PaddedFrame,
    pub horizontal: i32,
    pub vertical: i32,
    pub child: Box<Block>,
}

impl Padded {
    pub fn block(frame: PaddedFrame, (horizontal, vertical): (i32, i32), child: Block) -> Block {
        Block::Padded(Self { frame, horizontal, vertical, child: Box::new(child) })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetachedId(pub usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detached {
    pub title: Caption,
    pub blocks: Vec<Block>,
    pub width: i32,
    pub visible: bool,
    pub recentered: bool,
}

#[derive(Debug, Default)]
pub struct Form {
    pub style: StyleKind,
    pub blocks: Vec<Block>,
    pub controls: Vec<Control>,
    pub detached: Vec<Detached>,
    pub picks: PickButtons,
    hidden: Vec<ControlId>,
    disabled: Vec<ControlId>,
}

impl Form {
    pub fn styled(style: StyleKind) -> Self {
        Self { style, ..Self::default() }
    }

    pub fn metrics(&self) -> &'static Metrics {
        self.style.metrics()
    }

    pub fn add(&mut self, control: Control) -> ControlId {
        self.controls.push(control);
        ControlId(self.controls.len() - 1)
    }

    pub fn detach(&mut self, title: Caption, width: i32, blocks: Vec<Block>) -> DetachedId {
        self.detached.push(Detached { title, blocks, width, visible: false, recentered: false });
        DetachedId(self.detached.len() - 1)
    }

    pub fn recenter_detached(&mut self, id: DetachedId) {
        if let Some(d) = self.detached.get_mut(id.0) {
            d.recentered = true;
        }
    }

    pub fn is_detached_visible(&self, id: DetachedId) -> bool {
        self.detached.get(id.0).is_some_and(|d| d.visible)
    }

    pub fn show_detached(&mut self, id: DetachedId, visible: bool) {
        if let Some(d) = self.detached.get_mut(id.0) {
            d.visible = visible;
        }
    }

    pub fn set_visible(&mut self, id: ControlId, visible: bool) {
        self.hidden.retain(|h| *h != id);
        if !visible {
            self.hidden.push(id);
        }
    }

    pub fn set_section_disabled(&mut self, id: ControlId, disabled: bool) {
        self.disabled.retain(|h| *h != id);
        if disabled {
            self.disabled.push(id);
        }
    }

    fn primary(block: &Block) -> Option<ControlId> {
        match block {
            Block::Control(id) => Some(*id),
            Block::Section(s) => match (&s.left, s.child.as_ref()) {
                _ if s.key.is_some() => s.key,
                (Some(HeaderOption::Number(id)), _) => Some(*id),
                (_, Block::Control(id)) => Some(*id),
                _ => None,
            },
            Block::Center(child) | Block::Bordered(child) | Block::Right(child) => Self::primary(child),
            Block::Padded(padded) => Self::primary(&padded.child),
            Block::Text(t) => t.key,
            Block::List(l) => l.key,
            _ => None,
        }
    }

    pub fn is_hidden(&self, block: &Block) -> bool {
        Self::primary(block).is_some_and(|id| self.hidden.contains(&id))
    }

    pub fn is_disabled(&self, block: &Block) -> bool {
        Self::primary(block).is_some_and(|id| self.disabled.contains(&id))
    }

    pub fn control(&self, id: ControlId) -> Option<&Control> {
        self.controls.get(id.0)
    }

    pub fn control_mut(&mut self, id: ControlId) -> Option<&mut Control> {
        self.controls.get_mut(id.0)
    }

    pub fn radio(&self, id: ControlId) -> Option<&Radio> {
        match self.control(id) {
            Some(Control::Radio(r)) => Some(r),
            _ => None,
        }
    }

    pub fn radio_mut(&mut self, id: ControlId) -> Option<&mut Radio> {
        match self.control_mut(id) {
            Some(Control::Radio(r)) => Some(r),
            _ => None,
        }
    }

    pub fn checks(&self, id: ControlId) -> Option<&Checks> {
        match self.control(id) {
            Some(Control::Checks(c)) => Some(c),
            _ => None,
        }
    }

    pub fn checks_mut(&mut self, id: ControlId) -> Option<&mut Checks> {
        match self.control_mut(id) {
            Some(Control::Checks(c)) => Some(c),
            _ => None,
        }
    }

    pub fn input(&self, id: ControlId) -> Option<&TextInput> {
        match self.control(id) {
            Some(Control::Input(t)) => Some(t),
            _ => None,
        }
    }

    pub fn input_mut(&mut self, id: ControlId) -> Option<&mut TextInput> {
        match self.control_mut(id) {
            Some(Control::Input(t)) => Some(t),
            _ => None,
        }
    }

    pub fn slider(&self, id: ControlId) -> Option<&SliderSection> {
        match self.control(id) {
            Some(Control::Slider(s)) => Some(s),
            _ => None,
        }
    }

    pub fn slider_mut(&mut self, id: ControlId) -> Option<&mut SliderSection> {
        match self.control_mut(id) {
            Some(Control::Slider(s)) => Some(s),
            _ => None,
        }
    }

    pub fn delay(&self, id: ControlId) -> Option<&Delay> {
        match self.control(id) {
            Some(Control::Delay(d)) => Some(d),
            _ => None,
        }
    }

    pub fn dropdown(&self, id: ControlId) -> Option<&Dropdown> {
        match self.control(id) {
            Some(Control::Dropdown(d)) => Some(d),
            _ => None,
        }
    }

    pub fn dropdown_mut(&mut self, id: ControlId) -> Option<&mut Dropdown> {
        match self.control_mut(id) {
            Some(Control::Dropdown(d)) => Some(d),
            _ => None,
        }
    }

    pub fn number(&self, id: ControlId) -> Option<&NumberInput> {
        match self.control(id) {
            Some(Control::Number(n)) => Some(n),
            _ => None,
        }
    }

    pub fn number_mut(&mut self, id: ControlId) -> Option<&mut NumberInput> {
        match self.control_mut(id) {
            Some(Control::Number(n)) => Some(n),
            _ => None,
        }
    }

    pub fn variable(&self, id: ControlId) -> Option<&VariablePicker> {
        match self.control(id) {
            Some(Control::Variable(p)) => Some(p),
            _ => None,
        }
    }

    pub fn variable_mut(&mut self, id: ControlId) -> Option<&mut VariablePicker> {
        match self.control_mut(id) {
            Some(Control::Variable(p)) => Some(p),
            _ => None,
        }
    }

    pub fn value(&self, id: ControlId) -> Option<&ValueOrVariable> {
        match self.control(id) {
            Some(Control::Value(v)) => Some(v),
            _ => None,
        }
    }

    pub fn avatar(&self, id: ControlId) -> Option<&Avatar> {
        match self.control(id) {
            Some(Control::Avatar(a)) => Some(a),
            _ => None,
        }
    }

    pub fn hierarchy(&self, id: ControlId) -> Option<&super::hierarchy::Hierarchy> {
        match self.control(id) {
            Some(Control::Hierarchy(h)) => Some(h),
            _ => None,
        }
    }

    pub fn hierarchy_mut(&mut self, id: ControlId) -> Option<&mut super::hierarchy::Hierarchy> {
        match self.control_mut(id) {
            Some(Control::Hierarchy(h)) => Some(h),
            _ => None,
        }
    }

    pub fn fx_preview_mut(&mut self, id: ControlId) -> Option<&mut FxPreview> {
        match self.control_mut(id) {
            Some(Control::FxPreview(p)) => Some(p),
            _ => None,
        }
    }

    pub fn fx_previews_mut(&mut self) -> impl Iterator<Item = &mut FxPreview> {
        self.controls.iter_mut().filter_map(|c| match c {
            Control::FxPreview(p) => Some(p.as_mut()),
            _ => None,
        })
    }

    pub fn set_label(&mut self, id: ControlId, caption: Caption) {
        if let Some(Control::Label(text)) = self.control_mut(id) {
            text.caption = caption;
        }
    }

    pub fn set_picture(&mut self, id: ControlId, asset: &'static str) {
        if let Some(Control::Picture(shown)) = self.control_mut(id) {
            *shown = asset;
        }
    }

    pub fn palette(&self, id: ControlId) -> Option<&Palette> {
        match self.control(id) {
            Some(Control::Palette(p)) => Some(p),
            _ => None,
        }
    }

    pub fn palette_mut(&mut self, id: ControlId) -> Option<&mut Palette> {
        match self.control_mut(id) {
            Some(Control::Palette(p)) => Some(p),
            _ => None,
        }
    }

    pub fn avatar_mut(&mut self, id: ControlId) -> Option<&mut Avatar> {
        match self.control_mut(id) {
            Some(Control::Avatar(a)) => Some(a),
            _ => None,
        }
    }

    pub fn value_mut(&mut self, id: ControlId) -> Option<&mut ValueOrVariable> {
        match self.control_mut(id) {
            Some(Control::Value(v)) => Some(v),
            _ => None,
        }
    }

    pub fn pickers_mut(&mut self) -> impl Iterator<Item = &mut VariablePicker> {
        self.controls.iter_mut().filter_map(|c| match c {
            Control::Variable(p) => Some(p.as_mut()),
            Control::Value(v) => Some(&mut v.picker),
            _ => None,
        })
    }

    pub fn enabled_controls(&self) -> Vec<ControlId> {
        let mut out = Vec::new();
        let detached = self.detached.iter().filter(|d| d.visible).flat_map(|d| &d.blocks);
        for block in self.blocks.iter().chain(detached) {
            self.collect_enabled(block, &mut out);
        }
        out
    }

    fn collect_enabled(&self, block: &Block, out: &mut Vec<ControlId>) {
        if self.is_hidden(block) || self.is_disabled(block) {
            return;
        }
        match block {
            Block::Section(s) => {
                for o in s.left.iter().chain(&s.right) {
                    let (HeaderOption::Number(id)
                    | HeaderOption::DelayMode(id)
                    | HeaderOption::Expand(id)
                    | HeaderOption::SourceType(id)
                    | HeaderOption::Fill(id)
                    | HeaderOption::Link(id)) = o
                    else {
                        continue;
                    };
                    if !self.source_types(*id).is_some_and(|t| t.disabled) {
                        out.push(*id);
                    }
                }
                if s.expand.is_none_or(|id| self.expanded(id)) {
                    self.collect_enabled(&s.child, out);
                }
            }
            Block::List(l) if !l.disabled => {
                for item in &l.items {
                    self.collect_enabled(item, out);
                }
            }
            Block::Center(child) | Block::Bordered(child) | Block::Right(child) => self.collect_enabled(child, out),
            Block::Padded(padded) => self.collect_enabled(&padded.child, out),
            Block::Columns(sections) => sections.iter().for_each(|s| self.collect_enabled(s, out)),
            Block::Advanced(advanced) => {
                out.push(advanced.expand);
                if self.expanded(advanced.expand) {
                    advanced.items.iter().for_each(|b| self.collect_enabled(b, out));
                }
            }
            Block::Control(id) => {
                out.push(*id);
                if let Some(item) = self.radio(*id).and_then(|r| r.items.iter().find(|i| i.id == r.selected)) {
                    for extra in item.under.iter().chain(&item.beside) {
                        self.collect_enabled(extra, out);
                    }
                }
                if let Some(c) = self.checks(*id) {
                    for (i, (under, beside)) in c.under.iter().zip(&c.beside).enumerate() {
                        for b in under.iter().chain(beside).filter(|_| c.selected[i] && !c.disabled[i]) {
                            self.collect_enabled(b, out);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn source_types(&self, id: ControlId) -> Option<&SourceTypes> {
        match self.control(id) {
            Some(Control::SourceType(t)) => Some(t),
            _ => None,
        }
    }

    pub fn source_types_mut(&mut self, id: ControlId) -> Option<&mut SourceTypes> {
        match self.control_mut(id) {
            Some(Control::SourceType(t)) => Some(t),
            _ => None,
        }
    }

    pub fn source(&self, id: ControlId) -> Option<&SourceControl> {
        match self.control(id) {
            Some(Control::Source(s)) => Some(s),
            _ => None,
        }
    }

    pub fn source_controls(&self) -> impl Iterator<Item = &SourceControl> {
        self.controls.iter().filter_map(|c| match c {
            Control::Source(s) => Some(s.as_ref()),
            _ => None,
        })
    }

    pub fn expanded(&self, id: ControlId) -> bool {
        matches!(self.control(id), Some(Control::Expand(true)))
    }

    pub fn delay_mut(&mut self, id: ControlId) -> Option<&mut Delay> {
        match self.control_mut(id) {
            Some(Control::Delay(d)) => Some(d),
            _ => None,
        }
    }

    pub fn section(&mut self, title: Caption, child: Block) {
        self.blocks.push(section(title, child));
    }

    pub fn radio_section(&mut self, title: Caption, options: Vec<(i32, Caption)>) -> ControlId {
        self.grid_section(title, Radio::new(options))
    }

    pub fn grid_section(&mut self, title: Caption, radio: Radio) -> ControlId {
        let id = self.add(Control::Radio(radio));
        self.section(title, Block::Control(id));
        id
    }

    pub fn checks_section(&mut self, title: Caption, options: Vec<(i32, Caption)>) -> ControlId {
        let id = self.add(Control::Checks(Checks::new(options)));
        self.section(title, Block::Control(id));
        id
    }

    pub fn input_section(&mut self, title: Caption, max_chars: usize) -> ControlId {
        let id = self.add(Control::Input(TextInput::new(max_chars)));
        self.section(title, Block::Control(id));
        id
    }

    pub fn slider_section(&mut self, slider: SliderSection) -> ControlId {
        let (id, block) = self.slider_block(slider);
        self.blocks.push(block);
        id
    }

    pub fn slider_block(&mut self, slider: SliderSection) -> (ControlId, Block) {
        let number = slider.number.is_some();
        let key = slider.key.clone();
        let id = self.add(Control::Slider(slider));
        let (title, left, title_y_offset) = if number {
            (TitleSource::Fixed(Caption::Key(key)), Some(HeaderOption::Number(id)), self.metrics().named_input_offset)
        } else {
            (TitleSource::Slider(id), None, 0)
        };
        let block = Block::Section(Section {
            title,
            header: true,
            splitter: true,
            title_y_offset,
            left,
            right: Vec::new(),
            child: Box::new(Block::Control(id)),
            expand: None,
            key: None,
        });
        (id, block)
    }

    pub fn delay_section(&mut self) -> ControlId {
        let id = self.add(Control::Delay(Delay::default()));
        self.blocks.push(Block::Section(Section {
            title: TitleSource::Fixed(Caption::params("delay.seconds")),
            header: true,
            splitter: true,
            title_y_offset: self.metrics().named_input_offset,
            left: Some(HeaderOption::Number(id)),
            right: vec![HeaderOption::DelayMode(id)],
            child: Box::new(Block::Control(id)),
            expand: None,
            key: None,
        }));
        id
    }
}

pub fn section(title: Caption, child: Block) -> Block {
    Block::Section(Section {
        title: TitleSource::Fixed(title),
        header: true,
        splitter: true,
        title_y_offset: 0,
        left: None,
        right: Vec::new(),
        child: Box::new(child),
        expand: None,
        key: None,
    })
}

pub fn keyed(block: Block, key: ControlId) -> Block {
    match block {
        Block::Section(s) => Block::Section(Section { key: Some(key), ..s }),
        other => other,
    }
}

pub fn collapsible(title: Caption, child: Block, expand: ControlId) -> Block {
    let Block::Section(mut s) = section(title, child) else { unreachable!() };
    s.right.push(HeaderOption::Expand(expand));
    s.expand = Some(expand);
    Block::Section(s)
}

pub fn delay_mode_options() -> [(DelayMode, &'static str); 2] {
    [(DelayMode::Standard, "wiredfurni.params.delay.mode.standard"), (DelayMode::Precise, "wiredfurni.params.delay.mode.precise")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_ids_default_to_their_position() {
        let mut c = Checks::new(vec![(1, Caption::Raw("a".into())), (0, Caption::Raw("b".into())), (-1, Caption::Raw("c".into()))]);
        c.set(0, true);
        assert_eq!(c.selected, vec![false, true, false]);
        assert!(c.get(0) && !c.get(1) && !c.get(2));
        assert_eq!(c.options[2].0, 2);
    }

    #[test]
    fn advanced_dropdown_options_hide_behind_show_more() {
        let mut d = Dropdown::new(DropdownWidth::Flexible);
        d.show_more = Some(Caption::Raw("more".into()));
        let raw = |s: &str| Caption::Raw(s.into());
        d.reinit(vec![DropdownOption::new(0, raw("a")), DropdownOption::advanced(9, raw("z"))], 0);
        assert_eq!(d.items(), vec![raw("a"), raw("more")]);
        assert_eq!(d.pick(1), Pick::ShowMore);
        assert_eq!(d.items(), vec![raw("a"), raw("z")]);
        assert_eq!(d.pick(1), Pick::Changed);
        d.collapsed();
        assert!(d.advanced_shown);
        d.reinit(d.options.clone(), 0);
        assert!(!d.advanced_shown);
        d.reinit(d.options.clone(), 9);
        assert_eq!(d.index(), Some(1));
    }

    #[test]
    fn centered_controls_stay_enabled_and_visible() {
        let mut form = Form::default();
        let id = form.add(Control::Avatar(Avatar { figure: "hd-180-1".into() }));
        form.blocks.push(Block::Center(Box::new(Block::Control(id))));
        let block = form.blocks.first().unwrap();
        assert!(!form.is_hidden(block));
        assert!(!form.is_disabled(block));
        assert_eq!(form.enabled_controls(), vec![id]);
        assert_eq!(form.avatar(id).unwrap().figure, "hd-180-1");
    }

    #[test]
    fn radio_ignores_unknown_ids() {
        let mut r = Radio::new(vec![(1, Caption::Raw("a".into())), (0, Caption::Raw("b".into()))]);
        assert_eq!(r.selected, 0);
        r.select(7);
        assert_eq!(r.selected, 0);
        r.select(1);
        assert_eq!(r.selected, 1);
    }
}
