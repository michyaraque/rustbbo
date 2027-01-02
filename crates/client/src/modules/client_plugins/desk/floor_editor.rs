use plugins::api::{FloorEditorHost, FloorPlan};
use plugins::events::{FloorChange, FloorPlanChange};
use plugins::objects::Tile;
use plugins::room::Direction;

use super::Desk;
use crate::host::Event;
use crate::modules::game_floor_plan::draft::{Draft, Drawing, Origin};

fn plan_of(drawing: &Drawing) -> FloorPlan {
    FloorPlan {
        rows: drawing.rows.clone(),
        door: drawing.entry.map(|(x, y)| Tile { x, y }),
        door_direction: Direction::of_degrees(drawing.entry_dir * 45),
    }
}

fn drawing_of(plan: &FloorPlan) -> Drawing {
    Drawing {
        rows: plan.rows.clone(),
        entry: plan.door.map(|tile| (tile.x, tile.y)),
        entry_dir: Direction::ALL.iter().position(|&direction| direction == plan.door_direction).unwrap_or(0) as i32,
    }
}

pub fn floor_change_of(draft: &Draft) -> FloorPlanChange {
    let why = match draft.origin {
        Origin::Room => FloorChange::Loaded,
        Origin::Player => FloorChange::Drawn,
        Origin::Plugin => FloorChange::ByPlugin,
    };
    FloorPlanChange { plan: plan_of(&draft.drawing), why }
}

impl FloorEditorHost for Desk<'_, '_> {
    fn plan(&mut self) -> Option<FloorPlan> {
        self.ctx.state.floor_draft.as_ref().map(|draft| plan_of(&draft.drawing))
    }

    fn set_plan(&mut self, plan: &FloorPlan) {
        self.kept.has_drawn_the_floor = true;
        if self.ctx.state.floor_draft.is_some() {
            self.ctx.emit(Event::DrawFloor(Box::new(drawing_of(plan))));
        }
    }

    fn can_save(&mut self) -> bool {
        self.ctx.state.floor_draft.as_ref().is_some_and(|draft| draft.may_save)
    }

    fn save(&mut self) {
        let is_seen = !self.kept.has_drawn_the_floor;
        if std::mem::take(&mut self.kept.is_clicked) && is_seen && self.can_save() {
            self.ctx.emit(Event::SaveFloor);
        } else {
            self.record_blocked("the player has to save the floor with a click");
        }
    }

    fn taken(&mut self) -> Vec<Tile> {
        let draft = self.ctx.state.floor_draft.as_ref();
        draft.map(|draft| draft.taken.iter().map(|&tile| tile.into()).collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game_floor_plan::colors::{HeightColors, LEVELS};

    #[test]
    fn the_colours_of_the_heights_are_those_of_the_editor() {
        let colors = HeightColors::default();
        for height in 0..LEVELS as u8 + 3 {
            let of = |is_taken| colors.tile_tint(height.into(), is_taken);
            let told = [FloorPlan::color(height), FloorPlan::color_when_taken(height)].map(plugins::color::Color::number);
            assert_eq!(told, [of(false), of(true)], "{height}");
        }
    }

    #[test]
    fn a_plan_is_the_same_after_going_to_the_plugin_and_back() {
        let drawing = Drawing { rows: vec![vec![None, Some(0)], vec![Some(32), None]], entry: Some((1, 0)), entry_dir: 6 };
        assert_eq!(drawing_of(&plan_of(&drawing)), drawing);
    }
}
