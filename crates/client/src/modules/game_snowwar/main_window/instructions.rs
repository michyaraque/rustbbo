use ui::window::Window;

use crate::host::State;
use crate::modules::game_snowwar::pictures::{Animation, Playing, picture, set_picture, show};
use crate::windows::panel::has;
use crate::windows::view_panel::Panel;

const FRAME_MS: f64 = 1000.0;
const PAGES: [&[&str]; 5] = [
    &["move_1", "move_2", "move_3", "move_4"],
    &["throw_1_1", "throw_1_2", "throw_1_3", "throw_1_4"],
    &["throw_2_1", "throw_2_2", "throw_2_3", "throw_2_4", "throw_2_5"],
    &["throw_3_1", "throw_3_2", "throw_3_3", "throw_3_4", "throw_3_5"],
    &["balls_1", "balls_2", "balls_3", "balls_4", "balls_5"],
];
const PAGE_REGIONS: [&str; 5] = ["page_0", "page_1", "page_2", "page_3", "page_4"];
const REACHED_BALL: &str = "pagination_ball_hilite";
const BALL: &str = "pagination_ball";
const IMAGE: &str = "instructions_image";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Open,
    Close,
    Next,
    Previous,
    To(usize),
}

fn step(path: &[String]) -> Option<Step> {
    let named = [
        ("instructions_link", Step::Open),
        ("instructions_back", Step::Close),
        ("instructions_next", Step::Next),
        ("instructions_prev", Step::Previous),
    ];
    let page = || PAGE_REGIONS.iter().position(|region| has(path, region)).map(Step::To);
    named.into_iter().find(|(name, _)| has(path, name)).map(|(_, step)| step).or_else(page)
}

#[derive(Default)]
pub struct Instructions {
    page: usize,
    playing: Option<Playing>,
}

impl Instructions {
    pub fn click(&mut self, window: &mut Window, path: &[String], now: f64) -> bool {
        let Some(step) = step(path) else { return false };
        self.page = match step {
            Step::Open | Step::Close => self.page,
            Step::Next => (self.page + 1) % PAGES.len(),
            Step::Previous => (self.page + PAGES.len() - 1) % PAGES.len(),
            Step::To(page) => page,
        };
        let is_open = step != Step::Close;
        let root = &mut window.root;
        show(root, "teaser_container", !is_open);
        show(root, "instructions_container", is_open);
        self.playing = is_open.then(|| Playing::new(Animation { frames: PAGES[self.page], frame_ms: FRAME_MS }, now * 1000.0));
        for (index, region) in PAGE_REGIONS.iter().enumerate() {
            if let Some(ball) = root.find_mut(region).and_then(|region| region.children.first_mut()) {
                set_picture(ball, if index <= self.page { REACHED_BALL } else { BALL });
            }
        }
        true
    }

    pub fn localize(&self, panel: &mut Panel, state: &State) {
        let key = format!("snowwar.instructions.{}", self.page + 1);
        let text = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(&key));
        panel.caption("instruction_text", text.unwrap_or_default());
    }

    pub fn animate(&mut self, window: &mut Window, now_ms: f64) {
        if let Some(frame) = self.playing.as_mut().and_then(|playing| playing.next(now_ms)) {
            picture(&mut window.root, IMAGE, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_arrows_and_page_balls_turn_the_pages() {
        let path = |name: &str| vec!["games_main".to_owned(), name.to_owned()];
        assert_eq!(step(&path("instructions_link")), Some(Step::Open));
        assert_eq!(step(&path("instructions_prev")), Some(Step::Previous));
        assert_eq!(step(&path("page_3")), Some(Step::To(3)));
        assert_eq!(step(&path("play.button")), None);
    }
}
