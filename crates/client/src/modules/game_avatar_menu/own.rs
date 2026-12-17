use crate::host::Ctx;

const MAIN: [&str; 4] = ["change_looks", "dance", "expressions", "signs"];
const EXPRESSIONS: [&str; 5] = ["wave", "laugh", "blow", "jump", "idle"];
const DANCES: [&str; 6] = ["dance_stop", "dance_1", "dance_2", "dance_3", "dance_4", "back"];
pub const VIP: [&str; 3] = ["laugh", "blow", "jump"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
    Expressions,
    Dances,
}

pub fn buttons(mode: Mode, sitting: bool) -> Vec<&'static str> {
    match mode {
        Mode::Normal => MAIN.to_vec(),
        Mode::Dances => DANCES.to_vec(),
        Mode::Expressions => {
            let mut list = EXPRESSIONS.to_vec();
            list.push(if sitting { "stand" } else { "sit" });
            list.push("back");
            list
        }
    }
}

pub enum Outcome {
    Switch(Mode),
    Done,
    Ignored,
}

pub fn act(ctx: &mut Ctx, button: &str) -> Outcome {
    let int = |n: i32| {
        move |w: &mut proto::wire::Writer| {
            w.int(n);
        }
    };
    match button {
        "expressions" => return Outcome::Switch(Mode::Expressions),
        "dance" => return Outcome::Switch(Mode::Dances),
        "back" => return Outcome::Switch(Mode::Normal),
        "change_looks" => ctx.emit(crate::host::Event::OpenAvatarEditor),
        "wave" => ctx.send("AvatarExpression", int(1)),
        "blow" => ctx.send("AvatarExpression", int(2)),
        "laugh" => ctx.send("AvatarExpression", int(3)),
        "idle" => ctx.send("AvatarExpression", int(5)),
        "jump" => ctx.send("AvatarExpression", int(6)),
        "sit" => ctx.send("ChangePosture", int(1)),
        "stand" => ctx.send("ChangePosture", int(0)),
        "dance_stop" => ctx.send("Dance", int(0)),
        d if d.starts_with("dance_") => ctx.send("Dance", int(d[6..].parse().unwrap_or(1))),
        _ => return Outcome::Ignored,
    }
    Outcome::Done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_offer_sit_or_stand_by_posture() {
        assert_eq!(buttons(Mode::Expressions, false), vec!["wave", "laugh", "blow", "jump", "idle", "sit", "back"]);
        assert!(buttons(Mode::Expressions, true).contains(&"stand"));
        assert_eq!(buttons(Mode::Normal, false), MAIN.to_vec());
    }
}
