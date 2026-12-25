use framework::{Manifest, Module, ModuleDef};

use super::texts;
use crate::engine::options::RoomLighting;
use crate::host::{Client, Ctx, Event, State};
use crate::session::notification::{LIGHT_SETTINGS_LINK, Notification, NotificationStyle};

const SHOWN_MS: u32 = 20_000;
const SLOW_SECONDS: f32 = 0.04;
const PATIENCE_SECONDS: f32 = 6.0;
const TRIAL_SECONDS: f32 = 3.0;
const WORTH: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Watch {
    seconds: f32,
    frames: f32,
}

impl Watch {
    fn after(self, dt: f32) -> Self {
        Self { seconds: self.seconds + dt, frames: self.frames + 1.0 }
    }

    fn mean(self) -> f32 {
        self.seconds / self.frames.max(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Watching(Watch),
    Trying { before: f32, watch: Watch },
    Settled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    TryWithout,
    LeaveOff,
    TurnOnAgain,
}

impl Stage {
    fn next(self, dt: f32) -> (Self, Option<Verdict>) {
        match self {
            Self::Watching(watch) => {
                let watch = watch.after(dt);
                if watch.seconds < PATIENCE_SECONDS {
                    (Self::Watching(watch), None)
                } else if watch.mean() > SLOW_SECONDS {
                    (Self::Trying { before: watch.mean(), watch: Watch::default() }, Some(Verdict::TryWithout))
                } else {
                    (Self::Watching(Watch::default()), None)
                }
            }
            Self::Trying { before, watch } => {
                let watch = watch.after(dt);
                if watch.seconds < TRIAL_SECONDS {
                    return (Self::Trying { before, watch }, None);
                }
                (Self::Settled, Some(if watch.mean() < before * WORTH { Verdict::LeaveOff } else { Verdict::TurnOnAgain }))
            }
            Self::Settled => (Self::Settled, None),
        }
    }
}

pub struct SlowLights {
    stage: Stage,
}

impl Default for SlowLights {
    fn default() -> Self {
        Self { stage: Stage::Watching(Watch::default()) }
    }
}

impl ModuleDef<Client> for SlowLights {
    const MANIFEST: Manifest = Manifest::new("client_graphics_lights")
        .describe("Turns off the lights of the rooms in a computer that is slow with them")
        .deps(&["game_notifications"])
        .autoload(38);
}

fn can_judge(state: &State) -> bool {
    let is_chosen = state.options.display.lighting.is_some();
    !is_chosen && state.screen.focused && !state.loading.visible && state.room.as_ref().is_some_and(|room| room.is_ready())
}

impl Module<Client> for SlowLights {
    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if self.stage == Stage::Settled {
            return;
        }
        if !can_judge(ctx.state) {
            ctx.state.rests_lights = false;
            self.stage = Stage::Watching(Watch::default());
            return;
        }
        let (stage, verdict) = self.stage.next(dt);
        self.stage = stage;
        match verdict {
            Some(Verdict::TryWithout) => ctx.state.rests_lights = true,
            Some(Verdict::TurnOnAgain) => ctx.state.rests_lights = false,
            Some(Verdict::LeaveOff) => {
                ctx.state.rests_lights = false;
                ctx.state.options.display.lighting = Some(RoomLighting::Off);
                let text = texts::slow_lights(ctx.state.language_hotel());
                let notice = Notification::new(text, NotificationStyle::Info).display_ms(SHOWN_MS).link(LIGHT_SETTINGS_LINK);
                ctx.emit(Event::Notify(notice));
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdicts(with: f32, without: f32) -> Vec<Verdict> {
        let (mut stage, mut found) = (SlowLights::default().stage, Vec::new());
        for _ in 0..2000 {
            let dt = if matches!(stage, Stage::Trying { .. }) { without } else { with };
            let (next, verdict) = stage.next(dt);
            stage = next;
            found.extend(verdict);
        }
        found
    }

    #[test]
    fn a_fast_computer_keeps_its_lights() {
        assert!(verdicts(0.016, 0.016).is_empty() && verdicts(0.034, 0.016).is_empty());
    }

    #[test]
    fn lights_that_are_not_to_blame_come_back_and_are_not_judged_again() {
        assert_eq!(verdicts(0.08, 0.075), [Verdict::TryWithout, Verdict::TurnOnAgain]);
        assert_eq!(verdicts(0.08, 0.02), [Verdict::TryWithout, Verdict::LeaveOff]);
    }
}
