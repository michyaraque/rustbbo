use super::anchor::ObjectRect;
use crate::host::State;

pub type Place = (ObjectRect, (f64, f64));

struct Extent {
    top: f64,
    height: f64,
}

fn on_screen(state: &State, (x, y): (f64, f64), extent: Extent) -> Place {
    let center = state.screen.center();
    let zoom = f64::from(state.screen.room_scale);
    let location = (f64::from(center[0]) + x * zoom, f64::from(center[1]) + y * zoom);
    (ObjectRect { top: location.1 + extent.top * zoom, height: extent.height * zoom }, location)
}

pub fn unit(state: &State, index: i32) -> Option<Place> {
    let unit = state.units.get(index)?;
    let (x, y, _) = state.room.as_ref()?.screen(unit.motion.position())?;
    let bounds = unit.bounds?;
    Some(on_screen(state, (x, y), Extent { top: f64::from(bounds.top), height: f64::from(bounds.height()) }))
}

pub fn floor_furni(state: &State, id: i32) -> Option<Place> {
    let furni = state.furni.floor.get(&id)?;
    let (x, y, _) = state.room.as_ref()?.screen(furni.motion.position())?;
    let layers = furni.visual.layers();
    let top = layers.iter().map(|layer| layer.y).min()?;
    let bottom = layers.iter().map(|layer| layer.y + i32::from(layer.frame.h)).max()?;
    Some(on_screen(state, (x, y), Extent { top: f64::from(top), height: f64::from(bottom - top) }))
}
