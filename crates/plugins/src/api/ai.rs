use serde::{Deserialize, Serialize};

use crate::room::Furni;
use crate::tools::{self, ToolGroup, ToolSpec};

/// The AI of the services the player has connected. What it can do is what the plugin lets it: its methods with `#[tool]` and the
/// groups of each talk. The plugin never sees a key.
#[plugin_macros::calls(Ai)]
pub trait AiHost {
    /// Whether the player has chosen a model that this plugin can use. If not, `Ai.choose()` opens the window for it.
    fn is_ready(&mut self) -> bool;

    /// Opens the window where the player connects services and chooses the model of this plugin.
    fn choose(&mut self);

    #[doc(hidden)]
    /// Says something in a talk, with its tools. `Ai.ask(&talk)` adds those of the plugin.
    #[needs(Ai)]
    fn say(&mut self, talk: &Talk);

    #[doc(hidden)]
    /// Lets the tools of a talk do things in the name of the player. `Ai.automate(&talk)` is the one to use.
    #[needs(Automation)]
    fn let_act(&mut self, talk: &str);

    /// Stops the answer that a talk waits for. What was said stays.
    #[needs(Ai)]
    fn stop(&mut self, talk: &str);

    /// Forgets a talk, so that the next time it begins again. It is also how its instructions and its tools are changed.
    #[needs(Ai)]
    fn forget(&mut self, talk: &str);

    /// Whether a talk waits for an answer.
    fn is_thinking(&mut self, talk: &str) -> bool;

    /// The models of the services the player has connected, to offer them in a menu of yours. `Talk::model` asks for one.
    #[needs(Ai)]
    fn models(&mut self) -> Vec<AiModel>;

    /// The model this plugin uses when a talk asks for none.
    #[needs(Ai)]
    fn model(&mut self) -> Option<AiModel>;

    /// What a talk is doing now, to show it your way: `Talk::shows_itself`. Nothing when it waits for no answer.
    fn progress(&mut self, talk: &str) -> Option<AiProgress>;
}

/// What a talk with the AI is doing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProgress {
    /// Which step it is on, from 1. Each time it uses tools and reads their answers is one.
    pub step: u32,
    /// What it said before its last tools, which is what it is about to do.
    pub note: String,
    /// The tool that is running, or how far it has got. It is empty while the AI thinks.
    pub tool: String,
    /// The tokens it has used for this question, without those that were reused.
    pub tokens: u32,
}

impl Ai {
    /// Says something to the AI. What it answers arrives in the event `ai_reply`, and each tool it uses in `ai_tool`.
    ///
    /// A talk with the same name goes on where it was. Its tools can look at everything the plugin can, but what others notice, such as
    /// moving a furni or speaking, is left out: `automate` is for that.
    pub fn ask(&self, talk: &Talk) {
        self.say(&talk.with_own_tools());
    }

    /// The short number by which the AI knows a furni, to give it in the answer of a tool of yours. A tool that receives a `Furni`
    /// understands it.
    pub fn number(&self, furni: &Furni) -> String {
        tools::number(furni.id)
    }

    /// The same as `ask`, and its tools can also do things in the name of the player, such as moving furni, without a click for each
    /// one. Give the player a way to stop it, with `Ai.stop(…)`.
    pub fn automate(&self, talk: &Talk) {
        self.let_act(&talk.name);
        self.ask(talk);
    }
}

/// A model of a service the player has connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiModel {
    /// Its name, as `Talk::model` takes it.
    pub name: String,
    /// The name of its service, such as `Anthropic`.
    pub service: String,
}

/// Something to say to the AI: `Talk::new("You decorate rooms.").with(RoomTools).say("Where do I put the sofa?")`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talk {
    /// Its name, which tells it from the other talks of the plugin. It is empty when there is only one.
    pub name: String,
    /// Who the AI is and what it has to do. Only those of the first time count, until the talk is forgotten.
    pub instructions: String,
    /// What is said to it now.
    pub words: String,
    /// The model it asks for, if it asks for one.
    pub model: Option<String>,
    /// How it works with the tools. It goes after the instructions when the talk has any tool, and it is `Talk::HABITS` until it is changed.
    pub habits: String,
    #[doc(hidden)]
    pub shows_itself: bool,
    #[doc(hidden)]
    pub tools: Vec<ToolSpec>,
}

impl Talk {
    /// What the AI is told about its tools when you say nothing else, so that it takes few steps and costs the player less.
    pub const HABITS: &str = "Use as few steps as you can: ask for all you need at once, and do not look again at what you already know. \
                              Each time you use tools, say before in one short line, in the language of the player, what you are going to \
                              do. Those lines go away: the answer at the end, which is short, has all that was asked for.";

    /// A talk with these instructions: who the AI is, what it has to do and what it must not.
    pub fn new(instructions: impl ToString) -> Self {
        Self {
            name: String::new(),
            instructions: instructions.to_string(),
            words: String::new(),
            model: None,
            habits: Self::HABITS.to_owned(),
            shows_itself: false,
            tools: Vec::new(),
        }
    }

    /// Gives it a name, to have more than one.
    pub fn named(mut self, name: impl ToString) -> Self {
        self.name = name.to_string();
        self
    }

    /// Adds a group of tools that is ready to use, such as `RoomTools`.
    pub fn with<G: ToolGroup>(mut self, _: G) -> Self {
        self.tools.extend(tools::get_ready::<G>());
        self
    }

    /// Asks for a model by its name: one that is fast for what is easy, or one that thinks more. It can change each time.
    ///
    /// If the player has chosen one for this plugin, theirs is used. If no service they have connected has the one you ask for, it is the
    /// one they use in general. `reply.model` says which one it was.
    pub fn model(mut self, name: impl ToString) -> Self {
        self.model = Some(name.to_string());
        self
    }

    /// Changes how it works with the tools: `Talk::HABITS` is what it is told until then. With an empty text it is told nothing.
    pub fn habits(mut self, habits: impl ToString) -> Self {
        self.habits = habits.to_string();
        self
    }

    /// Your plugin shows what the AI is doing, with `Ai.progress(…)`, so the client does not put its strip at the top of the screen. The
    /// player can still stop it in the page of your plugin.
    pub fn shows_itself(mut self) -> Self {
        self.shows_itself = true;
        self
    }

    /// What is said to the AI.
    pub fn say(mut self, words: impl ToString) -> Self {
        self.words = words.to_string();
        self
    }

    fn with_own_tools(&self) -> Self {
        let mut all = tools::own();
        for tool in &self.tools {
            if !all.iter().any(|known| known.name == tool.name) {
                all.push(tool.clone());
            }
        }
        Self { tools: all, ..self.clone() }
    }
}
