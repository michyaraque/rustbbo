mod texts;

use std::io;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use framework::{Manifest, Module, ModuleDef};
use jiff::ZonedDateTime;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::imaging::picture_file;
use crate::modules::game_avatar::render::{over_tint, tint_matrix};
use crate::scene::screenshot::{Cast, Negative, Options};
use crate::session::notification::{Notification, NotificationStyle};
use crate::wired::effects::{EffectTarget, sprite_filter};

const BODY_LIBRARY: &str = "hh_human_body";
const SHADOWS: [&str; 2] = ["h_std_sd_1_0_0", "sh_std_sd_1_0_0"];
const BEFORE_THE_ROOM: i32 = -2;

#[derive(Default)]
pub struct ChatScreenshot {
    asked: Option<Options>,
    saving: Vec<Receiver<io::Result<String>>>,
}

impl ModuleDef<Client> for ChatScreenshot {
    const MANIFEST: Manifest = Manifest::new("game_chat_screenshot")
        .describe("Pictures of the whole room saved from the chat")
        .autoload(49)
        .layer(BEFORE_THE_ROOM);
}

fn file_name(taken: &ZonedDateTime) -> String {
    format!("Habbo {}.{:03}.png", taken.strftime("%Y-%m-%d %H-%M-%S"), taken.millisecond())
}

fn unlit(state: &State, target: Target) -> Option<render::Filter> {
    let (affected, tint) = match target {
        Target::Furni(id) => (EffectTarget::Floor(id), None),
        Target::WallItem(id) => (EffectTarget::Wall(id), None),
        Target::Unit(index) => (EffectTarget::Unit(index), state.units.get(index).and_then(|unit| unit.look.composed.tint)),
    };
    let wired = state.wired_effects.look(affected).and_then(|look| sprite_filter(None, &look.highlight));
    match tint {
        Some(tint) => Some(over_tint(wired, tint_matrix(tint))),
        None => wired,
    }
}

fn cast(state: &State) -> Cast {
    let body = state.assets.peek(BODY_LIBRARY);
    let (chooser, holders, filters) = (&state.chooser, &state.holder_highlights, &state.furni_filters);
    let lit = chooser
        .hovered
        .into_iter()
        .chain(chooser.chosen)
        .chain(holders.floor.iter().chain(filters.floor.keys()).map(|&id| Target::Furni(id)))
        .chain(holders.wall.iter().chain(filters.wall.keys()).map(|&id| Target::WallItem(id)))
        .chain(holders.users.iter().map(|&index| Target::Unit(index)));
    Cast {
        avatars: state.units.map.iter().filter(|(_, unit)| unit.pet.is_none()).map(|(&index, _)| index).collect(),
        me: super::own_unit(state),
        shadows: SHADOWS.map(|name| body.and_then(|library| library.sprite(name)).map(|(tex, _)| tex)),
        unlit: lit.map(|target| (target, unlit(state, target))).collect(),
    }
}

fn save(negative: Negative) -> Receiver<io::Result<String>> {
    let name = file_name(&ZonedDateTime::now());
    let (sender, saved) = channel();
    platform::task::spawn("screenshot", move || async move {
        let _ = sender.send(picture_file::save(&name, &negative.develop()));
    });
    saved
}

fn tell(ctx: &mut Ctx, text: &'static str) {
    ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info)));
}

impl Module<Client> for ChatScreenshot {
    fn event(&mut self, _ctx: &mut Ctx, event: &Event) {
        match event {
            Event::TakeScreenshot(options) => self.asked = Some(*options),
            Event::RoomLeft => self.asked = None,
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        match ctx.state.capture.screenshots.take() {
            Some(Ok(negative)) => self.saving.push(save(negative)),
            Some(Err(refusal)) => {
                let texts = texts::for_hotel(ctx.state.net.hotel.as_deref());
                tell(ctx, texts.refusal(refusal));
            }
            None => {}
        }
        self.saving.retain(|saving| {
            let saved = match saving.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err(io::ErrorKind::Interrupted.into()),
                Ok(saved) => saved,
            };
            let texts = texts::for_hotel(ctx.state.net.hotel.as_deref());
            match saved {
                Ok(path) => {
                    log::info!("screenshot saved to {path}");
                    tell(ctx, texts.saved);
                }
                Err(e) => {
                    log::warn!("screenshot not saved: {e}");
                    tell(ctx, texts.not_saved);
                }
            }
            false
        });
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(options) = self.asked.take() else { return };
        if ctx.state.room.is_none() {
            return;
        }
        frame.painter.record_owners();
        let cast = cast(ctx.state);
        ctx.state.capture.screenshots.aim(options, cast);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_only_named_by_their_date() {
        let taken: ZonedDateTime = "2026-03-04T05:06:07.089[UTC]".parse().unwrap();
        assert_eq!(file_name(&taken), "Habbo 2026-03-04 05-06-07.089.png");
    }
}
