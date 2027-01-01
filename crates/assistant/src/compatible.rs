use serde_json::{Map, Value, json};

use crate::conversation::Question;
use crate::model::Provider;
use crate::turn::{End, Entry, Kept, Spent, Tool, ToolCall, Trouble, Turn};

const LONGEST_WHY: usize = 300;
const THOUGHTS: [&str; 2] = ["reasoning_content", "reasoning"];
const LONG_NAME: &str = "models/";

fn tool(Tool { name, help, schema }: &Tool) -> Value {
    json!({ "type": "function", "function": { "name": name, "description": help, "parameters": schema } })
}

fn said(text: &str, calls: &[ToolCall]) -> Value {
    let mut message = json!({ "role": "assistant", "content": text });
    if !calls.is_empty() {
        let call = |ToolCall { id, name, given }: &ToolCall| json!({ "id": id, "type": "function", "function": { "name": name, "arguments": given } });
        message["tool_calls"] = calls.iter().map(call).collect();
    }
    message
}

fn messages(entry: &Entry, base: &str) -> Vec<Value> {
    match entry {
        Entry::Player(words) => vec![json!({ "role": "user", "content": words })],
        Entry::Model { kept: Some(kept), .. } if kept.by != Provider::Anthropic && kept.at == base => vec![kept.message.clone()],
        Entry::Model { text, calls, .. } => vec![said(text, calls)],
        Entry::Results(results) => {
            results.iter().map(|result| json!({ "role": "tool", "tool_call_id": result.id, "content": result.text })).collect()
        }
    }
}

pub fn body(name: &str, base: &str, question: &Question) -> Value {
    let mut all = Vec::with_capacity(question.entries.len() + 1);
    if !question.instructions.is_empty() {
        all.push(json!({ "role": "system", "content": &*question.instructions }));
    }
    all.extend(question.entries.iter().flat_map(|entry| messages(entry, base)));
    let mut body = Map::from_iter([("model".to_owned(), name.into()), ("messages".to_owned(), all.into())]);
    if !question.tools.is_empty() {
        body.insert("tools".to_owned(), question.tools.iter().map(tool).collect());
    }
    body.into()
}

fn call(at: usize, call: &Value) -> Option<ToolCall> {
    let function = &call["function"];
    let given = match &function["arguments"] {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let id = call["id"].as_str().filter(|id| !id.is_empty()).map_or_else(|| format!("call_{at}"), str::to_owned);
    Some(ToolCall { id, name: function["name"].as_str()?.to_owned(), given })
}

fn count(usage: &Value, name: &str) -> u32 {
    usage[name].as_u64().and_then(|count| u32::try_from(count).ok()).unwrap_or_default()
}

pub fn read(body: &[u8], base: &str) -> Result<Turn, Trouble> {
    let reply: Value = serde_json::from_slice(body).map_err(|error| Trouble::Unreadable(error.to_string()))?;
    let choice = &reply["choices"][0];
    let message = choice["message"].as_object().ok_or_else(|| Trouble::Unreadable("it has no message".to_owned()))?;
    let calls: Vec<ToolCall> = message
        .get("tool_calls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(at, one)| call(at, one))
        .collect();
    let text = message.get("content").and_then(Value::as_str).unwrap_or_default().to_owned();
    let thought = THOUGHTS.iter().find_map(|name| message.get(*name)?.as_str()).unwrap_or_default().to_owned();
    let end = match choice["finish_reason"].as_str() {
        Some("length") => End::CutOff,
        Some("content_filter") => End::Declined,
        _ if calls.is_empty() => End::Finished,
        _ => End::UsesTools,
    };
    let has_ids = message.get("tool_calls").and_then(Value::as_array).is_none_or(|calls| calls.iter().all(|call| call["id"].is_string()));
    let kept = if has_ids { Value::Object(message.clone()) } else { said(&text, &calls) };
    let usage = &reply["usage"];
    let reused = count(&usage["prompt_tokens_details"], "cached_tokens");
    let spent = Spent { fresh: count(usage, "prompt_tokens").saturating_sub(reused), reused, written: count(usage, "completion_tokens") };
    Ok(Turn { text, thought, calls, end, spent, kept: Kept { by: Provider::Compatible, at: base.to_owned(), message: kept } })
}

pub fn models(body: &[u8]) -> Result<Vec<String>, Trouble> {
    let reply: Value = serde_json::from_slice(body).map_err(|error| Trouble::Unreadable(error.to_string()))?;
    let listed = reply["data"].as_array().ok_or_else(|| Trouble::Unreadable("it has no list of models".to_owned()))?;
    let name = |model: &Value| Some(model["id"].as_str()?.trim_start_matches(LONG_NAME).to_owned());
    Ok(listed.iter().filter_map(name).collect())
}

pub fn refused(status: u16, body: &[u8]) -> Trouble {
    match status {
        401 | 403 => Trouble::Key,
        402 | 429 | 529 => Trouble::Busy,
        404 => Trouble::Missing,
        _ => {
            let reply: Value = serde_json::from_slice(body).unwrap_or_default();
            let error = &reply["error"];
            let why = error["message"].as_str().or_else(|| error.as_str()).unwrap_or_default();
            Trouble::Refused { status, why: why.chars().take(LONGEST_WHY).collect() }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::session::Session;
    use crate::turn::ToolResult;

    const AT: &str = "https://ai.example/v1";

    fn question(entries: Vec<Entry>) -> Question {
        let tools = vec![Tool { name: "count".into(), help: "Counts".into(), schema: json!({ "type": "object" }) }];
        Question {
            instructions: "You count.".into(),
            tools: tools.into(),
            entries: entries.into_iter().map(Arc::new).collect(),
            session: Session::default(),
        }
    }

    #[test]
    fn a_reply_with_tools_goes_back_as_it_came() {
        let reply = br#"{"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"reasoning":"hm",
            "tool_calls":[{"id":"a1","type":"function","function":{"name":"count","arguments":"{\"name\":\"Chair\"}"}}]}}],
            "usage":{"prompt_tokens":12,"completion_tokens":5,"prompt_tokens_details":{"cached_tokens":8}}}"#;
        let turn = read(reply, AT).expect("a turn");
        assert_eq!((turn.end, turn.calls[0].given.as_str()), (End::UsesTools, r#"{"name":"Chair"}"#));
        assert_eq!(turn.thought, "hm");
        assert_eq!(turn.spent, Spent { fresh: 4, reused: 8, written: 5 });
        let results = vec![ToolResult { id: "a1".into(), text: "4".into(), is_fine: true }];
        let model = Entry::Model { text: turn.text, calls: turn.calls, kept: Some(turn.kept) };
        let body = body("m", AT, &question(vec![Entry::Player("How many?".into()), model, Entry::Results(results)]));
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][2]["reasoning"], "hm");
        assert_eq!(body["messages"][3], json!({ "role": "tool", "tool_call_id": "a1", "content": "4" }));
        assert_eq!(body["tools"][0]["function"]["name"], "count");
    }

    #[test]
    fn what_another_provider_said_is_written_again() {
        let kept = Kept { by: Provider::Anthropic, at: String::new(), message: json!({ "content": [] }) };
        let calls = vec![ToolCall { id: "t".into(), name: "count".into(), given: "{}".into() }];
        let body = body("m", AT, &question(vec![Entry::Model { text: "Hi".into(), calls, kept: Some(kept) }]));
        assert_eq!(body["messages"][1]["content"], "Hi");
        assert_eq!(body["messages"][1]["tool_calls"][0]["function"]["arguments"], "{}");
    }

    #[test]
    fn what_was_said_at_another_service_is_written_again() {
        let kept = Kept { by: Provider::Compatible, at: "https://other.example/v1".into(), message: json!({ "reasoning": "hm" }) };
        let body = body("m", AT, &question(vec![Entry::Model { text: "Hi".into(), calls: Vec::new(), kept: Some(kept) }]));
        assert_eq!(body["messages"][1], json!({ "role": "assistant", "content": "Hi" }));
    }

    #[test]
    fn the_models_are_read_by_their_name() {
        let listed = models(br#"{"data":[{"id":"models/small"},{"id":"maker/large"},{"name":"no id"}]}"#);
        assert_eq!(listed, Ok(vec!["small".to_owned(), "maker/large".to_owned()]));
        assert!(models(b"{}").is_err());
    }

    #[test]
    fn a_call_without_an_id_gets_one_and_what_was_cut_is_known() {
        let turn =
            read(br#"{"choices":[{"message":{"content":"","tool_calls":[{"function":{"name":"count","arguments":{"a":1}}}]}}]}"#, AT)
                .expect("a turn");
        assert_eq!((turn.calls[0].id.as_str(), turn.calls[0].given.as_str()), ("call_0", r#"{"a":1}"#));
        assert_eq!(turn.kept.message["tool_calls"][0]["id"], "call_0");
        let cut = read(br#"{"choices":[{"finish_reason":"length","message":{"content":"There ar"}}]}"#, AT).expect("a turn");
        assert_eq!(cut.end, End::CutOff);
        assert!(matches!(read(b"<html>", AT), Err(Trouble::Unreadable(_))) && matches!(read(b"{}", AT), Err(Trouble::Unreadable(_))));
    }

    #[test]
    fn a_refusal_says_what_the_player_can_do() {
        assert_eq!((refused(401, b""), refused(429, b""), refused(404, b"")), (Trouble::Key, Trouble::Busy, Trouble::Missing));
        let why = refused(400, br#"{"error":{"message":"this model has no tools"}}"#);
        assert_eq!(why, Trouble::Refused { status: 400, why: "this model has no tools".into() });
    }
}
