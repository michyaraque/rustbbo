use glam::DVec3;
use render::Quad;
use snowwar::{HALF_TILE_WIDTH, Location, ObjectView, TILE_WIDTH};

use super::REFERENCE_FRAME_MS;
use crate::host::{Frame, State};

const SNOWBALL: &str = "snowball_small_png";
const SHADOW: &str = "snowball_small_shadow_png";
const SPLASHES: [&str; 3] = ["snowball_splash_1", "snowball_splash_2", "snowball_splash_3"];
const HEIGHT_OFFSET: f64 = 16.0;
const SHADOW_ALPHA: f64 = 100.0;
const SHADOW_FADE: f64 = 10.0;
const SHADOW_DEPTH: f64 = 1.0;
const WHITE: u32 = 0xFFFFFF;

fn room_location(location: Location) -> DVec3 {
    let tile = TILE_WIDTH as f64;
    DVec3::new(location.x as f64 / tile, location.y as f64 / tile, location.z as f64 / HALF_TILE_WIDTH as f64)
}

fn sprite(state: &mut State, asset: &'static str, at: [f32; 2]) -> Option<Quad> {
    if let Some(image) = state.assets.peek_image(asset) {
        return Some(Quad::sprite(image, at[0], at[1], false));
    }
    let boot = state.boot.as_ref()?;
    state.assets.request_image(asset, || boot.content.ui.url(asset));
    None
}

fn shadow_offset(height: f64) -> (f64, u8) {
    let offset = height * HEIGHT_OFFSET;
    (offset, (SHADOW_ALPHA - offset / SHADOW_FADE).max(0.0) as u8)
}

pub fn draw_snowballs(state: &mut State, frame: &mut Frame) {
    let probe = [0.0; 2];
    let (Some(ball), Some(shadow)) = (sprite(state, SNOWBALL, probe), sprite(state, SHADOW, probe)) else { return };
    let (Some(view), Some(playing)) = (&state.room, &state.snow_war.playing) else { return };
    let center = state.screen.center();
    for object in playing.game.stage().objects() {
        let ObjectView::Snowball(snowball) = object else { continue };
        let location = room_location(snowball.location);
        let Some((x, y, depth)) = view.screen(location) else { continue };
        let (x, y) = (x as f32 + center[0], y as f32 + center[1]);
        let (offset, alpha) = shadow_offset(location.z);
        frame.painter.push(depth, ball.translated(x, y));
        frame.painter.push(depth + SHADOW_DEPTH, shadow.translated(x, (y + offset as f32).round()).tint(WHITE, alpha));
    }
}

#[derive(Debug, Clone, Copy)]
struct Splash {
    location: DVec3,
    since_ms: f64,
}

#[derive(Default)]
pub struct Splashes {
    shown: Vec<Splash>,
}

fn splash_picture(elapsed_ms: f64) -> Option<&'static str> {
    let updates = (elapsed_ms / REFERENCE_FRAME_MS) as usize;
    SPLASHES.get(updates + 1).copied()
}

impl Splashes {
    pub fn add(&mut self, at: Location, now_ms: f64) {
        self.shown.push(Splash { location: room_location(at), since_ms: now_ms });
    }

    pub fn draw(&mut self, state: &mut State, now_ms: f64, frame: &mut Frame) {
        self.shown.retain(|splash| splash_picture(now_ms - splash.since_ms).is_some());
        let center = state.screen.center();
        for splash in &self.shown {
            let place = state.room.as_ref().and_then(|view| view.screen(splash.location));
            let (Some((x, y, depth)), Some(picture)) = (place, splash_picture(now_ms - splash.since_ms)) else { continue };
            if let Some(quad) = sprite(state, picture, [x as f32 + center[0], y as f32 + center[1]]) {
                frame.painter.push(depth, quad);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_stays_on_the_floor_and_fades_with_height() {
        assert_eq!(shadow_offset(0.0), (0.0, 100));
        assert_eq!(shadow_offset(5.0), (80.0, 92));
    }

    #[test]
    fn splashes_skip_their_first_picture_like_the_reference() {
        assert_eq!(splash_picture(0.0), Some("snowball_splash_2"));
        assert_eq!(splash_picture(17.0), Some("snowball_splash_3"));
        assert_eq!(splash_picture(34.0), None);
    }
}
