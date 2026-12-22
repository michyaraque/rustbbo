use proto::messages::UnitKind;

use crate::host::State;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitRect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
}

pub fn user_rect(state: &State, user_id: i32) -> Option<UnitRect> {
    let view = state.room.as_ref()?;
    let unit = state.units.map.values().find(|unit| unit.info.web_id == user_id && unit.info.kind == UnitKind::User)?;
    let (x, y, _) = view.screen(unit.motion.position())?;
    let screen = &state.screen;
    let (x, y) = screen.on_screen((x, y));
    let [left, top, right, bottom] = unit.bounds.map_or([0.0; 4], |b| [b.left, b.top, b.right, b.bottom].map(f64::from));
    let across = screen.span_on_screen((left, right));
    Some(UnitRect { left: x + across.start, top: y + screen.span_on_screen((top, bottom)).start, width: across.length })
}
