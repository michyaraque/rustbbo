use std::time::Duration;

use platform::http::{Call, Method, RequestError, Route, Stranger};
use serde_json::json;

use crate::compatible;
use crate::conversation::{Conversation, Question};
use crate::model::{Key, Model, Provider};
use crate::turn::{Tool, Trouble, Turn};

const PATIENCE: Duration = Duration::from_secs(300);
const LARGEST_ANSWER: u64 = 8 << 20;
const LOOK: Duration = Duration::from_secs(20);
const MODELS: &str = "/models";
#[cfg(target_family = "wasm")]
const NOT_HERE: &str = "it does not work in a page";
const TALK: &str = "/chat/completions";
const READY: &str = "ready";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ability {
    UsesTools,
    OnlyTalks,
}

async fn ask_compatible(model: &Model, key: &Key, question: &Question) -> Result<Turn, Trouble> {
    let base = model.base()?;
    let body = compatible::body(model.name.trim(), &base, question).to_string().into_bytes();
    let call = Call { method: Method::Post, url: format!("{base}{TALK}"), headers: headers(key), body };
    let mut turn = compatible::read(&carry(model.provider, &call, PATIENCE).await?, &base)?;
    turn.kept.by = model.provider;
    Ok(turn)
}

fn headers(key: &Key) -> Vec<(String, String)> {
    let kind = ("Content-Type".to_owned(), "application/json".to_owned());
    let sign = (!key.is_empty()).then(|| ("Authorization".to_owned(), format!("Bearer {}", key.expose())));
    [kind].into_iter().chain(sign).collect()
}

async fn carry(provider: Provider, call: &Call, patience: Duration) -> Result<Vec<u8>, Trouble> {
    let route = if provider == Provider::ThisComputer { Route::ThisComputer } else { Route::Internet };
    let reply = Stranger::patient(route, patience).request(call, LARGEST_ANSWER).await.map_err(|error| match error {
        RequestError::Status(status) => compatible::refused(status, &[]),
        RequestError::Transport(why) => Trouble::Unreachable(why),
    })?;
    if (200..300).contains(&reply.status) { Ok(reply.body) } else { Err(compatible::refused(reply.status, &reply.body)) }
}

pub async fn models(model: &Model, key: &Key) -> Result<Vec<String>, Trouble> {
    let mut models = match model.provider {
        #[cfg(not(target_family = "wasm"))]
        Provider::Anthropic => crate::native::models(key, (LOOK, LARGEST_ANSWER)).await?,
        #[cfg(target_family = "wasm")]
        Provider::Anthropic | Provider::ClaudeCode => return Err(Trouble::Unreachable(NOT_HERE.to_owned())),
        #[cfg(not(target_family = "wasm"))]
        Provider::ClaudeCode => return crate::claude_code::models((LOOK, LARGEST_ANSWER)).await,
        Provider::Compatible | Provider::ThisComputer => {
            let call = Call { method: Method::Get, url: format!("{}{MODELS}", model.base()?), headers: headers(key), body: Vec::new() };
            compatible::models(&carry(model.provider, &call, LOOK).await?)?
        }
    };
    models.sort_unstable();
    models.dedup();
    Ok(models)
}

pub async fn ask(model: &Model, key: &Key, question: &Question) -> Result<Turn, Trouble> {
    match model.provider {
        #[cfg(not(target_family = "wasm"))]
        Provider::Anthropic => crate::native::ask(model, key, question, (PATIENCE, LARGEST_ANSWER)).await,
        #[cfg(target_family = "wasm")]
        Provider::Anthropic | Provider::ClaudeCode => Err(Trouble::Unreachable(NOT_HERE.to_owned())),
        #[cfg(not(target_family = "wasm"))]
        Provider::ClaudeCode => crate::claude_code::ask(model.name.trim(), question, (PATIENCE, LARGEST_ANSWER)).await,
        Provider::Compatible | Provider::ThisComputer => ask_compatible(model, key, question).await,
    }
}

pub async fn try_out(model: &Model, key: &Key) -> Result<Ability, Trouble> {
    let schema = json!({ "type": "object", "properties": {}, "required": [], "additionalProperties": false });
    let tool = Tool { name: READY.to_owned(), help: "Says that you can use tools".to_owned(), schema };
    let question = Conversation::new("Use the tool `ready` once, and say nothing else.", vec![tool]).say("Are you ready?".to_owned());
    let turn = ask(model, key, &question).await?;
    Ok(if turn.calls.iter().any(|call| call.name == READY) { Ability::UsesTools } else { Ability::OnlyTalks })
}
