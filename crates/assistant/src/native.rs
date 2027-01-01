use std::time::Duration;

use anthropic::transport::{AttemptOptions, Body, HttpClient, TransportError, http, sleep_fn};
use anthropic::types::messages::{
    CacheControl, ContentBlockParam, Message, MessageCreateParams, MessageParam, StopReason, Tool as SentTool, ToolInputSchema,
    ToolResultBlockParam, ToolUseBlockParam,
};
use anthropic::types::models::ModelListParams;
use anthropic::{ApiErrorKind, CallError, Client};
use platform::http::{Call, Method, Route, Stranger};
use serde_json::{Value, json};

use crate::conversation::Question;
use crate::model::{Key, Model, Provider};
use crate::turn::{End, Entry, Kept, Spent, Tool, ToolCall, ToolResult, Trouble, Turn};

const MOST_TOKENS: i64 = 16_000;
const RETRIES: u32 = 2;

struct Carried {
    stranger: Stranger,
    largest: u64,
}

impl HttpClient for Carried {
    async fn send(&self, request: http::Request<Body>, _: AttemptOptions) -> Result<http::Response<Body>, TransportError> {
        let (parts, body) = request.into_parts();
        let header = |(name, value): (&http::HeaderName, &http::HeaderValue)| Some((name.to_string(), value.to_str().ok()?.to_owned()));
        let method = if parts.method == http::Method::GET { Method::Get } else { Method::Post };
        let call = Call {
            method,
            url: parts.uri.to_string(),
            headers: parts.headers.iter().filter_map(header).collect(),
            body: body.bytes().await.map_err(TransportError::other)?.to_vec(),
        };
        let reply = self.stranger.request(&call, self.largest).await.map_err(TransportError::io)?;
        let mut response = http::Response::builder().status(reply.status);
        for (name, value) in &reply.headers {
            response = response.header(name, value);
        }
        response.body(Body::from(reply.body)).map_err(TransportError::other)
    }
}

fn result(ToolResult { id, text, is_fine }: &ToolResult) -> ContentBlockParam {
    ToolResultBlockParam::new(id).content(text.as_str()).is_error(!is_fine).into()
}

fn said(text: &str, calls: &[ToolCall]) -> MessageParam {
    let words = (!text.is_empty()).then(|| ContentBlockParam::text(text));
    let call = |ToolCall { id, name, given }: &ToolCall| {
        let given: Value = serde_json::from_str(given).unwrap_or_else(|_| json!({}));
        ContentBlockParam::from(ToolUseBlockParam::builder().id(id).input(given).name(name).build())
    };
    MessageParam::assistant(words.into_iter().chain(calls.iter().map(call)).collect::<Vec<_>>())
}

fn message(entry: &Entry) -> MessageParam {
    match entry {
        Entry::Player(words) => MessageParam::user(words.as_str()),
        Entry::Model { kept: Some(kept), .. } if kept.by == Provider::Anthropic => MessageParam::from_raw(kept.message.clone()),
        Entry::Model { text, calls, .. } => said(text, calls),
        Entry::Results(results) => MessageParam::user(results.iter().map(result).collect::<Vec<_>>()),
    }
}

fn tool(Tool { name, help, schema }: &Tool) -> Result<SentTool, Trouble> {
    let schema = ToolInputSchema::try_from(schema.clone()).map_err(|error| Trouble::Unreadable(error.to_string()))?;
    Ok(SentTool::new(name, schema).description(help.as_str()))
}

fn params(name: &str, question: &Question) -> Result<MessageCreateParams, Trouble> {
    let messages: Vec<MessageParam> = question.entries.iter().map(|entry| message(entry)).collect();
    let mut params = MessageCreateParams::new(name, messages, MOST_TOKENS).cache_control(CacheControl::ephemeral());
    if !question.instructions.is_empty() {
        params = params.system(&*question.instructions);
    }
    for one in question.tools.iter() {
        params = params.add_tool(tool(one)?);
    }
    Ok(params)
}

fn turn(message: Message) -> Result<Turn, Trouble> {
    let end = match &message.stop_reason {
        Some(StopReason::ToolUse) => End::UsesTools,
        Some(StopReason::EndTurn | StopReason::StopSequence) | None => End::Finished,
        Some(StopReason::MaxTokens) => End::CutOff,
        Some(StopReason::Refusal) => End::Declined,
        Some(other) => return Err(Trouble::Unreadable(format!("it stopped with {other:?}"))),
    };
    let call = |call: &anthropic::types::messages::ToolUseBlock| ToolCall {
        id: call.id.clone(),
        name: call.name.clone(),
        given: call.input.to_string(),
    };
    let calls = if end == End::UsesTools { message.tool_uses().map(call).collect() } else { Vec::new() };
    let usage = &message.usage;
    let count = |tokens: i64| u32::try_from(tokens).unwrap_or(u32::MAX);
    let spent = Spent {
        fresh: count(usage.input_tokens + usage.cache_creation_input_tokens.unwrap_or_default()),
        reused: count(usage.cache_read_input_tokens.unwrap_or_default()),
        written: count(usage.output_tokens),
    };
    let text = message.text();
    let kept = serde_json::to_value(MessageParam::from(message)).map_err(|error| Trouble::Unreadable(error.to_string()))?;
    let thoughts = kept["content"].as_array().into_iter().flatten().filter_map(|block| block["thinking"].as_str());
    let thought = thoughts.collect::<Vec<_>>().join("\n").trim().to_owned();
    Ok(Turn { text, thought, calls, end, spent, kept: Kept { by: Provider::Anthropic, at: String::new(), message: kept } })
}

fn trouble(error: &CallError) -> Trouble {
    match error {
        CallError::Api(api) => match api.kind() {
            ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied => Trouble::Key,
            ApiErrorKind::RateLimit => Trouble::Busy,
            ApiErrorKind::NotFound => Trouble::Missing,
            _ => Trouble::Refused { status: api.status().as_u16(), why: api.to_string() },
        },
        CallError::Decode(decode) => Trouble::Unreadable(decode.to_string()),
        other => Trouble::Unreachable(other.to_string()),
    }
}

pub async fn ask(model: &Model, key: &Key, question: &Question, (patience, largest): (Duration, u64)) -> Result<Turn, Trouble> {
    let carried = Carried { stranger: Stranger::patient(Route::Internet, patience), largest };
    ask_by(carried, (model, key), question, patience).await
}

fn client(way: impl HttpClient, key: &Key, patience: Duration) -> Result<Client, Trouble> {
    Client::builder()
        .api_key(key.expose())
        .http_client(way)
        .async_sleep(sleep_fn(platform::task::sleep))
        .timeout(patience)
        .max_retries(RETRIES)
        .max_redirects(0)
        .build()
        .map_err(|error| Trouble::Unreachable(error.to_string()))
}

async fn ask_by(way: impl HttpClient, (model, key): (&Model, &Key), question: &Question, patience: Duration) -> Result<Turn, Trouble> {
    let client = client(way, key, patience)?;
    let reply = client.messages().create(params(model.name.trim(), question)?).await.map_err(|error| trouble(&error))?;
    turn(reply)
}

pub async fn models(key: &Key, (patience, largest): (Duration, u64)) -> Result<Vec<String>, Trouble> {
    let carried = Carried { stranger: Stranger::patient(Route::Internet, patience), largest };
    let client = client(carried, key, patience)?;
    let mut listed = client.models().list(ModelListParams::new()).auto_pager();
    let mut models = Vec::new();
    while let Some(model) = listed.try_next().await.map_err(|error| trouble(&error))? {
        models.push(model.id);
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use anthropic::transport::client_fn;

    use super::*;
    use crate::conversation::{Conversation, Next};

    #[derive(Default)]
    struct Seen {
        bodies: Vec<Value>,
        keys: Vec<String>,
    }

    fn asked(question: &Question, status: u16, reply: &Value) -> (Result<Turn, Trouble>, Seen) {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let way = {
            let (seen, reply) = (Arc::clone(&seen), reply.to_string());
            client_fn(move |request: http::Request<Body>, _| async move {
                let key = request.headers().get("authorization").and_then(|key| key.to_str().ok()).unwrap_or_default().to_owned();
                assert_eq!(request.uri().host(), Some("api.anthropic.com"));
                let body = request.into_body().bytes().await.map_err(TransportError::other)?;
                let mut seen = seen.lock().expect("nobody failed while holding it");
                seen.bodies.push(serde_json::from_slice(&body).expect("a body of JSON"));
                seen.keys.push(key);
                let response = http::Response::builder().status(status).header("content-type", "application/json");
                response.header("x-should-retry", "false").body(Body::from(reply)).map_err(TransportError::other)
            })
        };
        let model = Model { provider: Provider::Anthropic, address: String::new(), name: "claude-opus-5-6".into() };
        let turn = pollster::block_on(ask_by(way, (&model, &Key::new("k")), question, Duration::from_secs(5)));
        (turn, std::mem::take(&mut *seen.lock().expect("nobody failed while holding it")))
    }

    fn reply(stop: &str, content: &Value) -> Value {
        json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6", "content": content,
            "stop_reason": stop, "stop_sequence": null,
            "usage": { "input_tokens": 10, "cache_read_input_tokens": 30, "cache_creation_input_tokens": 0, "output_tokens": 7 }
        })
    }

    fn talk() -> Conversation {
        let schema = json!({ "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] });
        Conversation::new("You count.", vec![Tool { name: "count".into(), help: "Counts".into(), schema }])
    }

    #[test]
    fn a_turn_with_its_thinking_goes_back_as_it_came() {
        let mut talk = talk();
        let content = json!([
            { "type": "thinking", "thinking": "", "signature": "sig" },
            { "type": "tool_use", "id": "t1", "name": "count", "input": { "name": "Chair" } }
        ]);
        let (turn, seen) = asked(&talk.say("How many?".into()), 200, &reply("tool_use", &content));
        assert_eq!((seen.keys[0].as_str(), &seen.bodies[0]["tools"][0]["name"]), ("Bearer k", &json!("count")));
        let turn = turn.expect("a turn");
        assert_eq!((turn.spent, turn.calls[0].given.as_str()), (Spent { fresh: 10, reused: 30, written: 7 }, r#"{"name":"Chair"}"#));
        assert!(matches!(talk.answered(Ok(turn)), Next::Use(_)));
        let Next::Ask(question) = talk.used("4".into(), true) else { panic!("the model goes on") };
        let (turn, seen) = asked(&question, 200, &reply("end_turn", &json!([{ "type": "text", "text": "There are 4" }])));
        assert_eq!(turn.map(|turn| (turn.text, turn.end)), Ok(("There are 4".into(), End::Finished)));
        let messages = &seen.bodies[0]["messages"];
        assert_eq!(messages[1]["content"], content);
        assert_eq!((&messages[2]["content"][0]["tool_use_id"], &messages[2]["content"][0]["is_error"]), (&json!("t1"), &json!(false)));
    }

    #[test]
    fn a_refusal_is_told_by_what_the_player_can_do() {
        let question = talk().say("Hello".into());
        let error = |kind: &str| json!({ "type": "error", "error": { "type": kind, "message": "no" } });
        let trouble = |status, kind| asked(&question, status, &error(kind)).0.expect_err("it is refused");
        assert_eq!(trouble(401, "authentication_error"), Trouble::Key);
        assert_eq!(trouble(429, "rate_limit_error"), Trouble::Busy);
        assert_eq!(trouble(404, "not_found_error"), Trouble::Missing);
        assert!(matches!(trouble(400, "invalid_request_error"), Trouble::Refused { status: 400, .. }));
        let declined = asked(&question, 200, &reply("refusal", &json!([]))).0;
        assert_eq!(declined.map(|turn| turn.end), Ok(End::Declined));
    }

    #[test]
    fn what_another_provider_said_is_written_again() {
        let kept = Kept { by: Provider::Compatible, at: String::new(), message: json!({ "role": "assistant" }) };
        let calls = vec![ToolCall { id: "a".into(), name: "count".into(), given: r#"{"name":"Lamp"}"#.into() }];
        let written = serde_json::to_value(message(&Entry::Model { text: "Hi".into(), calls, kept: Some(kept) })).expect("a message");
        assert_eq!((&written["content"][0]["text"], &written["content"][1]["input"]["name"]), (&json!("Hi"), &json!("Lamp")));
    }
}
