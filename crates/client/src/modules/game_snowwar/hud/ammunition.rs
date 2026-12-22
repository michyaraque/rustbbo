use super::{MARGIN, Pane};
use crate::host::{Frame, State};
use crate::modules::game_snowwar::pictures::{Animation, LOADING, Playing, clear_picture, picture};
use crate::windows::panel::has;

const VIEW: &str = "snowwar_snowballs";
const EMPTY: Animation = Animation {
    frames: &["ui_no_balls_1", "ui_no_balls_2", "ui_no_balls_3", "ui_no_balls_4", "ui_no_balls_3", "ui_no_balls_2"],
    frame_ms: 75.0,
};
const BALLS: [&str; 5] = ["ball_0", "ball_1", "ball_2", "ball_3", "ball_4"];
const PROGRESS: &str = "ballProgress";
const EMPTY_FLASH: &str = "emptyFlashImage";
const BUTTON: &str = "make_snowball";
const BUTTON_IMAGE: &str = "makeSnowballImage";

pub struct Ammunition {
    pane: Pane,
    snowballs: Option<i32>,
    waiting: Option<Playing>,
    empty: Playing,
    is_pressed: bool,
}

impl Ammunition {
    pub fn open(state: &mut State, now_ms: f64) -> Option<Self> {
        let mut pane = Pane::open(state, VIEW)?;
        pane.window.show(EMPTY_FLASH, false);
        Some(Self { pane, snowballs: None, waiting: None, empty: Playing::new(EMPTY, now_ms), is_pressed: false })
    }

    pub fn is_button_at(&self, state: &State, x: i32, y: i32) -> bool {
        let window = &self.pane.window;
        window.accepts(&state.ui, x, y) && window.hit(x, y).is_some_and(|path| has(&path, BUTTON))
    }

    pub fn wait(&mut self, now_ms: f64) {
        self.waiting = Some(Playing::new(LOADING, now_ms));
    }

    pub fn stop_waiting(&mut self) {
        self.waiting = None;
        if let Some(progress) = self.pane.window.node_mut(PROGRESS) {
            clear_picture(progress);
        }
    }

    pub fn update(&mut self, snowballs: i32) {
        if self.snowballs.replace(snowballs) == Some(snowballs) {
            return;
        }
        let window = &mut self.pane.window;
        for (index, ball) in BALLS.iter().enumerate() {
            window.show(ball, (index as i32) < snowballs);
        }
        let next = usize::try_from(snowballs).ok().and_then(|index| BALLS.get(index));
        let spot = next.and_then(|ball| window.root.find(ball)).map(|ball| (ball.rect.x, ball.rect.y));
        if let (Some((x, y)), Some(progress)) = (spot, window.node_mut(PROGRESS)) {
            (progress.rect.x, progress.rect.y) = (x, y);
        }
    }

    pub fn draw(&mut self, state: &mut State, desktop: (i32, i32), now_ms: f64, frame: &mut Frame) {
        let is_pressed = state.snow_war.playing.as_ref().is_some_and(|playing| playing.button.is_held);
        let root = &mut self.pane.window.root;
        if std::mem::replace(&mut self.is_pressed, is_pressed) != is_pressed {
            picture(root, BUTTON_IMAGE, if is_pressed { "ui_make_balls_down" } else { "ui_make_balls_up" });
        }
        if let Some(image) = self.waiting.as_mut().and_then(|waiting| waiting.next(now_ms)) {
            picture(root, PROGRESS, image);
        }
        let is_empty = self.snowballs == Some(0) && self.waiting.is_none();
        if let Some(flash) = root.find_mut(EMPTY_FLASH) {
            flash.visible = is_empty;
        }
        if let Some(image) = is_empty.then(|| self.empty.next(now_ms)).flatten() {
            picture(root, EMPTY_FLASH, image);
        }
        self.pane.at(MARGIN, (desktop.1 - self.pane.size().1) / 2);
        self.pane.draw(state, frame, &[]);
    }
}
