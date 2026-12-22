use assets::gamedata::Variables;

use crate::engine::extensions::Extension;
use crate::host::{Ctx, Event, ToolbarIcon};
use crate::session::notification::HelpRequest;
use crate::session::welcome::{Anchor, Side, Target, WelcomePrompt};

const WING: &str = "new.user.wing";
const DELAY: &str = "new.user.promo.delay";
const DEFAULT_DELAY: f32 = 10.0;
const ROOM_DELAY: &str = "new.user.promo.room.delay";
const DEFAULT_ROOM_DELAY: f32 = 180.0;
const OWN_ROOM: WelcomePrompt = WelcomePrompt {
    anchor: Anchor::Icon(ToolbarIcon::Navigator),
    text: "new.user.promo.room",
    side: Side::Left,
    target: Some(Target::OwnRooms),
};

struct Timer {
    left: f32,
    prompt: WelcomePrompt,
}

pub struct Promos {
    timers: [Option<Timer>; 2],
}

fn wing_prompt(wing: &str) -> Option<WelcomePrompt> {
    let left = |icon: ToolbarIcon, text: &'static str, target: Target| WelcomePrompt {
        anchor: Anchor::Icon(icon),
        text,
        side: Side::Left,
        target: Some(target),
    };
    Some(match wing {
        "social" => left(ToolbarIcon::Navigator, "new.user.promo.social", Target::Navigator),
        "group" => WelcomePrompt { anchor: Anchor::RoomGroup, text: "new.user.promo.group", side: Side::Right, target: None },
        "quest" => left(ToolbarIcon::Progression, "new.user.promo.quest", Target::Quests),
        "game" => left(ToolbarIcon::Games, "new.user.promo.game", Target::Games),
        _ => return None,
    })
}

impl Promos {
    pub fn new(variables: &Variables) -> Self {
        let delay = |key: &str, default: f32| variables.get(key).and_then(|value| value.trim().parse().ok()).unwrap_or(default);
        let prompt = wing_prompt(&variables.get(WING).unwrap_or_default());
        let timer = |left: f32, prompt: WelcomePrompt| (left > 0.0).then_some(Timer { left, prompt });
        Self {
            timers: [
                prompt.and_then(|prompt| timer(delay(DELAY, DEFAULT_DELAY), prompt)),
                prompt.and_then(|_| timer(delay(ROOM_DELAY, DEFAULT_ROOM_DELAY), OWN_ROOM)),
            ],
        }
    }

    pub fn tick(&mut self, ctx: &mut Ctx, dt: f32) {
        for slot in &mut self.timers {
            let Some(timer) = slot.as_mut() else { continue };
            timer.left -= dt;
            if timer.left > 0.0 {
                continue;
            }
            let prompt = timer.prompt;
            *slot = None;
            if prompt == OWN_ROOM || is_shown(ctx, prompt.anchor) {
                ctx.emit(Event::Help(HelpRequest::Welcome(prompt)));
            }
        }
    }
}

fn is_shown(ctx: &Ctx, anchor: Anchor) -> bool {
    match anchor {
        Anchor::Icon(icon) => ctx.state.hud.icons[icon.index()].is_some(),
        Anchor::RoomGroup => ctx.state.extensions.top(Extension::RoomGroupInfo).is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delays(text: &str) -> [Option<f32>; 2] {
        Promos::new(&Variables::parse(text)).timers.map(|timer| timer.map(|timer| timer.left))
    }

    #[test]
    fn only_known_wings_wait_for_their_prompts() {
        assert_eq!(delays(""), [None, None]);
        assert_eq!(delays("new.user.wing=other"), [None, None]);
        assert_eq!(delays("new.user.wing=quest"), [Some(10.0), Some(180.0)]);
        assert_eq!(delays("new.user.wing=social\nnew.user.promo.delay=-1\nnew.user.promo.room.delay=5"), [None, Some(5.0)]);
    }
}
