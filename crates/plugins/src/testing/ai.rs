use std::time::Duration;

use super::Client;
use super::world::World;
use crate::api::{AiCall, AiModel, AiProgress, Call, Talk};
use crate::events::{AiReply, AiTool};
use crate::message::{Input, Output};
use crate::program::Program;
use crate::rhythm::Rhythm;
use crate::tools::Told;

const AGAIN: Duration = Duration::from_millis(50);
const MOST_TIMES: usize = 100_000;

#[derive(Debug, Clone)]
pub struct OpenTalk {
    pub talk: Talk,
    pub acts: bool,
    pub is_thinking: bool,
}

impl World {
    pub fn follow_talks(&mut self, call: &AiCall) {
        match call {
            AiCall::Say { talk } => {
                let acts = self.acting.take().is_some_and(|name| name == talk.name);
                match self.talks.iter().position(|open| open.talk.name == talk.name) {
                    Some(at) => {
                        let mut open = self.talks.remove(at);
                        open.talk.words.clone_from(&talk.words);
                        open.talk.model.clone_from(&talk.model);
                        self.talks.push(OpenTalk { acts, is_thinking: true, ..open });
                    }
                    None => self.talks.push(OpenTalk { talk: talk.clone(), acts, is_thinking: true }),
                }
            }
            AiCall::LetAct { talk } => self.acting = Some(talk.clone()),
            AiCall::Stop { talk } => {
                self.talks.iter_mut().filter(|open| open.talk.name == *talk).for_each(|open| open.is_thinking = false);
            }
            AiCall::Forget { talk } => self.talks.retain(|open| open.talk.name != *talk),
            AiCall::IsReady {}
            | AiCall::Choose {}
            | AiCall::IsThinking { .. }
            | AiCall::Progress { .. }
            | AiCall::Models {}
            | AiCall::Model {} => {}
        }
    }

    pub fn is_thinking(&self, talk: &str) -> bool {
        self.talks.iter().any(|open| open.talk.name == talk && open.is_thinking)
    }
}

impl<P: Program> Client<P> {
    /// The player has not chosen an AI: `Ai.is_ready()` says so. In a test there is one until this is said.
    pub fn has_no_ai(&mut self) {
        self.world().has_ai = false;
    }

    /// A service the player has connected has this model. The first one is the one they use in general.
    pub fn has_model(&mut self, name: &str) {
        self.world().models.push(AiModel { name: name.to_owned(), service: "Service".to_owned() });
    }

    #[track_caller]
    fn waiting_talk(&self) -> OpenTalk {
        let found = self.world().talks.iter().rev().find(|open| open.is_thinking).cloned();
        found.unwrap_or_else(|| panic!("the plugin waits for nothing of the AI: it says something with `Ai.ask(…)` first"))
    }

    /// What the plugin has said to the AI, while it waits for its answer.
    #[track_caller]
    pub fn ai_hears(&self) -> Talk {
        self.waiting_talk().talk
    }

    /// The AI uses a tool, with its arguments in JSON, and this is what it is told:
    /// `client.ai_uses("count_furni", r#"{"name": "Chair"}"#)`.
    ///
    /// # Errors
    /// When the tool says no, or what it was given is not what it asks for.
    ///
    /// # Panics
    /// When the talk does not have it, or it never finishes.
    #[track_caller]
    pub fn ai_uses(&mut self, tool: &str, given: &str) -> Result<String, String> {
        let OpenTalk { talk, acts, .. } = self.waiting_talk();
        let names: Vec<&str> = talk.tools.iter().map(|known| known.name.as_str()).collect();
        assert!(names.contains(&tool), "the talk has no tool called {tool}. It has {}", names.join(", "));
        let once = |_| {
            self.world().rhythm = Some(if acts { Rhythm::Automated } else { Rhythm::Asked });
            let output = self.ask(Input::Tool { name: tool.to_owned(), given: given.to_owned() });
            self.world().rhythm = None;
            self.redraw();
            match output {
                Output::Told(Told::Fine(text)) => Some(Ok(text)),
                Output::Told(Told::Wrong(why)) => Some(Err(why)),
                Output::Told(Told::Later(_)) => {
                    self.world().now += AGAIN;
                    None
                }
                other => panic!("a tool answers a text, and not {other:?}"),
            }
        };
        let told = (0..MOST_TIMES).find_map(once).unwrap_or_else(|| panic!("the tool {tool} never finishes"));
        let (answer, is_fine) = told.as_ref().map_or_else(|why| (why, false), |text| (text, true));
        self.happens(AiTool {
            talk: talk.name,
            tool: tool.to_owned(),
            given: given.to_owned(),
            answer: answer.clone(),
            is_fine,
            ..AiTool::default()
        });
        told
    }

    /// The AI answers this, and the event `ai_reply` hears it.
    #[track_caller]
    pub fn ai_says(&mut self, text: &str) {
        self.ai_ends(text, None);
    }

    /// The AI cannot answer, and why.
    #[track_caller]
    pub fn ai_fails(&mut self, why: &str) {
        self.ai_ends("", Some(why));
    }

    #[track_caller]
    fn ai_ends(&mut self, text: &str, failure: Option<&str>) {
        let talk = self.waiting_talk().talk.name;
        self.world().follow_talks(&AiCall::Stop { talk: talk.clone() });
        self.happens(AiReply { talk, text: text.to_owned(), failure: failure.map(str::to_owned), ..AiReply::default() });
    }
}

pub fn known(world: &World, call: &Call) -> Option<Vec<u8>> {
    match call {
        Call::Ai(AiCall::IsReady {}) => Some(crate::wire::encode(&world.has_ai)),
        Call::Ai(AiCall::Models {}) => Some(crate::wire::encode(&world.models)),
        Call::Ai(AiCall::Model {}) => Some(crate::wire::encode(&world.models.first())),
        Call::Ai(AiCall::Progress { talk }) => {
            Some(crate::wire::encode(&world.is_thinking(talk).then(|| AiProgress { step: 1, ..AiProgress::default() })))
        }
        Call::Ai(AiCall::IsThinking { talk }) => Some(crate::wire::encode(&world.is_thinking(talk))),
        _ => None,
    }
}
