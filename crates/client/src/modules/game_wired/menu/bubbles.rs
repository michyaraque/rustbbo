use std::collections::VecDeque;

use ui::layout::Node;
use ui::window::{Context, Window};

use super::set_caption;
use crate::content::UiContent;
use crate::host::{Frame, State};
use crate::windows::WindowPainter;

const LOCATION_STACK_SIZE: usize = 18;
const BUBBLE_DROP_SPEED: f64 = 3.0;
const MAX_VERTICAL_LEAD_RATIO: f64 = 0.05;
const USER_OFFSET: f64 = 10.0;
const FURNI_OFFSET: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Holder {
    Floor(i32),
    Wall(i32),
    User(i32),
}

impl Holder {
    pub fn of(target: i32, id: i32) -> Option<Self> {
        match target {
            crate::modules::game_wired::variables::TARGET_FURNI if id < 0 => Some(Self::Wall(-id)),
            crate::modules::game_wired::variables::TARGET_FURNI => Some(Self::Floor(id)),
            crate::modules::game_wired::variables::TARGET_USER => Some(Self::User(id)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Placement {
    x: f64,
    y: f64,
    top: f64,
    height: f64,
}

struct Bubble {
    holder: Holder,
    window: Window,
    stack: VecDeque<f64>,
    max_stack: f64,
    active: bool,
}

impl Bubble {
    fn place(&mut self, at: Placement) {
        if self.stack.len() == LOCATION_STACK_SIZE {
            self.stack.pop_front();
        }
        self.stack.push_back(at.y - at.top);
        let mut f = self.stack.iter().copied().fold(f64::MIN, f64::max);
        if f < self.max_stack - BUBBLE_DROP_SPEED {
            f = self.max_stack - BUBBLE_DROP_SPEED;
        }
        let l = at.y - f;
        self.max_stack = f;
        let r = self.window.root.rect;
        let offset = -(r.h as f64) - if matches!(self.holder, Holder::User(_)) { USER_OFFSET } else { FURNI_OFFSET };
        let lead = (at.height * MAX_VERTICAL_LEAD_RATIO).trunc();
        let y = (l + offset).max(at.top + offset - lead);
        self.window.origin = ((at.x - r.w as f64 / 2.0) as i32 - r.x, y as i32 - r.y);
        self.active = true;
    }
}

#[derive(Default)]
pub struct Bubbles {
    bubbles: Vec<Bubble>,
}

fn placement(state: &State, holder: Holder) -> Option<Placement> {
    let view = state.room.as_ref()?;
    let center = state.screen.center();
    let zoom = state.screen.room_zoom.max(1) as f64;
    let (s, top, bottom) = match holder {
        Holder::Floor(id) => {
            let f = state.furni.floor.get(&id)?;
            let (sx, sy, _) = view.screen(f.motion.position())?;
            let layers = f.visual.layers();
            let top = layers.iter().map(|l| l.y).min()?;
            let bottom = layers.iter().map(|l| l.y + l.frame.h as i32).max()?;
            ((sx, sy), top, bottom)
        }
        Holder::Wall(id) => {
            let anchor = state.furni.wall.get(&id)?.anchor?;
            ((anchor.x, anchor.y), anchor.top, anchor.bottom)
        }
        Holder::User(index) => {
            let u = state.units.get(index)?;
            let (sx, sy, _) = view.screen(u.motion.position())?;
            let b = u.bounds?;
            ((sx, sy), b.top, b.bottom)
        }
    };
    let (x, y) = (center[0] as f64 + s.0 * zoom, center[1] as f64 + s.1 * zoom);
    Some(Placement { x, y, top: center[1] as f64 + (s.1 + top as f64) * zoom, height: (bottom - top) as f64 * zoom })
}

impl Bubbles {
    pub fn sync(&mut self, template: &Node, wanted: &[(Holder, String)]) {
        self.bubbles.retain(|b| wanted.iter().any(|(h, _)| *h == b.holder));
        for (holder, value) in wanted {
            match self.bubbles.iter_mut().find(|b| b.holder == *holder) {
                Some(b) => {
                    if b.window.root.find("value").is_some_and(|n| n.caption != *value) {
                        set_caption(&mut b.window.root, "value", value.clone());
                    }
                }
                None => {
                    let mut window = Window::new(template.clone()).in_context(Context::Popups);
                    set_caption(&mut window.root, "value", value.clone());
                    window.visible = false;
                    self.bubbles.push(Bubble { holder: *holder, window, stack: VecDeque::new(), max_stack: 0.0, active: false });
                }
            }
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame) {
        if self.bubbles.is_empty() {
            return;
        }
        for b in &mut self.bubbles {
            if let Some(at) = placement(state, b.holder) {
                b.place(at);
            }
            b.window.visible = b.active;
        }
        for b in self.bubbles.iter_mut().filter(|b| b.window.visible) {
            crate::windows::autosize(&mut b.window, ui, &mut state.text);
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).passive(&b.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubbles_settle_slowly_when_their_holder_shrinks() {
        let mut b = Bubble {
            holder: Holder::Floor(1),
            window: Window::new(Node { rect: ui::skin::Rect::new(0, 0, 60, 39), ..Node::default() }),
            stack: VecDeque::new(),
            max_stack: 0.0,
            active: false,
        };
        b.place(Placement { x: 100.0, y: 200.0, top: 150.0, height: 50.0 });
        assert_eq!(b.window.origin, (70, 200 - 50 - 39 - 4));
        b.place(Placement { x: 100.0, y: 200.0, top: 190.0, height: 10.0 });
        assert_eq!(b.max_stack, 50.0);
        assert!(b.active);
    }
}
