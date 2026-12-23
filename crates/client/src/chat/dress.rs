/// How the chat is shown on this screen for a while, over what the player has chosen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatDress {
    pub scale: Option<f64>,
    pub ink: Option<Box<str>>,
    pub line: LineDress,
}

/// How the line that is being delivered is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineDress {
    pub text_color: Option<u32>,
    pub bubble_color: Option<u32>,
    pub only_history: bool,
}
