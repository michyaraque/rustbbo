use super::super::input_sources::PickSlot;
use super::ControlId;
use super::caption::Caption;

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
    pub selectable: bool,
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
            selectable: false,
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
