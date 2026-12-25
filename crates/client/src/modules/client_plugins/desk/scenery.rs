use plugins::api::SceneryHost;
use plugins::color::Color;
use plugins::objects::Tile;
use plugins::room::{Direction, Ghost, GhostId, Guise, Paint, Things};

use super::Desk;
use crate::scene::dressing::{Light, Visibility};

impl SceneryHost for Desk<'_, '_> {
    fn paint(&mut self, things: &Things, paint: &Paint) {
        self.kept.decor.paint(things, *paint);
    }

    fn clean(&mut self, things: &Things) {
        self.kept.decor.clean(things);
    }

    fn clean_all(&mut self) {
        self.kept.decor.clean_all();
    }

    fn light(&mut self, color: Color, brightness: u8) {
        self.kept.decor.light(Some(Light { color: color.number(), brightness }));
    }

    fn usual_light(&mut self) {
        self.kept.decor.light(None);
    }

    fn background(&mut self, color: Color) {
        self.kept.decor.background(Some(color.number()));
    }

    fn usual_background(&mut self) {
        self.kept.decor.background(None);
    }

    fn hide_walls(&mut self) {
        self.kept.decor.walls(Visibility::Hidden);
    }

    fn show_walls(&mut self) {
        self.kept.decor.walls(Visibility::Shown);
    }

    fn hide_floor(&mut self) {
        self.kept.decor.ground(Visibility::Hidden);
    }

    fn show_floor(&mut self) {
        self.kept.decor.ground(Visibility::Shown);
    }

    fn show_ghost(&mut self, code: &str, tile: Tile, direction: Direction, state: i32) {
        self.kept.decor.place_ghost(Ghost::new(code, tile).direction(direction).state(state));
    }

    fn remove_ghosts(&mut self) {
        self.kept.decor.remove_ghosts();
    }

    fn pretend(&mut self, things: &Things, guise: Guise) {
        self.kept.decor.pretend(things, guise);
    }

    fn place_ghost(&mut self, ghost: &Ghost) -> GhostId {
        GhostId(self.kept.decor.place_ghost(ghost.clone()))
    }

    fn change_ghost(&mut self, id: GhostId, ghost: &Ghost) {
        self.kept.decor.change_ghost(id.0, ghost.clone());
    }

    fn remove_ghost(&mut self, id: GhostId) {
        self.kept.decor.remove_ghost(id.0);
    }
}
