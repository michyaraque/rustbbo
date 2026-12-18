use proto::messages::{Chat as ChatMessage, RespectNotification, UnitKind};
use proto::wire::Reader;

use crate::host::State;

pub const RESPECT_PACKET: &str = "RespectNotification";
pub const RESPECT_KIND: &str = "respect";
const GENERIC_STYLE: i32 = 1;
const RESPECT_KEY: &str = "widgets.chatbubble.respect";

pub fn respect(state: &State, r: &mut Reader) -> Option<ChatMessage> {
    let n = RespectNotification::parse(r).ok()?;
    let unit = state.units.map.values().find(|u| u.info.kind == UnitKind::User && u.info.web_id == n.user_id)?;
    let template = state.boot.as_ref().and_then(|b| b.gamedata.texts.get(RESPECT_KEY)).unwrap_or_default();
    Some(ChatMessage { index: unit.info.index, text: fill(&template, &unit.info.name), gesture: 0, style: GENERIC_STYLE })
}

fn fill(template: &str, name: &str) -> String {
    template.replace("%username%", name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_respect_text_names_the_respected_user() {
        assert_eq!(fill("%username% got a respect!", "Ana"), "Ana got a respect!");
        assert_eq!(fill("", "Ana"), "");
    }
}
