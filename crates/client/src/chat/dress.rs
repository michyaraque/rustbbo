#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatDress {
    pub scale: Option<f64>,
    pub ink: Option<Box<str>>,
    pub paper: Option<u32>,
    pub line: LineDress,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineDress {
    pub text_color: Option<u32>,
    pub bubble_color: Option<u32>,
    pub only_history: bool,
}
