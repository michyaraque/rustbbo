use proto::messages::QuestData;
use ui::animation::Tween;
use ui::animation::easing::{Easing, lerp};
use ui::layout::Node;

use super::days::{DayState, Days, Step};
use crate::engine::assets::AssetStore;
use crate::modules::game_quests::locale::Locale;

const DAY_SPACING: i32 = 80;
const LEFT_MARGIN: i32 = 37;
const SCROLL_MS: f64 = 100.0;
const BACKGROUND_WIDTH: i32 = 640;
const BLANK_BACKGROUND: u32 = 0xFF_FF_FF;
const PULSE_MS: f64 = 2000.0;
const PULSE_BRIGHTNESS: f64 = 100.0;
const HOVER_BRIGHTNESS: f64 = 20.0;
const DAY_PREFIX: &str = "day:";
const REGION: &str = "entity_mouse_region";
const INDICATOR: &str = "entity_indicator";
const STATUS: &str = "entity_indicator_status";
const COMPLETED_MARK: &str = "calendar_quest_complete";
const COMPLETED_MARK_SIZE: (i32, i32) = (13, 10);
const BACKGROUND: &str = "background_slice";

fn color(state: DayState) -> u32 {
    match state {
        DayState::Active => 0x20_91_1D,
        DayState::Inactive => 0xBD_CF_D2,
        DayState::Completed | DayState::Unknown => 0x99_99_99,
    }
}

fn brighten(color: u32, amount: f64) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let channel = f64::from((color >> shift) & 0xFF) + amount;
        (out << 8) | channel.clamp(0.0, 255.0) as u32
    })
}

fn pulse(elapsed_ms: f64) -> f64 {
    let phase = elapsed_ms % PULSE_MS / PULSE_MS * 2.0;
    lerp(0.0, PULSE_BRIGHTNESS, if phase > 1.0 { 2.0 - phase } else { phase })
}

fn show_image(node: &mut Node, uri: String) {
    node.kind = "static_bitmap".into();
    node.vars.insert("asset_uri".into(), uri.into());
}

fn natural_size(node: &mut Node) {
    node.vars.insert("fit_size_to_contents".into(), "true".into());
    for axis in ["stretched_x", "stretched_y"] {
        node.vars.insert(axis.into(), "false".into());
    }
}

pub fn day_at(path: &[String]) -> Option<i32> {
    path.iter().any(|name| name == REGION).then(|| path.iter().find_map(|name| name.strip_prefix(DAY_PREFIX)?.parse().ok()))?
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Scroll {
    step: Step,
    tween: Tween,
    offset: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Still,
    Slid(i32),
    Landed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Picture {
    Waiting,
    Ready(i32),
    Missing,
}

impl Picture {
    fn width(self) -> i32 {
        match self {
            Self::Ready(width) => width,
            Self::Waiting | Self::Missing => BACKGROUND_WIDTH,
        }
    }
}

pub struct Strip {
    template: Node,
    backdrop: Node,
    overlays: Vec<Node>,
    gallery: String,
    backgrounds: Vec<Picture>,
    scroll: Option<Scroll>,
    hovered: Option<i32>,
    flash_ms: f64,
    stale: bool,
}

impl Strip {
    pub fn new(container: &mut Node, gallery: String) -> Option<Self> {
        let mut template = container.take("entity_template")?;
        if let Some(image) = template.find_mut("entity_bitmap") {
            natural_size(image);
        }
        let mut backdrop = container.take(BACKGROUND)?;
        natural_size(&mut backdrop);
        let overlays = std::mem::take(&mut container.children);
        Some(Self {
            template,
            backdrop,
            overlays,
            gallery,
            backgrounds: Vec::new(),
            scroll: None,
            hovered: None,
            flash_ms: 0.0,
            stale: true,
        })
    }

    pub fn overlay_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.overlays.iter_mut().find(|node| &*node.name == name)
    }

    pub fn refresh(&mut self, days: &Days) {
        self.backgrounds.resize(days.background_count(), Picture::Waiting);
        self.flash_ms = 0.0;
        self.stale = true;
    }

    pub fn is_stale(&self) -> bool {
        self.stale
    }

    fn background_url(&self, index: usize) -> String {
        format!("{}background_{}.png", self.gallery, index + 1)
    }

    fn day_url(&self, index: i32, state: DayState) -> String {
        let suffix = if state == DayState::Completed { "completed" } else { "uncomplete" };
        format!("{}day{}_{suffix}.png", self.gallery, index + 1)
    }

    fn placed(&self) -> impl Iterator<Item = (usize, i32, Picture)> + '_ {
        let mut left = 0;
        self.backgrounds.iter().enumerate().map(move |(index, &picture)| {
            let at = left;
            left += picture.width();
            (index, at, picture)
        })
    }

    fn covering(&self, view: i32) -> impl Iterator<Item = (usize, Picture)> + '_ {
        let (from, to) = (view * DAY_SPACING, view * DAY_SPACING + BACKGROUND_WIDTH);
        self.placed().filter(move |&(_, at, picture)| at <= to && at + picture.width() > from).map(|(index, _, picture)| (index, picture))
    }

    fn load_backgrounds(&mut self, view: i32, assets: &mut AssetStore, url: &impl Fn(&str) -> Option<String>) {
        let waiting = self.covering(view).filter(|(_, picture)| *picture == Picture::Waiting).map(|(index, _)| index);
        let Some(index) = waiting.min() else { return };
        let key = self.background_url(index);
        let picture = match assets.image(&key, || url(&key)) {
            Some(image) => Picture::Ready(i32::from(image.w)),
            None if assets.is_failed(&key) => Picture::Missing,
            None => return,
        };
        self.backgrounds[index] = picture;
        self.stale = true;
    }

    fn days_are_loaded(&self, days: &Days, assets: &AssetStore) -> bool {
        days.shown(None).filter(|&index| self.is_on_screen(index, days.view())).all(|index| {
            let url = self.day_url(index, days.state(index));
            assets.peek_image(&url).is_some() || assets.is_failed(&url)
        })
    }

    fn is_on_screen(&self, index: i32, view: i32) -> bool {
        let left = (index - view) * DAY_SPACING + LEFT_MARGIN;
        left < BACKGROUND_WIDTH && left + self.template.rect.w > 0
    }

    pub fn hold(&mut self, days: &mut Days, step: Step, assets: &mut AssetStore, url: &impl Fn(&str) -> Option<String>) -> bool {
        if self.scroll.is_some() {
            return false;
        }
        let Some(target) = days.target(step) else { return false };
        if !self.days_are_loaded(days, assets) {
            days.advance(step);
            self.stale = true;
            return true;
        }
        self.load_backgrounds(target, assets, url);
        if self.covering(target).all(|(_, picture)| picture != Picture::Waiting) {
            let tween = Tween::new(0.0, f64::from(-step.delta() * DAY_SPACING), SCROLL_MS).with_easing(Easing::Linear);
            self.scroll = Some(Scroll { step, tween, offset: 0 });
            self.stale = true;
        }
        false
    }

    pub fn advance(&mut self, days: &mut Days, elapsed_ms: f64, assets: &mut AssetStore, url: &impl Fn(&str) -> Option<String>) -> Motion {
        self.flash_ms += elapsed_ms;
        self.load_backgrounds(days.view(), assets, url);
        let Some(scroll) = self.scroll.as_mut() else { return Motion::Still };
        let (offset, over) = scroll.tween.advance(elapsed_ms);
        if over {
            days.advance(scroll.step);
            self.scroll = None;
            self.stale = true;
            return Motion::Landed;
        }
        let offset = offset.round() as i32;
        Motion::Slid(offset - std::mem::replace(&mut scroll.offset, offset))
    }

    pub fn hover(&mut self, day: Option<i32>) {
        if self.hovered != day {
            self.hovered = day;
            self.stale = true;
        }
    }

    pub fn flash(&self, container: &mut Node, days: &Days) {
        let Some(index) = days.flashing() else { return };
        let Some(day) = container.children.iter_mut().find(|node| day_index(node) == Some(index)) else { return };
        if let Some(indicator) = day.find_mut(INDICATOR) {
            let color = self.flash_color(index);
            if indicator.color != Some(color) {
                indicator.colorize(color);
            }
        }
    }

    fn flash_color(&self, index: i32) -> u32 {
        let hover = if self.hovered == Some(index) { HOVER_BRIGHTNESS } else { 0.0 };
        brighten(color(DayState::Active), pulse(self.flash_ms) + hover)
    }

    pub fn slide(&self, container: &mut Node, distance: i32) {
        let moving = container.children.len().saturating_sub(self.overlays.len());
        container.children[..moving].iter_mut().for_each(|node| node.rect.x += distance);
    }

    pub fn rebuild(&mut self, container: &mut Node, days: &Days, locale: &Locale) {
        self.stale = false;
        let offset = self.scroll.map_or(0, |scroll| scroll.offset) - days.view() * DAY_SPACING;
        let step = self.scroll.map(|scroll| scroll.step);
        container.children.clear();
        let (back, forward) = match step {
            Some(Step::Back) => (DAY_SPACING, 0),
            Some(Step::Forward) => (0, DAY_SPACING),
            None => (0, 0),
        };
        let reached = |left: i32, width: i32| left < BACKGROUND_WIDTH + forward && left + width > -back;
        for (index, at, picture) in self.placed().filter(|(_, at, picture)| reached(at + offset, picture.width())) {
            container.children.push(self.background(index, at + offset, picture));
        }
        for index in days.shown(step) {
            let mut day = self.day(index, days, step, locale);
            day.rect.x = index * DAY_SPACING + offset + LEFT_MARGIN;
            container.children.push(day);
        }
        container.children.extend(self.overlays.iter().cloned());
    }

    fn background(&self, index: usize, left: i32, picture: Picture) -> Node {
        let mut node = self.backdrop.clone();
        node.rect.x = left;
        node.rect.w = picture.width();
        if picture == Picture::Missing {
            node.kind = "background".into();
            node.background = true;
            node.color = Some(BLANK_BACKGROUND);
        } else {
            show_image(&mut node, self.background_url(index));
        }
        node
    }

    fn day(&self, index: i32, days: &Days, step: Option<Step>, locale: &Locale) -> Node {
        let state = days.state(index);
        let mut day = self.template.clone();
        day.name = format!("{DAY_PREFIX}{index}").into();
        if let Some(image) = day.find_mut("entity_bitmap") {
            show_image(image, self.day_url(index, state));
        }
        if let Some(region) = day.find_mut(REGION) {
            region.visible = days.is_clickable(index, step);
        }
        if let Some(indicator) = day.find_mut(INDICATOR) {
            let hover = if self.hovered == Some(index) { 0x20_20_20 } else { 0 };
            indicator.colorize(if days.flashing() == Some(index) { self.flash_color(index) } else { color(state) + hover });
        }
        if let Some(status) = day.find_mut(STATUS) {
            status.visible = state == DayState::Completed;
            (status.rect.w, status.rect.h) = COMPLETED_MARK_SIZE;
            show_image(status, COMPLETED_MARK.into());
        }
        if let Some(label) = day.find_mut("entity_indicator_text") {
            label.caption = match days.quest(index) {
                Some(quest) => locale.campaign_name(quest),
                None => {
                    locale.key(&format!("{}.name", QuestData::campaign_key_for(&format!("{}_{}", locale.seasonal_prefix(), index + 1))))
                }
            };
        }
        day
    }
}

fn day_index(node: &Node) -> Option<i32> {
    node.name.strip_prefix(DAY_PREFIX)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_day_pulses_and_never_overflows() {
        assert_eq!([0.0, 500.0, 1000.0, 1500.0, 2000.0].map(pulse), [0.0, 50.0, 100.0, 50.0, 0.0]);
        assert_eq!(brighten(0x20_91_1D, 120.0), 0x98_FF_95);
        assert_eq!(brighten(0x20_91_1D, 0.0), 0x20_91_1D);
    }

    #[test]
    fn clicks_reach_a_day_only_through_its_region() {
        let path = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(day_at(&path(&["calendar_cont", "day:4", "entity_mouse_region"])), Some(4));
        assert_eq!(day_at(&path(&["calendar_cont", "day:4"])), None);
    }

    #[test]
    fn backgrounds_follow_one_another_by_their_width() {
        let named = |name: &str| Node { name: name.into(), ..Node::default() };
        let mut container = Node { children: vec![named("entity_template"), named(BACKGROUND)], ..Node::default() };
        let mut strip = Strip::new(&mut container, String::new()).unwrap();
        strip.backgrounds = vec![Picture::Ready(500), Picture::Waiting, Picture::Missing];
        assert_eq!(strip.placed().map(|(_, at, _)| at).collect::<Vec<_>>(), [0, 500, 1140]);
        assert_eq!(strip.covering(0).map(|(index, _)| index).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(strip.covering(7).map(|(index, _)| index).collect::<Vec<_>>(), [1, 2]);
    }
}
