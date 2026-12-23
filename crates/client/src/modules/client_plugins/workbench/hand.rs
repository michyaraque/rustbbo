use crate::engine::pick::Target;
use crate::host::{Ctx, Event, State};
use crate::modules::game_room::click::Touched;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Select,
    Click,
}

fn named(state: &State, name: &str) -> Option<Target> {
    let units = state.units.map.iter().filter(|(_, unit)| unit.info.name.eq_ignore_ascii_case(name));
    let furni = state.furni.floor.iter().filter(|(_, furni)| furni.class.eq_ignore_ascii_case(name));
    let unit = units.map(|(&index, _)| Target::Unit(index)).next();
    unit.or_else(|| furni.map(|(&id, _)| id).max().map(Target::Furni))
}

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
