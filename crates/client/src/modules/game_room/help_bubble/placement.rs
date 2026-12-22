use ui::skin::Rect;

const EDGE: i32 = 15;
const TIGHT_TOP: i32 = 50;
const CHAT_OVERLAP: i32 = 40;
const CHAT_SHIFT: i32 = 10;
const CHAT_POINTER: f64 = -1.0;
const POINTER_INSET: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Up,
    Down,
}

impl Pointer {
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub center: f64,
    pub top: i32,
    pub pointer: Pointer,
    offset: f64,
}

impl Placement {
    pub fn over_chat(chat: Rect, height: i32) -> Self {
        Self {
            center: f64::from(chat.x) + f64::from(chat.w) / 2.0 - f64::from(CHAT_SHIFT),
            top: chat.y - (height - CHAT_OVERLAP),
            pointer: Pointer::Down,
            offset: CHAT_POINTER,
        }
    }

    pub fn beside(element: Rect, (width, height): (i32, i32), screen_width: i32) -> Self {
        let (half, quarter) = (f64::from(width) / 2.0, f64::from(width) / 4.0);
        let edge = if element.y - (height + EDGE) < TIGHT_TOP { 0 } else { EDGE };
        let middle = f64::from(element.w) / 2.0;
        let mut placement =
            Self { center: f64::from(element.x) + middle, top: element.y - (height + edge), pointer: Pointer::Down, offset: 0.0 };
        if placement.top < height {
            let reach = if middle >= half { half - 25.0 } else { middle };
            placement.top += element.h + height + 10;
            placement.pointer = Pointer::Up;
            placement.offset = if reach <= 30.0 { reach / 3.0 } else { reach };
        }
        if placement.center < half {
            placement.center = 10.0;
            placement.offset -= half - 30.0;
        } else if placement.center + half > f64::from(screen_width) {
            placement.center = f64::from(screen_width) - half;
            placement.offset = quarter;
        }
        placement
    }

    pub fn origin(&self, (width, height): (i32, i32), screen: (i32, i32)) -> (i32, i32) {
        let left = (self.center - f64::from(width) / 2.0) as i32;
        (left.min(screen.0 - width).max(0), self.top.min(screen.1 - height).max(0))
    }

    pub fn pointer_x(&self, width: i32) -> i32 {
        (f64::from(width) / 2.0 + self.offset - POINTER_INSET) as i32
    }
}

pub fn around(hole: Rect, (width, height): (i32, i32)) -> [Rect; 4] {
    let (right, bottom) = (hole.x + hole.w, hole.y + hole.h);
    [
        Rect::new(0, 0, width, hole.y),
        Rect::new(0, bottom, width, height - bottom),
        Rect::new(0, hole.y, hole.x, hole.h),
        Rect::new(right, hole.y, width - right, hole.h),
    ]
    .map(|r| Rect::new(r.x, r.y, r.w.max(0), r.h.max(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (180, 120);
    const SCREEN: (i32, i32) = (1000, 720);

    #[test]
    fn a_bubble_rests_above_an_icon_of_the_bottom_bar() {
        let placement = Placement::beside(Rect::new(300, 680, 40, 30), SIZE, SCREEN.0);
        assert_eq!((placement.origin(SIZE, SCREEN), placement.pointer), ((230, 545), Pointer::Down));
        assert_eq!(placement.pointer_x(180), 82);
    }

    #[test]
    fn a_bubble_hangs_below_an_element_at_the_top() {
        let placement = Placement::beside(Rect::new(600, 20, 60, 30), SIZE, SCREEN.0);
        assert_eq!((placement.top, placement.pointer), (60, Pointer::Up));
        assert_eq!(placement.pointer_x(180), 92);
    }

    #[test]
    fn a_bubble_near_the_right_edge_moves_its_pointer() {
        let placement = Placement::beside(Rect::new(970, 680, 30, 30), SIZE, SCREEN.0);
        assert_eq!((placement.origin(SIZE, SCREEN).0, placement.pointer_x(180)), (820, 127));
    }

    #[test]
    fn a_bubble_near_the_left_edge_stays_on_the_screen() {
        let placement = Placement::beside(Rect::new(20, 680, 40, 30), SIZE, SCREEN.0);
        assert_eq!((placement.origin(SIZE, SCREEN).0, placement.pointer_x(180)), (0, 22));
    }

    #[test]
    fn the_chat_bubble_overlaps_the_input() {
        let placement = Placement::over_chat(Rect::new(300, 650, 400, 40), 120);
        assert_eq!((placement.origin(SIZE, SCREEN), placement.pointer_x(180)), ((400, 570), 81));
    }

    #[test]
    fn the_shade_leaves_the_element_free() {
        let shade = around(Rect::new(10, 20, 30, 40), (100, 90));
        assert_eq!(shade.iter().map(|r| r.w * r.h).sum::<i32>(), 100 * 90 - 30 * 40);
        assert!(shade.iter().all(|r| !r.contains(25, 40)));
        assert_eq!(around(Rect::new(-5, -5, 200, 200), (100, 90)).iter().map(|r| r.w * r.h).sum::<i32>(), 0);
    }
}
