use ui::animation::{AnimatedColor, AnimatedScalar, Dynamics};
use ui::layout::Node;

const ACCELERATION: f64 = 1e-5;
const DYNAMICS: Dynamics = Dynamics { acceleration: ACCELERATION, max_speed: 0.003, settle_epsilon: 1e-4, deceleration: ACCELERATION };
const COLOR_MS: f64 = 300.0;
const INCOMPLETE: u32 = 0xEB_A6_0C;
const COMPLETE: u32 = 0x71_AF_24;
const PROGRESS: &str = "progress";
const FILL: &str = "loading_bar";
const SHAPE: &str = "shape";
const SHAPE_OVERLAP: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Animated,
    Snapped,
}

#[derive(Debug, Clone)]
struct Ratio {
    value: AnimatedScalar,
    max_width: i32,
}

impl Ratio {
    fn new(container: &Node) -> Self {
        Self { value: AnimatedScalar::new(DYNAMICS), max_width: container.rect.w }
    }

    fn set(&mut self, ratio: f64, motion: Motion, now: f64) {
        let ratio = ratio.clamp(0.0, 1.0);
        match motion {
            Motion::Animated => self.value.set_target(ratio, now),
            Motion::Snapped => self.value.snap_to(ratio, now),
        }
    }

    fn width(&self) -> i32 {
        ((f64::from(self.max_width) * self.value.value()).round() as i32).clamp(0, self.max_width)
    }

    fn render<'a>(&self, container: &'a mut Node) -> Option<&'a mut Node> {
        let progress = container.find_mut(PROGRESS)?;
        progress.resize(self.width(), progress.rect.h);
        Some(progress)
    }
}

#[derive(Debug, Clone)]
pub struct MainBar(Ratio);

impl MainBar {
    pub fn new(container: &Node) -> Self {
        Self(Ratio::new(container))
    }

    pub fn set_x(&mut self, x: f64, motion: Motion, now: f64) {
        self.0.set(x.trunc() / f64::from(self.0.max_width.max(1)), motion, now);
    }

    pub fn advance(&mut self, now: f64) -> bool {
        self.0.value.update(now)
    }

    pub fn render(&self, container: &mut Node) {
        let (width, limit) = (self.0.width(), self.0.max_width);
        if let Some(shape) = self.0.render(container).and_then(|progress| progress.find_mut(SHAPE)) {
            shape.rect.w = (width + SHAPE_OVERLAP).min(limit);
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaskBar {
    ratio: Ratio,
    color: AnimatedColor,
    pending: Option<f64>,
}

impl TaskBar {
    pub fn new(container: &Node, ratio: f64, now: f64) -> Self {
        let mut color = AnimatedColor::new(COLOR_MS);
        color.snap_to(INCOMPLETE, now);
        let mut bar = Self { ratio: Ratio::new(container), color, pending: None };
        bar.set(ratio, Motion::Snapped, now);
        bar
    }

    fn set(&mut self, ratio: f64, motion: Motion, now: f64) {
        self.ratio.set(ratio, motion, now);
        self.follow_completion(motion, now);
    }

    fn follow_completion(&mut self, motion: Motion, now: f64) {
        let color = if self.ratio.value.value() >= 1.0 { COMPLETE } else { INCOMPLETE };
        match motion {
            Motion::Animated if self.color.target() != color => self.color.set_target(color, now),
            Motion::Animated => {}
            Motion::Snapped => self.color.snap_to(color, now),
        }
    }

    pub fn refresh(&mut self, ratio: f64, motion: Motion, now: f64) {
        self.pending = None;
        self.set(ratio, motion, now);
    }

    pub fn finish_then(&mut self, ratio: f64, now: f64) {
        self.pending = Some(ratio);
        self.set(1.0, Motion::Animated, now);
    }

    pub fn advance(&mut self, now: f64) -> bool {
        let mut changed = self.ratio.value.update(now);
        self.follow_completion(Motion::Animated, now);
        changed |= self.color.update(now);
        let moving = self.ratio.value.needs_update(f64::from(self.ratio.max_width)) || self.color.needs_update();
        if let Some(ratio) = self.pending.take_if(|_| !moving) {
            self.set(ratio, Motion::Snapped, now);
            changed = true;
        }
        changed
    }

    pub fn render(&self, container: &mut Node) {
        if let Some(fill) = self.ratio.render(container).and_then(|progress| progress.find_mut(FILL)) {
            fill.color = Some(self.color.value());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn container() -> Node {
        let named =
            |name: &str, children: Vec<Node>| Node { name: name.into(), rect: Rect::new(0, 0, 200, 7), children, ..Node::default() };
        named(FILL, vec![named(PROGRESS, vec![named(FILL, Vec::new())])])
    }

    #[test]
    fn a_finished_level_fills_up_before_the_next_one_starts() {
        let mut node = container();
        let mut bar = TaskBar::new(&node, 0.5, 0.0);
        bar.render(&mut node);
        let shown = |node: &Node| node.find(PROGRESS).map(|p| (p.rect.w, p.children[0].color));
        assert_eq!(shown(&node), Some((100, Some(INCOMPLETE))));
        bar.finish_then(0.25, 0.0);
        let mut full = false;
        for frame in 1..200 {
            bar.advance(f64::from(frame) * 16.0);
            bar.render(&mut node);
            full |= shown(&node).is_some_and(|(width, color)| width == 200 && color != Some(INCOMPLETE));
        }
        assert!(full);
        assert_eq!(shown(&node), Some((50, Some(INCOMPLETE))));
    }

    #[test]
    fn the_main_bar_overlaps_its_shape_up_to_the_container() {
        let mut node = container();
        node.children[0].children[0].name = SHAPE.into();
        let mut bar = MainBar::new(&node);
        for (x, width, shape) in [(50.9, 50, 54), (199.0, 199, 200), (500.0, 200, 200)] {
            bar.set_x(x, Motion::Snapped, 0.0);
            bar.render(&mut node);
            assert_eq!((node.children[0].rect.w, node.children[0].children[0].rect.w), (width, shape), "x {x}");
        }
    }
}
