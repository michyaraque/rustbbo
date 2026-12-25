use serde::{Deserialize, Serialize};

use crate::bubbles::{Bubble, Speaker, Voice};
use crate::color::Color;

/// A command that can be written in the chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandInfo {
    /// How it is written, without the colon.
    pub name: String,
    /// What it does.
    pub description: String,
    /// The plugin it belongs to, or none when it is of the client.
    pub plugin: Option<String>,
}

/// A line of the chat history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastLine {
    /// The name of who said it.
    pub name: String,
    /// What was said.
    pub text: String,
    /// How it was said. It is none for the notices.
    pub voice: Option<Voice>,
    /// The bubble it had.
    pub bubble: Bubble,
    /// The time of the day, like `18:05:33`.
    pub time: String,
}

/// The chat of the room.
#[plugin_macros::calls(Chat)]
pub trait ChatHost {
    /// Says it to the room with the bubble you have chosen.
    #[needs(Speak)]
    fn say(&mut self, text: &str);

    /// Shouts it to the room with the bubble you have chosen.
    #[needs(Speak)]
    fn shout(&mut self, text: &str);

    /// Whispers it to a user with the bubble you have chosen.
    #[needs(Speak)]
    fn whisper(&mut self, name: &str, text: &str);

    /// Says or shouts it with another bubble. `Bubble::Hearts.say("hi")` does the same.
    #[needs(Speak)]
    fn say_with(&mut self, voice: Voice, text: &str, bubble: Bubble);

    /// Whispers it with another bubble. `Bubble::Hearts.whisper("Pip", "hi")` does the same.
    #[needs(Speak)]
    fn whisper_with(&mut self, name: &str, text: &str, bubble: Bubble);

    /// Shows a line only you can see.
    fn notice(&mut self, text: &str);

    /// Shows a line only you can see with any bubble. `Bubble::NoticeRed.notice("careful")` does the same.
    fn notice_with(&mut self, text: &str, bubble: Bubble);

    /// The bubble you speak with.
    fn bubble(&mut self) -> Bubble;

    /// Every bubble you can speak with.
    fn my_bubbles(&mut self) -> Vec<Bubble>;

    /// Chooses the bubble you speak with while the plugin runs, when it is one of yours. The one the player chooses later wins.
    #[needs(Speak)]
    fn choose_bubble(&mut self, bubble: Bubble);

    /// What is written in the chat box and not sent yet.
    #[needs(Speak)]
    fn written(&mut self) -> String;

    /// Puts another text in the chat box, without sending it. An empty one clears it.
    #[needs(Speak)]
    fn write(&mut self, text: &str);

    /// Colours what you write in the chat box, or gives its colour back with `None`.
    #[while_drawing]
    fn color_written(&mut self, color: Option<Color>);

    /// Changes the size of the letters of the bubbles, in percent. 100 gives back the one you had.
    #[while_drawing]
    fn resize(&mut self, percent: u32);

    /// Hides the bubbles of everybody of a kind. They stay in the history.
    #[while_drawing]
    fn hide_bubbles_of(&mut self, speaker: Speaker);

    /// Shows again the bubbles of everybody of a kind.
    #[while_drawing]
    fn show_bubbles_of(&mut self, speaker: Speaker);

    /// Hides the bubbles of the one with this name. They stay in the history.
    #[while_drawing]
    fn hide_bubbles_of_user(&mut self, name: &str);

    /// Shows again the bubbles of the one with this name.
    #[while_drawing]
    fn show_bubbles_of_user(&mut self, name: &str);

    /// The seconds until you can speak again, when you wrote too fast.
    fn blocked_seconds(&mut self) -> Option<u32>;

    /// Every line of the history, the oldest first.
    #[needs(Chat)]
    fn history(&mut self) -> Vec<PastLine>;

    /// Takes the bubbles away from the screen.
    fn clear_screen(&mut self);

    /// Empties the history.
    fn clear_history(&mut self);

    /// Every command that can be written, those of the client and those of the plugins.
    fn commands(&mut self) -> Vec<CommandInfo>;

    /// Runs a command or says a line as if you had written it: `Chat.run(":sit")`.
    ///
    /// A command that does what needs another permission, such as `:kick` or the one of another plugin, is left in the chat box for
    /// the player to send it, unless this plugin has that permission too.
    #[needs(Speak)]
    fn run(&mut self, line: &str);

    /// Paints the whole chat box with a colour: `Chat.color_box(Some(Color::GREEN))`. `None` gives back its own.
    #[while_drawing]
    fn color_box(&mut self, color: Option<Color>);
}
