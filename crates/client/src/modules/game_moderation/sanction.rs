use assets::gamedata::Variables;
use proto::messages::CfhSanction;
use ui::window::Window;

use crate::host::State;
use crate::windows::dropdown::populate;

pub const TOPICS: &str = "cfh_topics";
const HOURS_IN_DAY: i32 = 24;

pub fn describe(sanction: &CfhSanction) -> String {
    let scope = if sanction.avatar_only { " (avatar) " } else { " " };
    let length = if sanction.hours > HOURS_IN_DAY {
        format!("{} days", f64::from(sanction.hours) / f64::from(HOURS_IN_DAY))
    } else {
        format!("{}h", sanction.hours)
    };
    let mut text = format!("{}{scope}{length}", sanction.name);
    for extra in [&sanction.trade_lock, &sanction.machine_ban] {
        if !extra.is_empty() {
            text.push_str(" & ");
            text.push_str(extra);
        }
    }
    text
}

fn topic_name(texts: &Variables, topic: i32) -> String {
    texts.get(&format!("help.cfh.topic.{topic}")).unwrap_or_default()
}

pub fn list_topics(window: &mut Window, state: &State, chosen: Option<usize>) {
    let Some(boot) = state.boot.as_ref() else { return };
    let names = state.moderation.topics.iter().map(|topic| topic_name(&boot.gamedata.texts, *topic)).collect();
    populate(window, TOPICS, names, chosen.and_then(|index| i32::try_from(index).ok()).unwrap_or(-1));
}

pub fn chosen_topic(window: &Window, topics: &[i32]) -> Option<i32> {
    let index = window.root.find(TOPICS).and_then(ui::dropmenu::selection)?;
    topics.get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sanction(hours: i32) -> CfhSanction {
        CfhSanction {
            issue_id: 1,
            account_id: 2,
            name: "Ban".into(),
            hours,
            avatar_only: false,
            trade_lock: String::new(),
            machine_ban: String::new(),
        }
    }

    #[test]
    fn sanctions_tell_their_length_scope_and_extra_locks() {
        assert_eq!(describe(&sanction(24)), "Ban 24h");
        assert_eq!(describe(&sanction(168)), "Ban 7 days");
        assert_eq!(describe(&sanction(36)), "Ban 1.5 days");
        let full = CfhSanction { avatar_only: true, trade_lock: "trade lock".into(), machine_ban: "machine".into(), ..sanction(1) };
        assert_eq!(describe(&full), "Ban (avatar) 1h & trade lock & machine");
    }
}
