use std::hash::{BuildHasher, Hasher};

use proto::messages::QuestData;
use ui::window::Window;

use super::locale::Locale;
use super::nodes;
use crate::content::QuestLayouts;

const SHOW_DELAY_IN_MSECS: f64 = 2000.0;
const TEXT_HEIGHT_SPACING: i32 = 5;
const MIN_DESC_HEIGHT: i32 = 31;
const TWINKLE_ANIMATION_START_TIME: f64 = 800.0;
const TWINKLE_ANIMATION_OBJECT_COUNT: usize = 15;
const DELAY_BETWEEN_TWINKLE_STARTS: f64 = 300.0;
const TWINKLE_FRAME_DURATION_IN_MSECS: f64 = 100.0;
const TWINKLE_FRAME_SEQUENCE: [usize; 11] = [1, 2, 3, 4, 5, 6, 5, 4, 3, 2, 1];
const TWINKLE_RANDOM_POSITION_RANGE: (f64, f64) = (44.0, 44.0);
pub const TWINKLE_IMAGE_COUNT: usize = 6;
pub const TWINKLE_CANVAS: &str = "twinkle_bitmap";
pub const DESC: &str = "desc_txt";
pub const NEXT: &str = "next_quest_button";
pub const MORE: &str = "more_quests_button";
pub const CATALOG_LINK: &str = "catalog_link_region";

pub struct Twinkle {
    start: f64,
    position: (i32, i32),
}

impl Twinkle {
    fn frame(&self, elapsed: f64) -> Option<Option<usize>> {
        let t = elapsed - self.start;
        if t < 0.0 {
            return Some(None);
        }
        let index = (t / TWINKLE_FRAME_DURATION_IN_MSECS).floor() as usize;
        if index >= TWINKLE_FRAME_SEQUENCE.len() { None } else { Some(Some(TWINKLE_FRAME_SEQUENCE[index])) }
    }
}

#[derive(Default)]
pub struct TwinkleAnimation {
    twinkles: Vec<Twinkle>,
    elapsed: f64,
    pub playing: bool,
}

fn random_unit() -> f64 {
    let bits = std::collections::hash_map::RandomState::new().build_hasher().finish();
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

impl TwinkleAnimation {
    fn new() -> Self {
        let twinkles = (0..TWINKLE_ANIMATION_OBJECT_COUNT)
            .map(|i| Twinkle { start: TWINKLE_ANIMATION_START_TIME + i as f64 * DELAY_BETWEEN_TWINKLE_STARTS, position: (0, 0) })
            .collect();
        Self { twinkles, elapsed: 0.0, playing: false }
    }

    fn restart(&mut self) {
        self.elapsed = 0.0;
        self.playing = true;
        for t in &mut self.twinkles {
            t.position = (
                (random_unit() * TWINKLE_RANDOM_POSITION_RANGE.0).round() as i32,
                (random_unit() * TWINKLE_RANDOM_POSITION_RANGE.1).round() as i32,
            );
        }
    }

    fn stop(&mut self) {
        self.playing = false;
    }

    fn update(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        self.elapsed += dt;
        self.playing = self.twinkles.iter().any(|t| t.frame(self.elapsed).is_some());
    }

    pub fn sprites(&self) -> impl Iterator<Item = (usize, (i32, i32))> + '_ {
        self.twinkles.iter().filter(|_| self.playing).filter_map(|t| Some((t.frame(self.elapsed)??, t.position)))
    }
}

pub fn twinkle_image(locale: &Locale, n: usize) -> String {
    locale.questing_url(&format!("ach_twinkle{n}"))
}

#[derive(Default)]
pub struct QuestCompleted {
    pub window: Option<Window>,
    pub quest: Option<QuestData>,
    msecs_until_shown: f64,
    pub twinkle: TwinkleAnimation,
    pub layout_pending: bool,
    pub center_pending: bool,
}

impl QuestCompleted {
    pub fn close(&mut self) {
        if let Some(w) = self.window.as_mut() {
            w.visible = false;
        }
    }

    pub fn on_completed(&mut self, q: QuestData, show_dialog: bool, layouts: &QuestLayouts, locale: &Locale) {
        if show_dialog {
            self.prepare(q, layouts, locale);
            self.msecs_until_shown = SHOW_DELAY_IN_MSECS;
        }
    }

    fn prepare(&mut self, q: QuestData, layouts: &QuestLayouts, locale: &Locale) {
        let mut root = layouts.completed.root.clone();
        nodes::prepare(&mut root, locale);
        if self.window.is_none() {
            self.twinkle = TwinkleAnimation::new();
        }
        let last = q.last_quest_in_campaign();
        let currency = locale.activity_point_name(q.activity_point_type);
        nodes::caption(&mut root, "catalog_link_txt", &locale.with("quests.completed.cataloglink", "", &[("currencyname", &currency)]));
        let amount = q.reward_currency_amount.to_string();
        let reward_key = "quests.completed.reward";
        nodes::caption(&mut root, "reward_txt", &locale.with(reward_key, reward_key, &[("amount", &amount), ("currencyname", &currency)]));
        nodes::show(&mut root, "reward_txt", q.activity_point_type >= 0 && q.reward_currency_amount > 0);
        let congrats = if last { "quests.completed.campaign.caption" } else { "quests.completed.quest.caption" };
        nodes::caption(&mut root, "congrats_txt", &locale.get(congrats, ""));
        nodes::show(&mut root, MORE, last);
        nodes::show(&mut root, "campaign_reward_icon", last);
        nodes::show(&mut root, CATALOG_LINK, !last && q.reward_currency_amount > 0);
        nodes::show(&mut root, NEXT, !last);
        nodes::show(&mut root, "reward_icon", !last);
        nodes::show(&mut root, "campaign_pic_bitmap", last);
        let title = if last { "quests.completed.campaign.title" } else { "quests.completed.quest.title" };
        root.set_caption(&locale.with(title, title, &[("category", &locale.campaign_name(&q))]));
        if last {
            nodes::asset(&mut root, "campaign_pic_bitmap", &locale.campaign_image(&q));
        }
        let desc = format!("{}.completed", q.quest_key());
        nodes::caption(&mut root, DESC, &locale.key(&desc));
        let mut window = Window::new(root);
        window.visible = false;
        self.window = Some(window);
        self.quest = Some(q);
        self.layout_pending = true;
    }

    pub fn fit_description(&mut self, text_height: i32) {
        let Some(window) = self.window.as_mut() else { return };
        let Some(old) = nodes::rect(&window.root, DESC).map(|r| r.h) else { return };
        let height = MIN_DESC_HEIGHT.max(text_height + TEXT_HEIGHT_SPACING);
        nodes::with(&mut window.root, DESC, |n| n.rect.h = height);
        let (w, h) = (window.root.rect.w, window.root.rect.h + height - old);
        window.root.resize(w, h);
        self.layout_pending = false;
    }

    pub fn update(&mut self, dt: f64) {
        if self.window.is_some() && self.msecs_until_shown > 0.0 {
            self.msecs_until_shown -= dt;
            if self.msecs_until_shown < 1.0 {
                self.center_pending = true;
                if let Some(w) = self.window.as_mut() {
                    w.visible = true;
                }
                if self.quest.as_ref().is_some_and(QuestData::last_quest_in_campaign) {
                    self.twinkle.restart();
                } else {
                    self.twinkle.stop();
                }
            }
        }
        self.twinkle.update(dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twinkles_start_staggered_and_finish() {
        let mut a = TwinkleAnimation::new();
        a.restart();
        assert_eq!(a.sprites().count(), 0);
        a.update(TWINKLE_ANIMATION_START_TIME);
        assert_eq!(a.sprites().map(|(f, _)| f).collect::<Vec<_>>(), vec![1]);
        a.update(DELAY_BETWEEN_TWINKLE_STARTS);
        assert_eq!(a.sprites().map(|(f, _)| f).collect::<Vec<_>>(), vec![4, 1]);
        a.update(20_000.0);
        assert!(!a.playing);
    }
}
