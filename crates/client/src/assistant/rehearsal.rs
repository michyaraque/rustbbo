use ::assistant::{End, Entry, Kept, Provider, Question, Spent, ToolCall, Turn};
use serde_json::Value;

const MOST_SHOWN: usize = 400;

fn turn(text: String, calls: Vec<ToolCall>) -> Turn {
    let end = if calls.is_empty() { End::Finished } else { End::UsesTools };
    let kept = Kept { by: Provider::Anthropic, at: String::new(), message: Value::Null };
    Turn { text, thought: String::new(), calls, end, spent: Spent::default(), kept }
}

fn spoken(name: &str) -> String {
    name.replace('_', " ")
}

fn asked(question: &Question, words: &str) -> Option<ToolCall> {
    let (lower, given) = (words.to_lowercase(), words.find('{').map_or("{}", |at| &words[at..]));
    let named = question.tools.iter().filter(|tool| lower.contains(&tool.name) || lower.contains(&spoken(&tool.name)));
    let tool = named.max_by_key(|tool| tool.name.len())?;
    Some(ToolCall { id: format!("call_{}", question.entries.len()), name: tool.name.clone(), given: given.to_owned() })
}

pub fn answer(question: &Question) -> Turn {
    match question.entries.last().map(AsRef::as_ref) {
        Some(Entry::Results(results)) => {
            let told: Vec<String> = results.iter().map(|result| result.text.chars().take(MOST_SHOWN).collect()).collect();
            turn(format!("This is a pretend AI. The tool answered: {}", told.join("\n")), Vec::new())
        }
        Some(Entry::Player(words)) => match asked(question, words) {
            Some(call) => turn(format!("I use {}", spoken(&call.name)), vec![call]),
            None => {
                let names: Vec<&str> = question.tools.iter().map(|tool| tool.name.as_str()).collect();
                let help = "This is a pretend AI. Write the name of a tool, with its arguments in JSON behind it if it has any";
                turn(if names.is_empty() { help.to_owned() } else { format!("{help}: {}", names.join(", ")) }, Vec::new())
            }
        },
        _ => turn(String::new(), Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use ::assistant::{Conversation, Next, Tool};

    use super::*;

    #[test]
    fn it_uses_the_tool_that_is_named_and_tells_what_it_answered() {
        let tool = |name: &str| Tool { name: name.into(), help: String::new(), schema: Value::Null };
        let mut talk = Conversation::new("", vec![tool("count"), tool("count_furni")]);
        let question = talk.say(r#"count_furni {"name": "chair"}"#.into());
        let Next::Use(call) = talk.answered(Ok(answer(&question))) else { panic!("it uses a tool") };
        assert_eq!((call.name.as_str(), call.given.as_str()), ("count_furni", r#"{"name": "chair"}"#));
        let Next::Ask(question) = talk.used("4".into(), true) else { panic!("it goes on") };
        let Next::End(outcome) = talk.answered(Ok(answer(&question))) else { panic!("it ends") };
        assert!(outcome.text.ends_with('4'), "{}", outcome.text);
        assert!(answer(&talk.say("hello".into())).text.contains("count, count_furni"));
    }
}
