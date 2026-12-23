use super::anchor::ObjectRect;
use crate::host::State;

pub type Place = (ObjectRect, (f64, f64));

pub fn on_screen(state: &State, at: (f64, f64), (top, bottom): (f64, f64)) -> Place {
    let location = state.screen.on_screen(at);
    let span = state.screen.span_on_screen((top, bottom));
    (ObjectRect { top: location.1 + span.start, height: span.length }, location)
}

pub fn unit(state: &State, index: i32) -> Option<Place> {
    let unit = state.units.get(index)?;
    let (x, y, _) = state.room.as_ref()?.screen(unit.motion.position())?;
    let bounds = unit.bounds?;
    Some(on_screen(state, (x, y), (f64::from(bounds.top), f64::from(bounds.bottom))))
}

pub fn wall_furni(state: &State, id: i32) -> Option<Place> {
    let anchor = state.furni.wall.get(&id)?.anchor?;
    Some(on_screen(state, (anchor.x, anchor.y), (f64::from(anchor.top), f64::from(anchor.bottom))))
}

pub fn floor_furni(state: &State, id: i32) -> Option<Place> {
    let furni = state.furni.floor.get(&id)?;
    let (x, y, _) = state.room.as_ref()?.screen(furni.motion.position())?;
    let layers = furni.visual.layers();
    let top = layers.iter().map(|layer| layer.y).min()?;
    let bottom = layers.iter().map(|layer| layer.y + i32::from(layer.frame.h)).max()?;
    Some(on_screen(state, (x, y), (f64::from(top), f64::from(bottom))))
}
