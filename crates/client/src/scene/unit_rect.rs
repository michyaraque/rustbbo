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
    let zoom = f64::from(state.screen.room_scale);
    let [center_x, center_y] = state.screen.center().map(f64::from);
    let (left, top, width) = unit.bounds.map_or((0, 0, 0), |bounds| (bounds.left, bounds.top, bounds.right - bounds.left));
    Some(UnitRect {
        left: center_x + (x + f64::from(left)) * zoom,
        top: center_y + (y + f64::from(top)) * zoom,
        width: f64::from(width) * zoom,
    })
}
