use ui::animation::{Glide, Pace};

use crate::scene::preview::{Lens, avatar_offset};

const FAR: f64 = 0.0;
const CLOSE: f64 = 1.0;
const CLOSE_FROM: f64 = 0.5;
const CLOSE_SCALE: i32 = 2;
const CLOSE_DROP: f64 = 41.0;
const ZOOM_PACE: Pace = Pace { slowest: 0.12, frames: 9.0 };

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zoom {
    progress: Glide,
    updated_ms: f64,
}

impl Default for Zoom {
    fn default() -> Self {
        Self { progress: Glide::resting_at(CLOSE, ZOOM_PACE), updated_ms: 0.0 }
    }
}

impl Zoom {
    pub fn toggle(&mut self) {
        self.progress.aim(if self.progress.target() == CLOSE { FAR } else { CLOSE });
    }

    pub fn update(&mut self, now_ms: f64) {
        self.progress.advance(now_ms - self.updated_ms);
        self.updated_ms = now_ms;
    }

    pub fn view(&self) -> (i32, i32) {
        let progress = self.progress.value();
        let scale = if progress < CLOSE_FROM { 1 } else { CLOSE_SCALE };
        (scale, (CLOSE_DROP * progress).round() as i32)
    }

    pub fn lens(&self, (width, height): (i32, i32), subject: [i32; 4]) -> Lens {
        let (scale, drop) = self.view();
        let (x, y) = avatar_offset((width, height), subject);
        let grown = |side: i32| side * (scale - 1) / 2;
        let origin = (((width >> 1) + x) * scale - grown(width), ((height >> 1) + y) * scale - grown(height) - drop);
        Lens { origin, scale }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Framing(Option<[i32; 4]>);

impl Framing {
    pub fn follow(&mut self, canvas: (i32, i32), seen: [i32; 4]) -> [i32; 4] {
        let framed = match self.0 {
            None => seen,
            Some(framed) => {
                let size = |b: [i32; 4]| (b[2] - b[0], b[3] - b[1]);
                let union = [framed[0].min(seen[0]), framed[1].min(seen[1]), framed[2].max(seen[2]), framed[3].max(seen[3])];
                let ((width, height), (all_width, all_height)) = (size(framed), size(union));
                let outgrown = all_width - width > (canvas.0 - width) >> 1 || all_height - height > (canvas.1 - height) >> 1;
                if outgrown || width < 1 || height < 1 { union } else { framed }
            }
        };
        self.0 = Some(framed);
        framed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: (i32, i32) = (360, 348);
    const AVATAR: [i32; 4] = [-45, -110, 45, 20];

    #[test]
    fn the_zoom_starts_close_and_only_uses_whole_scales() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.view(), (2, 41));
        zoom.toggle();
        let views: Vec<_> = (1..=20)
            .map(|frame| {
                zoom.update(f64::from(frame) * 17.0);
                zoom.view()
            })
            .collect();
        assert!(views.windows(2).all(|pair| pair[1].0 <= pair[0].0 && pair[1].1 <= pair[0].1));
        assert_eq!(views.last(), Some(&(1, 0)));
    }

    #[test]
    fn a_close_view_grows_from_the_centre_of_the_canvas() {
        let mut far = Zoom::default();
        far.toggle();
        far.update(100.0);
        far.update(400.0);
        assert_eq!(far.lens(CANVAS, AVATAR), Lens { origin: (180, 234), scale: 1 });
        assert_eq!(Zoom::default().lens(CANVAS, AVATAR), Lens { origin: (180, 253), scale: 2 });
    }

    #[test]
    fn the_camera_stays_until_the_avatar_outgrows_the_picture() {
        let mut framing = Framing::default();
        assert_eq!(framing.follow(CANVAS, AVATAR), AVATAR);
        assert_eq!(framing.follow(CANVAS, [-95, -110, -5, 20]), AVATAR);
        assert_eq!(framing.follow(CANVAS, [-245, -110, -155, 20]), [-245, -110, 45, 20]);
    }
}
