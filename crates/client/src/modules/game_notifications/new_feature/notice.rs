use proto::messages::SecondsUntil;
use ui::window::Window;

use super::feature::{Feature, Look};
use super::shade;
use crate::engine::extensions::Extension;
use crate::host::{Ctx, Event, Frame, State};
use crate::widgets::countdown;
use crate::windows::extension_panel::ExtensionPanel;
use crate::windows::link_color;

const DESCRIPTION: &str = "desc";
const PICTURE: &str = "static_bitmap";
const BORDER: &str = "border";
const OPEN: &str = "open_button";
const MAIN: &str = "main_region";
const CANCEL: &str = "cancel_link_region";
const CANCEL_LINK: &str = "cancel_link";
const COUNTDOWN: &str = "countdown_widget";
const OPAQUE: u32 = 0xff00_0000;
const AUTO_OPEN_DELAY: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Open,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    Waiting,
    Ready,
    Expired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoOpen {
    Off,
    Asked,
    Pending,
}

pub struct Notice {
    pub feature: Feature,
    pub index: usize,
    pub claiming: bool,
    pub asking: bool,
    bar: Option<ExtensionPanel>,
    awaits_expiry: bool,
    awaits_count: bool,
    expires_at: Option<f64>,
    count: i32,
    auto_open: AutoOpen,
    in_hotel_view: f32,
}

fn click(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        OPEN | MAIN => Some(Click::Open),
        CANCEL | CANCEL_LINK => Some(Click::Cancel),
        _ => None,
    })
}

fn color(window: &mut Window, feature: &Feature) {
    let node = match window.root.find_mut(BORDER) {
        Some(border) => Some(border),
        None => Some(&mut *window.root),
    };
    if let Some(node) = node {
        node.color = Some(OPAQUE | feature.color);
    }
    if let Some(button) = window.node_mut(OPEN) {
        button.colorize(OPAQUE | shade::button(feature.color));
    }
}

impl Notice {
    pub fn new(feature: Feature, index: usize) -> Self {
        Self {
            awaits_expiry: feature.expiry.is_some(),
            awaits_count: feature.count_down_to.is_some(),
            feature,
            index,
            claiming: false,
            asking: false,
            bar: None,
            expires_at: None,
            count: 0,
            auto_open: AutoOpen::Off,
            in_hotel_view: 0.0,
        }
    }

    pub fn timing(&self) -> Timing {
        if self.awaits_expiry || self.awaits_count { Timing::Waiting } else { Timing::Ready }
    }

    pub fn time(&mut self, answer: &SecondsUntil, now: f64) -> Timing {
        if self.awaits_expiry && self.feature.expiry.as_deref() == Some(&*answer.time) {
            self.awaits_expiry = false;
            if answer.seconds <= 0 {
                return Timing::Expired;
            }
            self.expires_at = self.feature.claim().is_some().then(|| now + f64::from(answer.seconds));
        }
        if self.awaits_count && self.feature.count_down_to.as_deref() == Some(&*answer.time) {
            self.awaits_count = false;
            self.count = answer.seconds.max(0);
        }
        self.timing()
    }

    pub fn has_expired(&self, now: f64) -> bool {
        self.expires_at.is_some_and(|at| now >= at)
    }

    pub fn show(&mut self, ctx: &mut Ctx) {
        let Some(mut bar) = ExtensionPanel::open(ctx, self.feature.look.view(), Extension::NewFeature(self.index)) else { return };
        let panel = &mut bar.panel;
        panel.caption(DESCRIPTION, self.feature.text(ctx.state));
        panel.image(PICTURE, self.feature.image.as_str());
        color(&mut panel.window, &self.feature);
        if self.feature.look == Look::Countdown {
            panel.show(CANCEL, true);
            panel.count_down(COUNTDOWN, countdown::DIGITS, self.count, ctx.time());
        }
        self.bar = Some(bar);
    }

    pub fn ask_auto_open(&mut self) {
        self.auto_open = AutoOpen::Asked;
    }

    pub fn auto_open_answer(&mut self, claimed: bool) {
        if self.auto_open == AutoOpen::Asked {
            self.auto_open = if claimed { AutoOpen::Off } else { AutoOpen::Pending };
        }
    }

    pub fn opened(&mut self) {
        self.stop_auto_open();
        if let Some(bar) = self.bar.as_mut() {
            bar.panel.show(CANCEL, true);
        }
    }

    pub fn stop_auto_open(&mut self) {
        self.auto_open = AutoOpen::Off;
    }

    pub fn opens_by_itself(&mut self, state: &State, dt: f32) -> bool {
        if self.auto_open != AutoOpen::Pending {
            return false;
        }
        self.in_hotel_view = if state.room.is_some() { 0.0 } else { self.in_hotel_view + dt };
        self.in_hotel_view >= AUTO_OPEN_DELAY
    }

    pub fn close(self, state: &mut State) {
        if let Some(bar) = self.bar {
            bar.close(state);
        }
    }

    pub fn event(&mut self, state: &State, event: &Event) -> Option<Click> {
        let panel = &mut self.bar.as_mut()?.panel;
        if let Event::LanguageChanged = event {
            panel.caption(DESCRIPTION, self.feature.text(state));
            return None;
        }
        if let Event::Hover { x, y } = *event {
            let (region, label) = if self.feature.look == Look::Normal { (CANCEL, CANCEL_LINK) } else { (MAIN, DESCRIPTION) };
            link_color::hover(&mut panel.window, region, label, (x as i32, y as i32));
        }
        click(&panel.clicked(&state.ui, event)?)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        if let Some(bar) = self.bar.as_mut() {
            bar.panel.tick(ctx.state, now);
            bar.draw(ctx, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assets::gamedata::Variables;

    fn notice(lines: &str) -> Notice {
        let variables = Variables::parse(&format!("notifications.new_feature.active=a\n{lines}"));
        Notice::new(Feature::active(&variables).remove(0), 0)
    }

    fn answer(time: &str, seconds: i32) -> SecondsUntil {
        SecondsUntil { time: time.into(), seconds }
    }

    #[test]
    fn a_notice_waits_for_its_dates() {
        let lines = "notifications.new_feature.type.a=countdown\nnotifications.new_feature.expiry.a=late\nnotifications.new_feature.count_down_to.a=soon";
        let mut waiting = notice(lines);
        assert_eq!(waiting.time(&answer("other", 0), 0.0), Timing::Waiting);
        assert_eq!(waiting.time(&answer("soon", -4), 0.0), Timing::Waiting);
        assert_eq!((waiting.time(&answer("late", 9), 0.0), waiting.count), (Timing::Ready, 0));
        assert!(!waiting.has_expired(50.0));
        assert_eq!(notice(lines).time(&answer("late", 0), 0.0), Timing::Expired);
        assert_eq!(notice("").timing(), Timing::Ready);
    }

    #[test]
    fn a_claim_leaves_when_it_expires() {
        let mut claim = notice("notifications.new_feature.expiry.a=late\nnotifications.new_feature.internal_link.a=claim_product/open/pet");
        assert_eq!(claim.time(&answer("late", 30), 10.0), Timing::Ready);
        assert!(!claim.has_expired(39.0) && claim.has_expired(40.0));
    }

    #[test]
    fn the_innermost_button_wins() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(click(&path(&["main_region", "border"])), Some(Click::Open));
        assert_eq!(click(&path(&["main_region", "border", "cancel_link_region"])), Some(Click::Cancel));
        assert_eq!(click(&path(&["root", "open_button"])), Some(Click::Open));
        assert_eq!(click(&path(&["root"])), None);
    }
}
