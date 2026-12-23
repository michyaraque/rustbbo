use std::rc::Rc;

use ui::layout::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind {
    Text,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    End,
    Middle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub kind: CellKind,
    pub text: String,
    pub editable: bool,
    pub inspectable: bool,
    pub field_value: Option<String>,
    pub highlight_on_change: bool,
    pub tooltip: Option<String>,
    pub color: u32,
    pub button: Option<&'static str>,
    pub cut: Cut,
    pub marks: Rc<[String]>,
}

impl Cell {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            kind: CellKind::Text,
            text: text.into(),
            editable: false,
            inspectable: false,
            field_value: None,
            highlight_on_change: false,
            tooltip: None,
            color: 0,
            button: None,
            cut: Cut::End,
            marks: Rc::from([]),
        }
    }

    pub fn link(text: impl Into<String>) -> Self {
        Self { kind: CellKind::Link, ..Self::text(text) }
    }

    pub fn inspectable(mut self, editable: bool, field_value: Option<String>) -> Self {
        self.editable = editable;
        self.inspectable = true;
        self.field_value = field_value;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<String>, color: u32) -> Self {
        self.tooltip = Some(tooltip.into());
        self.color = color;
        self
    }

    pub fn colored(mut self, color: u32) -> Self {
        self.color = color;
        self
    }

    pub fn cut(mut self, cut: Cut) -> Self {
        self.cut = cut;
        self
    }

    pub fn marked(mut self, words: Rc<[String]>) -> Self {
        self.marks = words;
        self
    }

    pub fn with_button(mut self, asset: &'static str) -> Self {
        self.button = Some(asset);
        self
    }

    pub fn highlight(mut self, on_change: bool) -> Self {
        self.highlight_on_change = on_change;
        self
    }

    pub(super) fn input_value(&self) -> String {
        match (&self.field_value, self.editable || self.inspectable) {
            (Some(v), _) => v.clone(),
            (None, true) => self.text.clone(),
            (None, false) => String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    None,
    Right,
    Center,
}

impl Align {
    pub(super) fn apply(self, node: &mut Node) {
        let value = match self {
            Self::None => "none",
            Self::Right => "right",
            Self::Center => "center",
        };
        node.vars.insert("auto_size".into(), value.into());
    }
}

#[derive(Debug, Clone)]
pub struct Column {
    pub title: String,
    pub width_factor: f32,
    pub align: Align,
}

impl Column {
    pub fn new(title: impl Into<String>, width_factor: f32, align: Align) -> Self {
        Self { title: title.into(), width_factor, align }
    }
}
