use ahash::AHashMap;
use assets::gamedata::Variables;
use proto::messages::CampaignCalendar;
use render::Quad;
use ui::animation::Wiggle;
use ui::layout::Node;
use ui::window::Window;

use super::days::{DayState, Rail};
use super::shade::Shade;
use crate::content::localization::Params;
use crate::host::{Frame, State};
use crate::imaging::furni_image::thumbnail;
use crate::windows::{WindowPainter, autosize, modal};

const VIEW: &str = "campaign_calendar";
const MARGIN: i32 = 75;
const MODERATOR: i32 = 5;
const LIST: &str = "calendar_itemlist";
const SLOT: &str = "btn_slot";
const PRESENT: &str = "btn_present";
const BACK: &str = "btn_back";
const FORWARD: &str = "btn_forward";
const FORCE: &str = "btn_force_open";
const DAY_PREFIX: &str = "day:";
const PICTURE_PREFIX: &str = "reward:";
const DOOR: &str = "bitmap_bg";
const OPENED: &str = "bitmap_opened_bg";
const ICON: &str = "bitmap_icon";
const PICTURE: &str = "bitmap_icon2";
const LOCK: &str = "bitmap_lock";
const CLOSED_IMAGE: &str = "campaign_calendar_day_generic_button";
const ACTIVATED_IMAGE: &str = "campaign_calendar_day_generic_activated";
const REWARD_TOP: i32 = -6;
const SHADES: [(&str, (f64, f64)); 2] = [("gradient1", (0.6, 0.2)), ("gradient2", (0.2, 0.6))];
const HEADING_KEY: &str = "campaign.calendar.heading.day";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    Image(String),
    Furni(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Back,
    Forward,
    Force,
    Day(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wiggling {
    Door,
    Reward,
}

struct Reward {
    picture: Picture,
    name: String,
    quads: Vec<Quad>,
}

pub struct CalendarView {
    window: Window,
    slot: Node,
    looks: Vec<DayState>,
    rewards: AHashMap<i32, Reward>,
    rail: Rail,
    selected: i32,
    wiggles: Vec<(i32, Wiggling, Wiggle)>,
    shades: [Shade; 2],
    desktop: (i32, i32),
    unsettled: bool,
}

fn day_name(day: i32) -> String {
    format!("{DAY_PREFIX}{day}")
}

fn set_image(slot: &mut Node, name: &str, uri: &str) {
    if let Some(node) = slot.find_mut(name) {
        node.vars.insert("asset_uri".into(), uri.into());
    }
}

fn inside_ellipse((x, y): (f64, f64), (width, height): (f64, f64)) -> bool {
    (2.0 * x / width).powi(2) + (2.0 * y / height).powi(2) <= 1.0
}

impl CalendarView {
    pub fn open(state: &mut State, calendar: &CampaignCalendar) -> Option<Self> {
        let mut root = state.instantiate(VIEW)?;
        let list = root.find_mut(LIST)?;
        let slot = list.children.iter().find(|child| &*child.name == SLOT)?.clone();
        let gap = list.var("spacing").and_then(|gap| gap.parse().ok()).unwrap_or(0);
        let rail = Rail { item: slot.rect.w, gap, count: calendar.days, width: list.rect.w };
        list.kind = "container".into();
        list.children.clear();
        let mut view = Self {
            window: modal::window(root),
            slot,
            looks: (0..calendar.days).map(|day| DayState::of(calendar, day)).collect(),
            rewards: AHashMap::new(),
            rail,
            selected: -1,
            wiggles: Vec::new(),
            shades: SHADES.map(|(name, alphas)| Shade::new(name, alphas)),
            desktop: (0, 0),
            unsettled: true,
        };
        view.drop_missing_images(state);
        if state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR) {
            view.window.show(FORCE, true);
        }
        view.resize(state.screen.size());
        Some(view)
    }

    fn drop_missing_images(&mut self, state: &State) {
        fn clear(node: &mut Node, known: &impl Fn(&str) -> bool) {
            if node.var("asset_uri").is_some_and(|uri| !uri.is_empty() && !known(uri)) {
                node.vars.insert("asset_uri".into(), "".into());
            }
            node.children.iter_mut().for_each(|child| clear(child, known));
        }
        let Some(boot) = state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        clear(&mut self.window.root, &|uri| ui.url(uri).is_some() || ui.sprite(uri).is_some());
    }

    fn resize(&mut self, desktop: (i32, i32)) {
        self.desktop = desktop;
        let width = self.rail.fitting(desktop.0 - 2 * MARGIN);
        let Some(dialog) = modal::dialog_mut(&mut self.window) else { return };
        let height = dialog.rect.h;
        dialog.resize(width, height);
        self.rail.width = dialog.find(LIST).map_or(width, |list| list.rect.w);
        let content = self.content_width();
        let margin = self.window.node_mut(BACK).map_or(0, |back| back.rect.x);
        if let Some(forward) = self.window.node_mut(FORWARD) {
            forward.rect.x = content - margin - forward.rect.w;
        }
        modal::fit(&mut self.window, desktop);
    }

    fn content_width(&self) -> i32 {
        modal::dialog(&self.window).and_then(|dialog| dialog.find_tag("_CONTENT")).map_or(self.rail.width, |content| content.rect.w)
    }

    pub fn selected(&self) -> i32 {
        self.selected
    }

    pub fn select(&mut self, texts: &Variables, calendar: &CampaignCalendar, day: i32) {
        if day < 0 || day >= calendar.days {
            return;
        }
        self.selected = day;
        let state = DayState::of(calendar, day);
        if state == DayState::Available {
            self.wiggle(day, Wiggling::Door);
        }
        self.place_days();
        let heading = texts.get(HEADING_KEY).unwrap_or_default().fill_param("number", &(day + 1).to_string());
        self.write(heading, texts.get(state.text_key()).unwrap_or_default());
        self.window.enable(FORCE, state != DayState::Unlocked);
    }

    fn write(&mut self, heading: String, body: String) {
        self.window.caption("info_heading", heading);
        self.window.caption("info_body", body);
        self.unsettled = true;
    }

    fn place_days(&mut self) {
        let content = self.content_width();
        let scroll = self.rail.scroll(self.selected, content);
        let days: Vec<Node> = self
            .rail
            .shown(scroll)
            .map(|day| {
                let mut slot = self.day(day);
                slot.rect.x = self.rail.left_of(day) - scroll;
                slot
            })
            .collect();
        let Some(list) = self.window.node_mut(LIST) else { return };
        list.children = days;
        let height = list.rect.h;
        let left = (self.rail.length(self.selected) - scroll).max(1);
        let right = (content - (left + self.rail.item + self.rail.gap)).max(1);
        for ((shade, (name, _)), (x, width)) in self.shades.iter_mut().zip(SHADES).zip([(0, left), (content - right, right)]) {
            shade.resize(width, height);
            if let Some(node) = self.window.root.find_mut(name) {
                (node.rect.x, node.rect.w) = (x, width);
            }
        }
        self.apply_wiggles();
    }

    fn look(&self, day: i32) -> DayState {
        usize::try_from(day).ok().and_then(|day| self.looks.get(day)).copied().unwrap_or(DayState::Future)
    }

    fn day(&self, day: i32) -> Node {
        let mut slot = self.slot.clone();
        slot.name = day_name(day).into();
        let look = self.look(day);
        let reward = self.rewards.get(&day);
        let opened = look == DayState::Unlocked || reward.is_some();
        set_image(&mut slot, DOOR, if opened { ACTIVATED_IMAGE } else { CLOSED_IMAGE });
        if let Some(node) = slot.find_mut(OPENED) {
            node.visible = opened;
        }
        if !look.is_locked() {
            set_image(&mut slot, LOCK, "");
        }
        if let Some(node) = slot.find_mut(PICTURE) {
            node.visible = reward.is_some_and(|reward| matches!(reward.picture, Picture::Furni(_)));
            if let Some(reward) = reward {
                node.name = reward.name.as_str().into();
                node.rect.y = REWARD_TOP;
            }
        }
        if let Some(Reward { picture, .. }) = reward {
            set_image(&mut slot, ICON, if let Picture::Image(uri) = picture { uri } else { "" });
            if let Some(node) = slot.find_mut(ICON) {
                node.rect.y = REWARD_TOP;
            }
        }
        slot
    }

    pub fn receive(&mut self, heading: String, product: &str, picture: Option<Picture>) {
        self.write(heading, product.to_owned());
        let Some(picture) = picture else { return };
        let day = self.selected;
        self.rewards.insert(day, Reward { picture, name: format!("{PICTURE_PREFIX}{day}"), quads: Vec::new() });
        self.wiggle(day, Wiggling::Reward);
        self.place_days();
    }

    fn wiggle(&mut self, day: i32, part: Wiggling) {
        self.wiggles.retain(|(known, wiggling, _)| (*known, *wiggling) != (day, part));
        self.wiggles.push((day, part, Wiggle::default()));
    }

    fn apply_wiggles(&mut self) {
        for (day, part, wiggle) in &self.wiggles {
            let Some(slot) = self.window.root.find_mut(&day_name(*day)).and_then(|slot| slot.find_mut(PRESENT)) else { continue };
            for node in &mut slot.children {
                match part {
                    Wiggling::Door if &*node.name == DOOR => node.rect.y = wiggle.offset(),
                    Wiggling::Reward if &*node.name == ICON || node.name.starts_with(PICTURE_PREFIX) => {
                        node.rect.y = REWARD_TOP + wiggle.offset();
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn update(&mut self, elapsed_ms: f64) {
        let mut moved = false;
        for (_, _, wiggle) in &mut self.wiggles {
            moved |= wiggle.advance(elapsed_ms);
        }
        if moved {
            self.apply_wiggles();
        }
        self.wiggles.retain(|(_, _, wiggle)| !wiggle.is_over());
    }

    fn on_present(&self, state: &State, day: i32, (x, y): (i32, i32)) -> bool {
        let Some(area) = self.window.rect_at(&[&day_name(day), PRESENT]) else { return false };
        let opened = self.look(day) == DayState::Unlocked || self.rewards.contains_key(&day);
        let Some(image) = state.assets.peek_image(if opened { ACTIVATED_IMAGE } else { CLOSED_IMAGE }) else { return false };
        let from_centre = (f64::from(2 * (x - area.x) - area.w) / 2.0, f64::from(2 * (y - area.y) - area.h) / 2.0);
        inside_ellipse(from_centre, (f64::from(image.w), f64::from(image.h)))
    }

    pub fn press(&self, state: &State, x: i32, y: i32) -> Option<Click> {
        if !self.window.accepts(&state.ui, x, y) || self.window.is_disabled_at(x, y) {
            return None;
        }
        let path = self.window.hit(x, y)?;
        let has = |name: &str| path.iter().any(|part| part == name);
        if has("header_button_close") {
            return Some(Click::Close);
        }
        if let Some((_, click)) =
            [(BACK, Click::Back), (FORWARD, Click::Forward), (FORCE, Click::Force)].into_iter().find(|(name, _)| has(name))
        {
            return Some(click);
        }
        let day = path.iter().find_map(|name| name.strip_prefix(DAY_PREFIX)?.parse().ok())?;
        (has(PRESENT) && self.on_present(state, day, (x, y))).then_some(Click::Day(day))
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.window.hover(x, y, false);
    }

    pub fn needs_resize(&self, state: &State) -> bool {
        self.desktop != state.screen.size()
    }

    pub fn follow_desktop(&mut self, state: &State) {
        self.resize(state.screen.size());
    }

    pub fn close(&mut self, state: &mut State) {
        for shade in &mut self.shades {
            shade.clear(&mut state.assets);
        }
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame) {
        let Some(boot) = state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if std::mem::take(&mut self.unsettled) {
            autosize(&mut self.window, ui, &mut state.text);
        }
        for shade in &mut self.shades {
            shade.draw(&mut state.assets);
        }
        for reward in self.rewards.values_mut() {
            if let Picture::Furni(class) = &reward.picture {
                let centre = [self.slot.find(PICTURE).map_or(0.0, |node| node.rect.w as f32 / 2.0); 2];
                reward.quads.clear();
                thumbnail(&mut state.assets, &boot.gamedata, class, centre, &mut reward.quads);
            }
        }
        let shades = self.shades.iter().zip(SHADES).map(|(shade, (name, _))| (name, shade.quads()));
        let rewards = self.rewards.values().map(|reward| (reward.name.as_str(), reward.quads.as_slice()));
        let bitmaps: Vec<(&str, &[Quad])> = shades.chain(rewards).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut self.window, &mut state.ui);
        state.ui.activate(self.window.id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_round_door_takes_the_press() {
        let door = (132.0, 132.0);
        assert!(inside_ellipse((0.0, 60.0), door));
        assert!(!inside_ellipse((60.0, 60.0), door));
    }
}
