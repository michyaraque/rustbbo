use proto::messages::{Sanction, SanctionKind};

use crate::content::localization::fill;

pub const NOTHING: &str = "settings.help.sanction_information.description";
const HOURS_PER_DAY: i32 = 24;

pub fn describe(sanctions: &[Sanction], text: impl Fn(&str) -> String) -> Vec<String> {
    sanctions.iter().filter(|sanction| !sanction.description.is_empty()).map(|sanction| block(sanction, &text)).collect()
}

fn block(sanction: &Sanction, text: &impl Fn(&str) -> String) -> String {
    let mut lines = vec![sanction.description.clone()];
    let on_probation = sanction.probation_hours_left > 0;
    if sanction.gradual && (on_probation || !sanction.next.name.is_empty()) {
        lines.push(String::new());
        lines.push(text("help.sanction.probation.reminder"));
        if on_probation {
            let days = (sanction.probation_hours_left + HOURS_PER_DAY - 1) / HOURS_PER_DAY;
            lines.push(format!("{} {days}", text("help.sanction.probation.days.left")));
        }
        if !sanction.next.name.is_empty() {
            lines.extend([String::new(), next(&sanction.next, text), String::new()]);
        }
    }
    lines.join("\n")
}

fn next(kind: &SanctionKind, text: &impl Fn(&str) -> String) -> String {
    match kind.name.as_str() {
        "ALERT" => text("help.sanction.next.alert"),
        "MUTE" => fill(&text("help.sanction.next.mute"), "hours", &kind.hours.to_string()),
        "BAN_PERMANENT" => text("help.sanction.next.permban"),
        _ if kind.hours > HOURS_PER_DAY => fill(&text("help.sanction.next.ban.days"), "days", &(kind.hours / HOURS_PER_DAY).to_string()),
        _ => fill(&text("help.sanction.next.ban"), "hours", &kind.hours.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(key: &str) -> String {
        match key {
            "help.sanction.next.ban.days" => "ban %days% d".into(),
            "help.sanction.next.mute" => "mute %hours% h".into(),
            other => other.rsplit('.').next().unwrap_or_default().to_owned(),
        }
    }

    fn sanction(gradual: bool, left: i32, name: &str, hours: i32) -> Sanction {
        Sanction {
            description: "Muted".into(),
            gradual,
            probation_hours_left: left,
            next: SanctionKind { name: name.into(), hours, probation_days: 0 },
            ..Sanction::default()
        }
    }

    #[test]
    fn gradual_sanctions_tell_the_probation_and_what_comes_next() {
        let blocks = describe(&[sanction(true, 25, "BAN", 72), sanction(false, 25, "BAN", 72), sanction(true, 0, "", 0)], text);
        assert_eq!(blocks, ["Muted\n\nreminder\nleft 2\n\nban 3 d\n", "Muted", "Muted"]);
        assert_eq!(describe(&[sanction(true, 0, "MUTE", 4)], text), ["Muted\n\nreminder\n\nmute 4 h\n"]);
    }

    #[test]
    fn sanctions_without_description_are_left_out() {
        assert!(describe(&[Sanction::default()], text).is_empty());
    }
}
