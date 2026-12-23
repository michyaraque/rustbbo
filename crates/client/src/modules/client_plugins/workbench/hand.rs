//! What the author asks to be done with the mouse of the player, who is not touching it.

use crate::engine::pick::Target;
use crate::host::{Ctx, Event, State};
use crate::modules::game_room::click::Touched;

/// What the player does with something of the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// Only shows its information.
    Select,
    Click,
}

/// Somebody or something of the room by its name, in capitals or not. Among several furni, the last one that came.
fn named(state: &State, name: &str) -> Option<Target> {
    let units = state.units.map.iter().filter(|(_, unit)| unit.info.name.eq_ignore_ascii_case(name));
    let furni = state.furni.floor.iter().filter(|(_, furni)| furni.class.eq_ignore_ascii_case(name));
    let unit = units.map(|(&index, _)| Target::Unit(index)).next();
    unit.or_else(|| furni.map(|(&id, _)| id).max().map(Target::Furni))
}

/// # Errors
/// What to do first, when there is nothing with that name.
pub fn move_to(ctx: &mut Ctx, gesture: Gesture, name: &str) -> Result<(), String> {
    let name = name.trim();
    let target = named(ctx.state, name);
    let target =
        target.ok_or_else(|| format!("{name} is not in the room: write `enter {name}` first, or `furni {name}` when it is a furni"))?;
    match gesture {
        Gesture::Click => ctx.emit(Event::Touch(Touched::Object(target))),
        Gesture::Select => select(ctx, target),
    }
    Ok(())
}

pub fn select(ctx: &mut Ctx, target: Target) {
    ctx.state.selected = Some(target);
    ctx.emit(Event::Selected(Some(target)));
}
