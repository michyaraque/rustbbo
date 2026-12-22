use proto::messages::Vote;
use ui::layout::Node;
use ui::window::Window;

pub const TICK_MS: f64 = 40.0;
const FADE_MS: f64 = 750.0;
const FADE_STEP: f32 = (FADE_MS / TICK_MS) as f32 * 0.01;
const FIRST_OFFSET: (f64, f64) = (20.0, -20.0);
const OFFSET: (f64, f64) = (29.0, -11.0);
const COLORED: &str = "colored";
const THUMB: &str = "button_like";

pub fn view_of(value: &str) -> &'static str {
    if value == Vote::LIKE { "wordquiz_like" } else { "wordquiz_unlike" }
}

pub struct Sign {
    pub user_id: i32,
    pub window: Window,
    remaining: f64,
    shown_ms: f64,
    offset: (f64, f64),
}

fn blend_of(window: &mut Window, name: &str, blend: f32) {
    if let Some(node) = window.node_mut(name) {
        node.blend = blend;
    }
}

impl Sign {
    pub fn new(user_id: i32, mut root: Node, shown_ms: f64) -> Self {
        (root.rect.x, root.rect.y) = (0, 0);
        let mut window = Window::new(root);
        blend_of(&mut window, COLORED, 0.0);
        Self { user_id, window, remaining: shown_ms + 2.0 * FADE_MS, shown_ms, offset: FIRST_OFFSET }
    }

    pub fn tick(&mut self) -> bool {
        self.offset = OFFSET;
        self.remaining -= TICK_MS;
        if self.remaining > self.shown_ms + FADE_MS {
            let blend = self.window.node_mut(COLORED).map_or(1.0, |node| (node.blend + FADE_STEP).min(1.0));
            blend_of(&mut self.window, COLORED, blend);
            blend_of(&mut self.window, THUMB, blend);
        } else if self.remaining > FADE_MS {
            blend_of(&mut self.window, COLORED, 1.0);
            blend_of(&mut self.window, THUMB, 1.0);
        } else if self.remaining < FADE_MS && self.remaining > 0.0 {
            let blend = (self.window.root.blend - FADE_STEP).max(0.0);
            self.window.root.blend = blend;
            self.offset.1 -= 20.0 + (70.0 - f64::from(blend) * 120.0);
        }
        self.remaining >= 0.0
    }

    pub fn follow(&mut self, left: f64, top: f64) {
        self.window.origin = ((left + self.offset.0) as i32, (top + self.offset.1) as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(shown_ms: f64) -> Sign {
        let part = |name: &str| Node { name: name.into(), ..Node::default() };
        Sign::new(7, Node { children: vec![part(COLORED), part(THUMB)], ..Node::default() }, shown_ms)
    }

    fn blend(sign: &Sign, name: &str) -> f32 {
        sign.window.root.find(name).map_or(-1.0, |node| node.blend)
    }

    #[test]
    fn a_vote_fades_in_stays_and_leaves() {
        let mut sign = sign(3000.0);
        assert_eq!((blend(&sign, COLORED), blend(&sign, THUMB)), (0.0, 1.0));
        sign.follow(100.0, 200.0);
        assert_eq!(sign.window.origin, (120, 180));
        assert!(sign.tick());
        assert_eq!((blend(&sign, COLORED), blend(&sign, THUMB)), (0.1875, 0.1875));
        sign.follow(100.0, 200.0);
        assert_eq!(sign.window.origin, (129, 189));
        let ticks = 1 + std::iter::from_fn(|| sign.tick().then_some(())).count();
        assert_eq!(ticks, (4500.0 / TICK_MS) as usize);
        assert_eq!(sign.window.root.blend, 0.0);
    }

    #[test]
    fn a_leaving_vote_moves_with_its_fade() {
        let mut sign = sign(0.0);
        while sign.window.root.blend == 1.0 {
            assert!(sign.tick());
        }
        sign.follow(0.0, 100.0);
        assert_eq!((sign.window.root.blend, sign.window.origin.1), (0.8125, 96));
    }

    #[test]
    fn likes_and_every_other_answer_have_their_own_sign() {
        assert_eq!(["1", "0", "7"].map(view_of), ["wordquiz_like", "wordquiz_unlike", "wordquiz_unlike"]);
    }
}
