use std::collections::VecDeque;

const GAP: f64 = 10.0;
const MEMORY_MS: f64 = 3000.0;
const SINK_PER_SECOND: f64 = 1.5;
const MAX_FRAME_MS: f64 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub fn right(self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    fn overlap(self, other: Self) -> f64 {
        let w = self.right().min(other.right()) - self.x.max(other.x);
        let h = self.bottom().min(other.bottom()) - self.y.max(other.y);
        w.max(0.0) * h.max(0.0)
    }

    pub fn touches(self, other: Self) -> bool {
        self.overlap(other) > 0.0
    }
}

pub fn place(tip: [f64; 2], (w, h): (f64, f64), speaker: Area, screen: Area, taken: &[Area]) -> Area {
    let spots = [
        (tip[0] - w / 2.0, tip[1] - h - GAP),
        (tip[0] - w / 2.0, speaker.bottom() + GAP),
        (speaker.x - w - GAP, tip[1] - h - GAP),
        (speaker.right() + GAP, tip[1] - h - GAP),
    ];
    let mut best: Option<(Area, f64)> = None;
    for (x, y) in spots {
        let x = x.min(screen.right() - w).max(screen.x);
        let y = y.min(screen.bottom() - h).max(screen.y);
        let area = Area { x, y, w, h };
        let hidden = area.overlap(speaker) + taken.iter().map(|&t| area.overlap(t)).sum::<f64>();
        if best.is_none_or(|(_, least)| hidden < least) {
            best = Some((area, hidden));
        }
        if hidden == 0.0 {
            break;
        }
    }
    best.map_or(Area { x: screen.x, y: screen.y, w, h }, |(area, _)| area)
}

#[derive(Debug, Default)]
pub struct Height {
    seen: VecDeque<(f64, f64)>,
    held: Option<f64>,
}

impl Height {
    pub fn settle(&mut self, top: f64, now_ms: f64, dt_ms: f64) -> f64 {
        while self.seen.front().is_some_and(|&(at, _)| now_ms - at >= MEMORY_MS) {
            self.seen.pop_front();
        }
        while self.seen.back().is_some_and(|&(_, seen)| seen >= top) {
            self.seen.pop_back();
        }
        self.seen.push_back((now_ms, top));
        let highest = self.seen.front().map_or(top, |&(_, seen)| seen);
        let sink = SINK_PER_SECOND * dt_ms.min(MAX_FRAME_MS) / 1000.0;
        let held = self.held.map_or(highest, |held| highest.min(held + sink));
        self.held = Some(held);
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { x: 12.0, y: 12.0, w: 976.0, h: 676.0 };

    #[test]
    fn a_speech_stands_above_its_speaker_and_moves_aside_for_others() {
        let speaker = Area { x: 480.0, y: 300.0, w: 40.0, h: 100.0 };
        let first = place([500.0, 300.0], (400.0, 120.0), speaker, SCREEN, &[]);
        assert_eq!((first.x, first.y), (300.0, 170.0));
        let second = place([500.0, 300.0], (400.0, 120.0), speaker, SCREEN, &[first]);
        assert_eq!((second.x, second.y), (300.0, 410.0));
        let near_top = place([500.0, 40.0], (400.0, 120.0), Area { y: 40.0, ..speaker }, SCREEN, &[]);
        assert_eq!((near_top.x, near_top.y), (300.0, 150.0));
    }

    #[test]
    fn a_jump_raises_the_speech_at_once_and_lets_it_sink_slowly() {
        let mut height = Height::default();
        assert_eq!(height.settle(-1.0, 0.0, 16.0), -1.0);
        assert_eq!(height.settle(-2.0, 16.0, 16.0), -2.0);
        assert_eq!(height.settle(-1.0, 1000.0, 50.0), -2.0);
        assert!((height.settle(-1.0, 3100.0, 50.0) + 1.925).abs() < 1e-9);
    }
}
