use glam::DVec3;
use plugins::api::{CameraHost, KeyboardHost, PointerHost, RoomShow, Zoom};
use plugins::keys::Modifier;
use plugins::objects::Tile;
use plugins::room::{Held, Target};
use proto::messages::SpecialRoomEffect;

use super::things::{held, target_of, tile_at, under};
use super::{Desk, Wish};
use crate::host::{Event, ROOM_ZOOM_SCALES, State};
use crate::modules::client_plugins::pointing::is_writing;
use crate::modules::client_plugins::theme::ThemeChange;
use crate::modules::game_room::click::Touched;
use crate::scene::camera_move::CameraMove;

fn pointer(state: &State) -> (f32, f32) {
    (state.ui.mouse.0 as f32, state.ui.mouse.1 as f32)
}

pub fn zoom_of(level: i32) -> Zoom {
    let last = Zoom::ALL.len() - 1;
    Zoom::ALL[usize::try_from(level).map_or(0, |level| level.min(last))]
}

pub fn level_of(zoom: Zoom) -> i32 {
    zoom as i32
}

fn effect_of(show: RoomShow) -> SpecialRoomEffect {
    match show {
        RoomShow::Spin => SpecialRoomEffect::Rotate,
        RoomShow::Disco => SpecialRoomEffect::Disco,
        _ => SpecialRoomEffect::Shake,
    }
}

pub fn show_of(effect: SpecialRoomEffect) -> Option<RoomShow> {
    RoomShow::ALL.iter().copied().find(|&show| effect_of(show) == effect)
}

impl PointerHost for Desk<'_, '_> {
    fn target(&mut self) -> Target {
        let (x, y) = pointer(self.ctx.state);
        target_of(self.ctx.state, under(self.ctx.state, x, y))
    }

    fn tile(&mut self) -> Option<Tile> {
        let (x, y) = pointer(self.ctx.state);
        tile_at(self.ctx.state, x, y)
    }

    fn held(&mut self) -> Held {
        held(self.ctx.state.modifiers)
    }

    fn click_tile(&mut self, tile: Tile) {
        let has_floor = self.ctx.state.room.as_ref().is_some_and(|view| view.room_tile_height(tile.x, tile.y).is_some());
        if has_floor {
            self.ctx.emit(Event::Touch(Touched::Tile(tile.x, tile.y)));
        }
    }
}

impl KeyboardHost for Desk<'_, '_> {
    fn is_held(&mut self, key: Modifier) -> bool {
        let modifiers = self.ctx.state.modifiers;
        match key {
            Modifier::Ctrl => modifiers.ctrl,
            Modifier::Alt => modifiers.alt,
            Modifier::Shift => modifiers.shift,
            _ => false,
        }
    }

    fn is_writing(&mut self) -> bool {
        is_writing(self.ctx.state)
    }
}

impl CameraHost for Desk<'_, '_> {
    fn zoom(&mut self) -> Zoom {
        zoom_of(self.ctx.state.screen.room_level)
    }

    fn set_zoom(&mut self, zoom: Zoom) {
        self.ctx.emit(Event::Zoom { level: level_of(zoom) });
    }

    fn set_zoom_percent(&mut self, percent: u32) {
        let (smallest, largest) = (ROOM_ZOOM_SCALES[0], ROOM_ZOOM_SCALES[ROOM_ZOOM_SCALES.len() - 1]);
        let scale = (percent as f32 / 100.0).clamp(smallest, largest);
        self.kept.decor.resize();
        self.ctx.emit(Event::MoveCamera(CameraMove::Scale(scale)));
    }

    fn move_by(&mut self, right: i32, down: i32) {
        self.ctx.emit(Event::MoveCamera(CameraMove::By { dx: right as f32, dy: down as f32 }));
    }

    fn look_at(&mut self, tile: Tile) {
        let height = self.ctx.state.room.as_ref().and_then(|view| view.room_tile_height(tile.x, tile.y)).unwrap_or(0.0);
        let at = DVec3::new(f64::from(tile.x), f64::from(tile.y), height);
        self.ctx.emit(Event::MoveCamera(CameraMove::To(at)));
    }

    fn reset(&mut self) {
        self.kept.decor.follow(None);
        self.ctx.emit(Event::MoveCamera(CameraMove::Reset));
    }

    fn follow(&mut self, index: i32) {
        self.kept.decor.follow(Some(index));
    }

    fn stop_following(&mut self) {
        self.kept.decor.follow(None);
    }

    fn mirror(&mut self) {
        self.kept.decor.turn(self.ctx.state.screen.mirrored);
        self.ctx.emit(Event::MirrorRoom);
    }

    fn is_mirrored(&mut self) -> bool {
        self.ctx.state.screen.mirrored
    }

    fn limit_fps(&mut self, fps: Option<u32>) {
        self.wishes.push(Wish::Theme(ThemeChange::LimitFps(fps)));
    }

    fn play(&mut self, show: RoomShow) {
        self.ctx.emit(Event::RoomEffect(effect_of(show)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_show_is_one_of_the_client() {
        for &show in RoomShow::ALL {
            assert_eq!(show_of(effect_of(show)), Some(show));
        }
        assert_eq!(show_of(SpecialRoomEffect::Flip), None);
    }

    #[test]
    fn every_zoom_is_a_level_of_the_client() {
        assert_eq!(Zoom::ALL.len(), ROOM_ZOOM_SCALES.len());
        for (&zoom, scale) in Zoom::ALL.iter().zip(ROOM_ZOOM_SCALES) {
            let wanted = match zoom {
                Zoom::Half => 0.5,
                Zoom::Normal => 1.0,
                Zoom::Double => 2.0,
                Zoom::Four => 4.0,
                Zoom::Eight => 8.0,
                _ => 16.0,
            };
            assert_eq!((scale, zoom_of(level_of(zoom))), (wanted, zoom));
        }
        assert_eq!((zoom_of(-1), zoom_of(99)), (Zoom::Half, Zoom::Sixteen));
    }
}
