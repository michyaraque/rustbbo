use super::controls::{Delay, DelayMode, SliderSection, TextInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlId(pub usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caption {
    Key(String),
    Raw(String),
    Params { key: String, params: Vec<(&'static str, String)> },
}

impl Caption {
    pub fn key(key: impl Into<String>) -> Self {
        Self::Key(key.into())
    }

    pub fn params(key: impl Into<String>) -> Self {
        Self::Key(format!("wiredfurni.params.{}", key.into()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Radio {
    pub options: Vec<(i32, Caption)>,
    pub selected: i32,
}

impl Radio {
    pub fn new(options: Vec<(i32, Caption)>) -> Self {
        let mut radio = Self { options, selected: 0 };
        radio.select(0);
        radio
    }

    pub fn select(&mut self, id: i32) {
        if self.options.iter().any(|(o, _)| *o == id) {
            self.selected = id;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checks {
    pub options: Vec<(i32, Caption)>,
    pub selected: Vec<bool>,
}

impl Checks {
    pub fn new(options: Vec<(i32, Caption)>) -> Self {
        let options: Vec<(i32, Caption)> =
            options.into_iter().enumerate().map(|(i, (id, c))| (if id == -1 { i as i32 } else { id }, c)).collect();
        let selected = vec![false; options.len()];
        Self { options, selected }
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
pub enum Control {
    Radio(Radio),
    Checks(Checks),
    Input(TextInput),
    Slider(SliderSection),
    Delay(Delay),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderOption {
    Number(ControlId),
    DelayMode(ControlId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleSource {
    Fixed(Caption),
    Slider(ControlId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: TitleSource,
    pub title_y_offset: i32,
    pub left: Option<HeaderOption>,
    pub right: Vec<HeaderOption>,
    pub child: Box<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMode {
    Stretch,
    Multiline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub caption: Caption,
    pub mode: TextMode,
    pub bold: bool,
    pub underline: bool,
    pub font_size: Option<i32>,
    pub color: Option<u32>,
}

impl Text {
    pub fn multiline(caption: Caption) -> Self {
        Self { caption, mode: TextMode::Multiline, bold: false, underline: false, font_size: None, color: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderButton {
    Snapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Header { name: String, button: Option<HeaderButton> },
    Section(Section),
    Text(Text),
    Control(ControlId),
    Footer { save_disabled: bool },
}

#[derive(Debug, Default)]
pub struct Form {
    pub blocks: Vec<Block>,
    pub controls: Vec<Control>,
}

impl Form {
    pub fn add(&mut self, control: Control) -> ControlId {
        self.controls.push(control);
        ControlId(self.controls.len() - 1)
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
        let id = self.add(Control::Radio(Radio::new(options)));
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
        let number = slider.number.is_some();
        let key = slider.key.clone();
        let id = self.add(Control::Slider(slider));
        let (title, left, title_y_offset) = if number {
            (TitleSource::Fixed(Caption::Key(key)), Some(HeaderOption::Number(id)), super::style::NAMED_INPUT_OFFSET)
        } else {
            (TitleSource::Slider(id), None, 0)
        };
        self.blocks.push(Block::Section(Section { title, title_y_offset, left, right: Vec::new(), child: Box::new(Block::Control(id)) }));
        id
    }

    pub fn delay_section(&mut self) -> ControlId {
        let id = self.add(Control::Delay(Delay::default()));
        self.blocks.push(Block::Section(Section {
            title: TitleSource::Fixed(Caption::params("delay.seconds")),
            title_y_offset: super::style::NAMED_INPUT_OFFSET,
            left: Some(HeaderOption::Number(id)),
            right: vec![HeaderOption::DelayMode(id)],
            child: Box::new(Block::Control(id)),
        }));
        id
    }
}

pub fn section(title: Caption, child: Block) -> Block {
    Block::Section(Section { title: TitleSource::Fixed(title), title_y_offset: 0, left: None, right: Vec::new(), child: Box::new(child) })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Close,
    Menu,
    Save,
    Cancel,
    Snapshot,
    Radio(ControlId, i32),
    Check(ControlId, i32),
    Input(ControlId),
    Number(ControlId),
    Left(ControlId),
    Right(ControlId),
    Knob(ControlId),
    Mode(ControlId),
}

const PREFIX: &str = "wired_";
const CLOSE: &str = "header_button_close";
const MENU: &str = "header_button_menu";

impl Hit {
    pub fn name(self) -> String {
        match self {
            Self::Close => CLOSE.into(),
            Self::Menu => MENU.into(),
            Self::Save => format!("{PREFIX}save"),
            Self::Cancel => format!("{PREFIX}cancel"),
            Self::Snapshot => format!("{PREFIX}snapshot"),
            Self::Radio(c, v) => format!("{PREFIX}{}_radio_{v}", c.0),
            Self::Check(c, v) => format!("{PREFIX}{}_check_{v}", c.0),
            Self::Input(c) => format!("{PREFIX}{}_input", c.0),
            Self::Number(c) => format!("{PREFIX}{}_number", c.0),
            Self::Left(c) => format!("{PREFIX}{}_left", c.0),
            Self::Right(c) => format!("{PREFIX}{}_right", c.0),
            Self::Knob(c) => format!("{PREFIX}{}_knob", c.0),
            Self::Mode(c) => format!("{PREFIX}{}_mode", c.0),
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            CLOSE => return Some(Self::Close),
            MENU => return Some(Self::Menu),
            _ => {}
        }
        let rest = name.strip_prefix(PREFIX)?;
        match rest {
            "save" => return Some(Self::Save),
            "cancel" => return Some(Self::Cancel),
            "snapshot" => return Some(Self::Snapshot),
            _ => {}
        }
        let mut parts = rest.split('_');
        let control = ControlId(parts.next()?.parse().ok()?);
        let part = parts.next()?;
        let value = parts.next().and_then(|v| v.parse::<i32>().ok());
        Some(match (part, value) {
            ("radio", Some(v)) => Self::Radio(control, v),
            ("check", Some(v)) => Self::Check(control, v),
            ("input", None) => Self::Input(control),
            ("number", None) => Self::Number(control),
            ("left", None) => Self::Left(control),
            ("right", None) => Self::Right(control),
            ("knob", None) => Self::Knob(control),
            ("mode", None) => Self::Mode(control),
            _ => return None,
        })
    }

    pub fn from_path(path: &[String]) -> Option<Self> {
        path.iter().rev().find_map(|p| Self::parse(p))
    }
}

pub fn delay_mode_options() -> [(DelayMode, &'static str); 2] {
    [(DelayMode::Standard, "wiredfurni.params.delay.mode.standard"), (DelayMode::Precise, "wiredfurni.params.delay.mode.precise")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_names_round_trip() {
        let c = ControlId(3);
        for hit in [
            Hit::Close,
            Hit::Menu,
            Hit::Save,
            Hit::Cancel,
            Hit::Snapshot,
            Hit::Radio(c, -1),
            Hit::Check(c, 2),
            Hit::Input(c),
            Hit::Number(c),
            Hit::Left(c),
            Hit::Right(c),
            Hit::Knob(c),
            Hit::Mode(c),
        ] {
            assert_eq!(Hit::parse(&hit.name()), Some(hit));
        }
        assert_eq!(Hit::from_path(&["frame".into(), "wired_3_left".into(), "icon".into()]), Some(Hit::Left(c)));
    }

    #[test]
    fn checkbox_ids_default_to_their_position() {
        let mut c = Checks::new(vec![(1, Caption::Raw("a".into())), (0, Caption::Raw("b".into())), (-1, Caption::Raw("c".into()))]);
        c.set(0, true);
        assert_eq!(c.selected, vec![false, true, false]);
        assert!(c.get(0) && !c.get(1) && !c.get(2));
        assert_eq!(c.options[2].0, 2);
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
