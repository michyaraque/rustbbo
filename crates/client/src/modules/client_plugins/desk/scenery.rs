use plugins::api::SceneryHost;
use plugins::color::Color;
use plugins::objects::Tile;
use plugins::room::{Direction, Ghost, Guise, Paint, Things};

use super::Desk;
use super::things::degrees;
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
        self.show_ghost_with_handle(code, tile, direction, state, None);
    }

    fn show_ghost_at_height(&mut self, code: &str, tile: Tile, direction: Direction, state: i32, height: f32) {
        self.show_ghost_with_handle(code, tile, direction, state, Some(height));
    }

    fn show_ghost_with_handle(&mut self, code: &str, tile: Tile, direction: Direction, state: i32, height: Option<f32>) -> Option<Ghost> {
        self.kept.decor.show_ghost(code, (tile.x, tile.y), degrees(direction), state, height)
    }

    fn remove_ghosts(&mut self) {
        self.kept.decor.remove_ghosts();
    }

    fn pretend(&mut self, things: &Things, guise: Guise) {
        self.kept.decor.pretend(things, guise);
    }
}
