use proto::messages::QuestData;
use ui::layout::Node;
use ui::window::Window;

use super::locale::{Locale, has_prompts};
use super::nodes;
use super::progress::ProgressBar;
use super::tracker_title::TrackerTitle;
use crate::content::QuestLayouts;

const NUDGE_OFFSETS: [i32; 12] = [-2, -3, -2, 0, 2, 3, 2, 0, 2, 1, 0, 1];
const SUCCESS_FRAMES: [usize; 13] = [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 4];
const MAX_SUCCESS_FRAME: usize = 6;
const PROMPT_SEQUENCE_REPEATS: i32 = 4;
const PROMPT_SEQUENCE_REPEATS_QUEST_OPEN: i32 = 2;
const PROMPT_FRAME_LENGTH_IN_MSECS: f64 = 200.0;
const PROMPT_FRAMES: [&str; 4] = ["a", "b", "c", "d"];
const PROMPT_DELAY_IN_MSECS: f64 = 10000.0;
const PROMPT_DELAY_ON_QUEST_OPEN_IN_MSECS: f64 = 0.0;
const PROGRESS_BAR_LOC: (i32, i32) = (10, 87);
const PROGRESS_BAR_WIDTH: i32 = 162;
const PROGRESS_KEY: &str = "quests.tracker.progress";
const SLIDE_IN_SPEED: f64 = 0.01;
const SLIDE_OUT_SPEED: f64 = 100.0;
const COMPLETION_CLOSE_DELAY_IN_MSECS: f64 = 1000.0;
const NEW_QUEST_NOT_RECEIVED_IN_MSECS: f64 = 600.0;
const OUT_SCREEN_MARGIN_X: i32 = 10;
const CONTENT: &str = "content_cont";
const MORE_INFO: [&str; 2] = ["more_info_txt", "more_info_region"];
pub const MORE_INFO_REGION: &str = "more_info_region";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Idle,
    SlideIn,
    SlideOut,
    Completed,
    Nudge,
    CloseWait,
    Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerRequest {
    OpenQuestTracker,
}

pub struct QuestTracker {
    pub id: u32,
    pub window: Option<Window>,
    pub x: i32,
    pub title: TrackerTitle,
    status: Status,
    quest: Option<QuestData>,
    progress: ProgressBar,
    nudge_index: usize,
    success_frame: usize,
    prompt_frame: usize,
    prompt_repeats_left: i32,
    msecs_until_prompt: Option<f64>,
    msecs_until_next_prompt_frame: f64,
    prompt_with_nudge: bool,
    remaining_wait: f64,
    next_when_done: bool,
    close_after_animations: bool,
    new_quest_timeout: Option<f64>,
}

impl QuestTracker {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            window: None,
            x: 0,
            title: TrackerTitle::default(),
            status: Status::Idle,
            quest: None,
            progress: ProgressBar::new(PROGRESS_BAR_WIDTH, PROGRESS_KEY, false),
            nudge_index: 0,
            success_frame: 0,
            prompt_frame: 0,
            prompt_repeats_left: 0,
            msecs_until_prompt: None,
            msecs_until_next_prompt_frame: 0.0,
            prompt_with_nudge: false,
            remaining_wait: 0.0,
            next_when_done: false,
            close_after_animations: false,
            new_quest_timeout: None,
        }
    }
}

fn success_frame(n: usize) -> String {
    format!("success_pic_{n}")
}

fn prompt_frame(frame: &str) -> String {
    format!("prompt_pic_{frame}")
}

impl QuestTracker {
    pub fn quest(&self) -> Option<&QuestData> {
        self.quest.as_ref()
    }

    pub fn visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    pub fn can_be_disposed(&self) -> bool {
        self.quest.is_none() || (!self.visible() && self.status == Status::Idle)
    }

    fn root(&mut self) -> Option<&mut Node> {
        self.window.as_mut().map(|w| &mut *w.root)
    }

    fn width(&self) -> i32 {
        self.window.as_ref().map_or(0, |w| w.root.rect.w)
    }

    fn out_screen_x(&self) -> i32 {
        self.width() + OUT_SCREEN_MARGIN_X
    }

    fn set_visible(&mut self, visible: bool) {
        if let Some(w) = self.window.as_mut() {
            w.visible = visible;
        }
    }

    fn prepare(&mut self, layouts: &QuestLayouts, locale: &Locale) {
        if self.window.is_some() {
            return;
        }
        let mut root = layouts.tracker.root.clone();
        if let Some(content) = root.find_mut(CONTENT) {
            ProgressBar::attach(&layouts.progress_bar.root, content, PROGRESS_BAR_LOC, PROGRESS_BAR_WIDTH);
        }
        nodes::prepare(&mut root, locale);
        self.window = Some(Window::new(root));
        self.hide_success_frames();
    }

    fn hide_success_frames(&mut self) {
        let Some(root) = self.root() else { return };
        for n in 1..=MAX_SUCCESS_FRAME {
            nodes::show(root, &success_frame(n), false);
        }
    }

    fn hide_prompt_frames(&mut self) {
        let Some(root) = self.root() else { return };
        for f in PROMPT_FRAMES {
            nodes::show(root, &prompt_frame(f), false);
        }
    }

    fn set_quest_image_visible(&mut self, visible: bool) {
        if let Some(root) = self.root() {
            nodes::show(root, "quest_pic_bitmap", visible);
        }
    }

    pub fn refresh_details(&mut self, locale: &Locale, in_room: bool) {
        let Some(q) = self.quest.clone() else { return };
        let Some(root) = self.window.as_mut().map(|w| &mut w.root) else { return };
        let name = locale.quest_name(&q);
        self.title.tell(locale.with("quests.tracker.caption", "", &[("quest_name", &name)]), name);
        nodes::caption(root, "desc_txt", &locale.quest_desc(&q));
        for n in MORE_INFO {
            nodes::show(root, n, in_room);
        }
        nodes::asset(root, "quest_pic_bitmap", &locale.quest_image(&q));
        let percent = (100.0 * q.completed_steps as f64 / q.total_steps as f64).ceil() as i32;
        self.progress.refresh(percent, 100, q.id.into(), 0);
        self.apply_progress(locale);
    }

    fn refresh_prompt_frames(&mut self, locale: &Locale) {
        let Some(q) = self.quest.clone().filter(has_prompts) else { return };
        let Some(root) = self.root() else { return };
        for f in PROMPT_FRAMES {
            nodes::asset(root, &prompt_frame(f), &locale.prompt_image(&q, f));
        }
    }

    fn apply_progress(&mut self, locale: &Locale) {
        if let Some(root) = self.window.as_mut().map(|w| &mut w.root) {
            self.progress.apply(root, locale);
        }
    }

    fn setup_prompt(&mut self, delay: Option<f64>, repeats: i32, nudge: bool) {
        self.set_quest_image_visible(true);
        self.hide_prompt_frames();
        self.msecs_until_prompt = delay;
        self.prompt_repeats_left = repeats;
        self.prompt_with_nudge = nudge;
    }

    fn clear_prompt(&mut self) {
        self.setup_prompt(None, 0, false);
    }

    pub fn on_quest(&mut self, q: QuestData, layouts: &QuestLayouts, locale: &Locale, in_room: bool) {
        self.new_quest_timeout = None;
        let was_visible = self.visible();
        self.quest = Some(q);
        self.prepare(layouts, locale);
        self.refresh_details(locale, in_room);
        self.refresh_prompt_frames(locale);
        self.set_visible(true);
        self.hide_success_frames();
        if was_visible {
            if self.status == Status::SlideOut {
                self.status = Status::SlideIn;
            }
            self.setup_prompt(self.msecs_until_prompt, PROMPT_SEQUENCE_REPEATS, false);
        } else {
            self.x = self.out_screen_x();
            self.status = Status::SlideIn;
            self.setup_prompt(Some(PROMPT_DELAY_ON_QUEST_OPEN_IN_MSECS), PROMPT_SEQUENCE_REPEATS_QUEST_OPEN, false);
        }
    }

    pub fn on_completed(&mut self, q: QuestData, show_dialog: bool, locale: &Locale, in_room: bool) {
        if self.window.is_none() {
            return;
        }
        self.clear_prompt();
        self.quest = Some(q);
        self.nudge_index = 0;
        self.refresh_details(locale, in_room);
        self.success_frame = 0;
        self.status = Status::Completed;
        self.next_when_done = !show_dialog;
    }

    pub fn close_after_animations(&mut self) {
        self.close_after_animations = self.status != Status::Idle;
        if !self.close_after_animations {
            self.set_visible(false);
        }
    }

    pub fn on_cancelled(&mut self, locale: &Locale) {
        self.quest = None;
        if self.window.is_none() {
            return;
        }
        self.clear_prompt();
        self.progress.refresh(0, 100, -1, 0);
        self.apply_progress(locale);
        self.status = Status::SlideOut;
    }

    pub fn on_room_exit(&mut self) {
        let Some(w) = self.window.as_mut().filter(|w| w.visible) else { return };
        for n in MORE_INFO {
            nodes::show(&mut w.root, n, false);
        }
    }

    pub fn update(&mut self, dt: f64, locale: &Locale) -> Option<TrackerRequest> {
        if let Some(left) = self.new_quest_timeout.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.new_quest_timeout = None;
                self.set_visible(false);
                self.close_after_animations = false;
            }
        }
        self.window.as_ref()?;
        self.progress.step(dt);
        self.apply_progress(locale);
        match self.status {
            Status::SlideIn => {
                let distance = self.x;
                if distance > 0 {
                    self.x -= ((distance as f64 * dt * SLIDE_IN_SPEED).round() as i32).max(1);
                } else {
                    self.status = Status::Idle;
                    self.x = 0;
                }
            }
            Status::SlideOut => {
                let distance = self.width() - self.x;
                if distance > 0 {
                    self.x += ((dt * SLIDE_OUT_SPEED / distance as f64).round() as i32).max(1);
                } else {
                    self.status = Status::Idle;
                    self.x = self.out_screen_x();
                    self.set_visible(false);
                }
            }
            Status::Completed => {
                self.hide_success_frames();
                let frame = success_frame(SUCCESS_FRAMES[self.success_frame]);
                if let Some(root) = self.root() {
                    nodes::show(root, &frame, true);
                }
                self.success_frame += 1;
                if self.success_frame >= SUCCESS_FRAMES.len() {
                    self.status = Status::CloseWait;
                    self.remaining_wait = COMPLETION_CLOSE_DELAY_IN_MSECS;
                }
            }
            Status::Prompt => {
                self.set_quest_image_visible(false);
                self.hide_prompt_frames();
                self.msecs_until_next_prompt_frame -= dt;
                let frame = prompt_frame(PROMPT_FRAMES[self.prompt_frame]);
                if let Some(root) = self.root() {
                    nodes::show(root, &frame, true);
                }
                if self.msecs_until_next_prompt_frame < 0.0 {
                    self.msecs_until_next_prompt_frame = PROMPT_FRAME_LENGTH_IN_MSECS;
                    self.prompt_frame += 1;
                    if self.prompt_frame >= PROMPT_FRAMES.len() {
                        self.prompt_frame = 0;
                        self.prompt_repeats_left -= 1;
                        if self.prompt_repeats_left < 1 {
                            self.setup_prompt(Some(PROMPT_DELAY_IN_MSECS), PROMPT_SEQUENCE_REPEATS_QUEST_OPEN, true);
                            self.status = Status::Idle;
                        }
                    }
                }
            }
            Status::Nudge => {
                if self.nudge_index >= NUDGE_OFFSETS.len() - 1 {
                    self.x = 0;
                    self.status = Status::Idle;
                    self.setup_prompt(Some(PROMPT_DELAY_IN_MSECS), PROMPT_SEQUENCE_REPEATS_QUEST_OPEN, false);
                } else {
                    self.x = NUDGE_OFFSETS[self.nudge_index];
                    self.nudge_index += 1;
                }
            }
            Status::CloseWait => {
                self.remaining_wait -= dt;
                if self.remaining_wait < 0.0 {
                    self.status = Status::Idle;
                    if self.next_when_done && !self.close_after_animations {
                        self.new_quest_timeout = Some(NEW_QUEST_NOT_RECEIVED_IN_MSECS);
                        return Some(TrackerRequest::OpenQuestTracker);
                    }
                    self.set_visible(false);
                    self.close_after_animations = false;
                }
            }
            Status::Idle => {
                if let Some(left) = self.msecs_until_prompt {
                    let left = left - dt;
                    self.msecs_until_prompt = Some(left);
                    if left < 0.0 {
                        self.msecs_until_prompt = None;
                        if self.quest.as_ref().is_some_and(has_prompts) {
                            if self.prompt_with_nudge {
                                self.nudge_index = 0;
                                self.status = Status::Nudge;
                            } else {
                                self.status = Status::Prompt;
                                self.prompt_frame = 0;
                                self.msecs_until_next_prompt_frame = PROMPT_FRAME_LENGTH_IN_MSECS;
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub fn place_progress_text(&mut self) {
        let progress = self.progress.clone();
        if let Some(root) = self.root() {
            progress.place_text(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quest(code: &str) -> QuestData {
        QuestData {
            campaign_code: "camp".into(),
            localization_code: code.into(),
            id: 3,
            total_steps: 4,
            completed_steps: 1,
            ..Default::default()
        }
    }

    fn tracker_with(q: QuestData) -> QuestTracker {
        let mut t = QuestTracker::new(0);
        t.window = Some(Window::new(Node { rect: ui::skin::Rect::new(0, 0, 192, 132), ..Node::default() }));
        t.quest = Some(q);
        t.x = t.out_screen_x();
        t.status = Status::SlideIn;
        t.setup_prompt(Some(PROMPT_DELAY_ON_QUEST_OPEN_IN_MSECS), PROMPT_SEQUENCE_REPEATS_QUEST_OPEN, false);
        t
    }

    fn texts() -> assets::gamedata::Gamedata {
        assets::gamedata::Gamedata {
            variables: Default::default(),
            texts: Default::default(),
            furnidata: Default::default(),
            resources: Default::default(),
            pets: Default::default(),
        }
    }

    #[test]
    fn slides_in_then_prompts_quests_with_prompt_frames() {
        let data = texts();
        let locale = Locale::new(&data);
        let mut t = tracker_with(quest("MOVEITEM"));
        assert_eq!(t.x, 202);
        for _ in 0..200 {
            t.update(16.0, &locale);
            if t.status != Status::SlideIn {
                break;
            }
        }
        assert_eq!((t.x, t.status), (0, Status::Idle));
        t.update(16.0, &locale);
        assert_eq!(t.status, Status::Prompt);
    }

    #[test]
    fn completion_runs_success_frames_then_asks_for_the_next_quest() {
        let data = texts();
        let locale = Locale::new(&data);
        let mut t = tracker_with(quest("PLACEITEM"));
        t.status = Status::Idle;
        t.on_completed(quest("PLACEITEM"), false, &locale, true);
        for _ in 0..SUCCESS_FRAMES.len() {
            assert_eq!(t.update(16.0, &locale), None);
        }
        assert_eq!(t.status, Status::CloseWait);
        let mut asked = None;
        for _ in 0..100 {
            if let Some(r) = t.update(16.0, &locale) {
                asked = Some(r);
                break;
            }
        }
        assert_eq!(asked, Some(TrackerRequest::OpenQuestTracker));
        for _ in 0..40 {
            t.update(16.0, &locale);
        }
        assert!(!t.visible());
    }

    #[test]
    fn cancelling_slides_out_and_frees_the_tracker() {
        let data = texts();
        let locale = Locale::new(&data);
        let mut t = tracker_with(quest("PLACEITEM"));
        t.on_cancelled(&locale);
        assert!(t.can_be_disposed());
        assert_eq!(t.status, Status::SlideOut);
    }
}
