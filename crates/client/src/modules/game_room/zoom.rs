use crate::host::ROOM_ZOOM_SCALES;

const EPSILON: f32 = 0.001;
const REFERENCE_FRAME_MS: f32 = 1000.0 / 60.0;
const MAX_FRAME_MS: f32 = 50.0;
const STEP_PER_FRAME: f32 = 0.14;
const SNAP: f32 = 0.01;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ZoomAnimation {
    target: Option<f32>,
    pivot: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomStep {
    pub scale: f32,
    pub pivot: Option<[f32; 2]>,
}

impl ZoomAnimation {
    pub fn animate(&mut self, scale: f32, pivot: Option<[f32; 2]>) {
        self.target = Some(clamp(scale));
        self.pivot = pivot;
    }

    pub fn stop(&mut self) {
        self.target = None;
        self.pivot = None;
    }

    pub fn controllable(&self, current: f32) -> f32 {
        self.target.unwrap_or(current)
    }

    pub fn zoom_by(&mut self, current: f32, direction: i32, pivot: Option<[f32; 2]>) -> bool {
        let from = nearest(self.controllable(current));
        let to = next(from, direction);
        if direction == 0 || (to - from).abs() <= EPSILON {
            return false;
        }
        self.animate(to, pivot);
        true
    }

    pub fn update(&mut self, current: f32, dt_ms: f32) -> Option<ZoomStep> {
        let target = self.target?;
        let (from, to) = (current.log2(), target.log2());
        let remaining = to - from;
        let pivot = self.pivot;
        if remaining.abs() <= SNAP {
            self.stop();
            return Some(ZoomStep { scale: target, pivot });
        }
        let frame = if dt_ms > 0.0 { dt_ms.min(MAX_FRAME_MS) } else { REFERENCE_FRAME_MS };
        let step = remaining.abs().min(STEP_PER_FRAME * frame / REFERENCE_FRAME_MS);
        let level = from + remaining.signum() * step.min(remaining.abs());
        Some(ZoomStep { scale: level.exp2(), pivot })
    }
}

pub fn clamp(scale: f32) -> f32 {
    scale.clamp(ROOM_ZOOM_SCALES[0], ROOM_ZOOM_SCALES[ROOM_ZOOM_SCALES.len() - 1])
}

pub fn nearest(scale: f32) -> f32 {
    let mut best = ROOM_ZOOM_SCALES[0];
    for s in ROOM_ZOOM_SCALES {
        if (scale - s).abs() < (scale - best).abs() {
            best = s;
        }
    }
    best
}

pub fn next(scale: f32, direction: i32) -> f32 {
    let (first, last) = (ROOM_ZOOM_SCALES[0], ROOM_ZOOM_SCALES[ROOM_ZOOM_SCALES.len() - 1]);
    match direction.signum() {
        1 if scale >= last - EPSILON => scale,
        1 => ROOM_ZOOM_SCALES.into_iter().find(|&s| s > scale + EPSILON).unwrap_or(last),
        -1 if scale <= first + EPSILON => scale,
        -1 => ROOM_ZOOM_SCALES.into_iter().rev().find(|&s| s < scale - EPSILON).unwrap_or(first),
        _ => scale,
    }
}

pub fn level(scale: f32) -> i32 {
    let s = if scale.is_nan() || scale <= 0.0 { 1.0 } else { scale };
    s.log2().round() as i32 + 1
}

pub fn scale_of_level(level: i32) -> f32 {
    2f32.powi(level - 1)
}

pub fn pan_shift(center: [f32; 2], pivot: [f32; 2], from: f32, to: f32) -> [f32; 2] {
    let k = 1.0 - to / from;
    [(pivot[0] - center[0]) * k, (pivot[1] - center[1]) * k]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_walks_the_reference_scales() {
        assert_eq!(next(1.0, 1), 2.0);
        assert_eq!(next(1.0, -1), 0.5);
        assert_eq!(next(0.5, -1), 0.5);
        assert_eq!(next(16.0, 1), 16.0);
        assert_eq!(next(1.4, 1), 2.0);
        assert_eq!(nearest(1.4), 1.0);
        assert_eq!(nearest(0.7), 0.5);
    }

    #[test]
    fn levels_match_the_room_tools_text() {
        assert_eq!((level(0.5), level(1.0), level(16.0)), (0, 1, 5));
        assert_eq!((scale_of_level(0), scale_of_level(1), scale_of_level(3)), (0.5, 1.0, 4.0));
    }

    #[test]
    fn animation_moves_in_log_steps_and_snaps_to_the_target() {
        let mut z = ZoomAnimation::default();
        assert!(z.zoom_by(1.0, 1, Some([10.0, 20.0])));
        let first = z.update(1.0, REFERENCE_FRAME_MS).unwrap();
        assert!((first.scale - 0.14f32.exp2()).abs() < 1e-5);
        assert_eq!(first.pivot, Some([10.0, 20.0]));
        let mut scale = first.scale;
        let mut frames = 1;
        while let Some(step) = z.update(scale, REFERENCE_FRAME_MS) {
            scale = step.scale;
            frames += 1;
        }
        assert_eq!(scale, 2.0);
        assert_eq!(frames, 9);
        assert_eq!(z.update(scale, REFERENCE_FRAME_MS), None);
    }

    #[test]
    fn long_frames_are_capped_and_retargeting_uses_the_pending_target() {
        let mut z = ZoomAnimation::default();
        z.zoom_by(1.0, 1, None);
        assert!(z.zoom_by(1.0, 1, None));
        assert_eq!(z.controllable(1.0), 4.0);
        let step = z.update(1.0, 1000.0).unwrap();
        assert!((step.scale - (0.14 * MAX_FRAME_MS / REFERENCE_FRAME_MS).exp2()).abs() < 1e-4);
        assert!(!ZoomAnimation::default().zoom_by(16.0, 1, None));
    }

    #[test]
    fn pan_keeps_the_point_under_the_pivot() {
        let (center, pivot) = ([100.0, 100.0], [160.0, 40.0]);
        let room = [(pivot[0] - center[0]) / 1.0, (pivot[1] - center[1]) / 1.0];
        let shift = pan_shift(center, pivot, 1.0, 2.0);
        let moved = [center[0] + shift[0], center[1] + shift[1]];
        assert_eq!([moved[0] + room[0] * 2.0, moved[1] + room[1] * 2.0], pivot);
    }
}
