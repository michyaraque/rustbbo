use render::{Magnification, TexRect};

pub const ROOM_ZOOM_SCALES: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

pub const MAX_ROOM_LEVEL: i32 = ROOM_ZOOM_SCALES.len() as i32 - 1;

pub const NORMAL_ROOM_LEVEL: i32 = 1;

const DEFAULT_RESOLUTION: (i32, i32) = (1920, 1080);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start: f64,
    pub length: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub zoom: Magnification,
    pub native_zoom: Magnification,
    pub window: (u32, u32),
    pub room_zoom: u32,
    pub room_scale: f32,
    pub room_level: i32,
    pub mirrored: bool,
    pub white: TexRect,
    pub pan: [f32; 2],
    pub camera: [f32; 2],
    pub focused: bool,
    pub monitor: Option<(u32, u32)>,
    pub refresh_hz: Option<u32>,
    pub frame_rate: Option<u32>,
    pub most_fps: Option<u32>,
    pub mouse_hidden: bool,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            zoom: Magnification::default(),
            native_zoom: Magnification::default(),
            window: (0, 0),
            room_zoom: 1,
            room_scale: 1.0,
            room_level: NORMAL_ROOM_LEVEL,
            mirrored: false,
            white: TexRect::default(),
            pan: [0.0, 0.0],
            camera: [0.0, 0.0],
            focused: true,
            monitor: None,
            refresh_hz: None,
            frame_rate: None,
            most_fps: None,
            mouse_hidden: false,
        }
    }
}

impl Screen {
    pub fn resolution(&self) -> (i32, i32) {
        self.monitor.map_or(DEFAULT_RESOLUTION, |monitor| {
            let (width, height) = self.zoom.shrink(monitor);
            (width as i32, height as i32)
        })
    }

    pub fn set_room_level(&mut self, level: i32) {
        self.room_level = level.clamp(0, MAX_ROOM_LEVEL);
        self.set_room_scale(ROOM_ZOOM_SCALES[self.room_level as usize]);
    }

    pub fn set_room_scale(&mut self, scale: f32) {
        self.room_scale = scale;
        self.room_zoom = (scale as u32).max(1);
    }

    pub fn room_factor(&self) -> f32 {
        if self.mirrored { -self.room_scale } else { self.room_scale }
    }

    pub fn mirror(&mut self) {
        self.mirrored = !self.mirrored;
        self.pan = self.pan.map(|v| -v);
    }

    pub fn on_screen(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let ([cx, cy], factor) = (self.center().map(f64::from), f64::from(self.room_factor()));
        (cx + x * factor, cy + y * factor)
    }

    pub fn span_on_screen(&self, (from, to): (f64, f64)) -> Span {
        let factor = f64::from(self.room_factor());
        Span { start: (from * factor).min(to * factor), length: (to - from) * factor.abs() }
    }

    pub fn place_camera(&mut self, shake: [f32; 2]) {
        self.camera = [(self.pan[0] + shake[0]).round(), (self.pan[1] + shake[1]).round()];
    }

    pub fn scale_about_center(&mut self, scale: f32) {
        let factor = scale / self.room_scale;
        self.pan = self.pan.map(|v| v * factor);
        self.set_room_scale(scale);
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width as i32, self.height as i32)
    }

    pub fn extent(&self) -> [f32; 2] {
        [self.width as f32, self.height as f32]
    }

    pub fn center(&self) -> [f32; 2] {
        [((self.width / 2) as f32 + self.camera[0]).round(), ((self.height / 2) as f32 + self.camera[1]).round()]
    }

    pub fn unzoom(&self, x: f32, y: f32) -> (f32, f32) {
        let c = self.center();
        let z = self.room_factor();
        (c[0] + (x - c[0]) / z, c[1] + (y - c[1]) / z)
    }

    pub fn room_point(&self, x: f32, y: f32) -> (f64, f64) {
        let c = self.center();
        let z = self.room_factor();
        (((x - c[0]) / z) as f64, ((y - c[1]) / z) as f64)
    }

    pub fn logical(&self, physical: (f32, f32)) -> (f32, f32) {
        let z = self.zoom.factor();
        ((physical.0 / z).floor(), (physical.1 / z).floor())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_levels_follow_the_reference_scales() {
        let mut screen = Screen::default();
        for (level, zoom, scale) in [(0, 1, 0.5), (1, 1, 1.0), (2, 2, 2.0), (5, 16, 16.0), (9, 16, 16.0), (-3, 1, 0.5)] {
            screen.set_room_level(level);
            assert_eq!((screen.room_zoom, screen.room_scale), (zoom, scale), "level {level}");
        }
    }

    #[test]
    fn the_pointer_is_over_the_pixel_that_is_drawn_under_it() {
        let screen = Screen { zoom: Magnification::percent(150), monitor: Some((1920, 1080)), ..Screen::default() };
        assert_eq!([0.0, 1.0, 2.0, 3.0, 1919.0].map(|x| screen.logical((x, 0.0)).0), [0.0, 0.0, 1.0, 2.0, 1279.0]);
        assert_eq!(screen.resolution(), (1280, 720));
    }

    #[test]
    fn a_mirrored_room_turns_around_the_middle_of_the_screen() {
        let mut screen = Screen { width: 800, height: 600, pan: [30.0, -20.0], ..Screen::default() };
        screen.set_room_level(2);
        screen.place_camera([0.0, 0.0]);
        let (x, y) = screen.on_screen((50.0, 10.0));
        screen.mirror();
        screen.place_camera([0.0, 0.0]);
        assert_eq!(screen.on_screen((50.0, 10.0)), (800.0 - x, 600.0 - y));
        assert_eq!(screen.room_point(800.0 - x as f32, 600.0 - y as f32), (50.0, 10.0));
        assert_eq!(screen.span_on_screen((-90.0, 10.0)), Span { start: -20.0, length: 200.0 });
        screen.mirror();
        assert_eq!((screen.mirrored, screen.pan), (false, [30.0, -20.0]));
    }
}
