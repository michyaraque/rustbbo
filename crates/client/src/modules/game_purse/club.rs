use assets::gamedata::Variables;
use ui::animation::motion::drop_bounce;
use ui::window::Window;

use crate::modules::game_messenger::time::friendly_text;
use crate::session::club::{ClubLevel, Subscription};

const JOIN: &str = "purse.clubdays.zero.amount.text";
const JOIN_DEFAULT: &str = "Get";
const DAYS: &str = "days";
const BUTTON: &str = "hc_join_button";
const SHORT: &str = ".short";
const FRIENDLY_THRESHOLD: f64 = 3.0;
const MINUTES_PER_DAY: i32 = 1440;
const SECONDS_PER_MINUTE: f64 = 60.0;
const SECONDS_PER_DAY: f64 = 86_400.0;
const BOUNCE_SECONDS: f32 = 0.9;
const BOUNCE_HEIGHT: f32 = 16.0;

#[derive(Debug, Default)]
pub struct ClubArea {
    text: String,
    bounce: Option<Bounce>,
}

#[derive(Debug, Clone, Copy)]
struct Bounce {
    elapsed: f32,
    rest: i32,
}

fn time_left(texts: &Variables, membership: &Subscription, now: f64) -> String {
    if membership.level() == ClubLevel::None {
        return texts.get(JOIN).unwrap_or_else(|| JOIN_DEFAULT.into());
    }
    let minutes = membership.minutes_until_expiration(now);
    let seconds = if minutes < MINUTES_PER_DAY {
        f64::from(minutes) * SECONDS_PER_MINUTE
    } else {
        f64::from(membership.days_left()) * SECONDS_PER_DAY
    };
    friendly_text(|key| texts.get(key), seconds, SHORT, FRIENDLY_THRESHOLD)
}

impl ClubArea {
    pub fn changed(&mut self, window: &mut Window, texts: &Variables, membership: &Subscription, now: f64) {
        self.text = time_left(texts, membership, now);
        if membership.level() != ClubLevel::None
            && self.bounce.is_none()
            && let Some(button) = window.node_mut(BUTTON)
        {
            self.bounce = Some(Bounce { elapsed: 0.0, rest: button.rect.y });
        }
    }

    pub fn show(&self, window: &mut Window) {
        window.caption(DAYS, self.text.as_str());
    }

    pub fn animate(&mut self, window: &mut Window, dt: f32) {
        let Some(bounce) = self.bounce.as_mut() else { return };
        let Some(button) = window.node_mut(BUTTON) else { return };
        bounce.elapsed += dt;
        if bounce.elapsed >= BOUNCE_SECONDS {
            button.rect.y = bounce.rest;
            self.bounce = None;
        } else {
            button.rect.y = bounce.rest + drop_bounce(BOUNCE_HEIGHT, bounce.elapsed / BOUNCE_SECONDS).round() as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::SubscriptionInfo;
    use ui::layout::Node;

    use super::*;
    use crate::session::club::{Club, PRODUCT};

    fn membership(days: i32, minutes: i32) -> Subscription {
        let mut club = Club::default();
        club.update(
            &SubscriptionInfo {
                product: PRODUCT.into(),
                days_to_period_end: days,
                vip: true,
                minutes_until_expiration: minutes,
                ..SubscriptionInfo::default()
            },
            0.0,
        );
        club.membership
    }

    #[test]
    fn the_last_day_is_told_in_minutes_or_hours() {
        let texts = Variables::parse(
            "friendlytime.days.short=%amount% d\nfriendlytime.hours.short=%amount% h\nfriendlytime.minutes.short=%amount% min\npurse.clubdays.zero.amount.text=Join",
        );
        assert_eq!(time_left(&texts, &membership(12, 17_280), 0.0), "12 d");
        assert_eq!(time_left(&texts, &membership(1, 1200), 0.0), "20 h");
        assert_eq!(time_left(&texts, &membership(1, 90), 0.0), "90 min");
        assert_eq!(time_left(&texts, &membership(0, 0), 0.0), "Join");
        assert_eq!(time_left(&Variables::default(), &membership(0, 0), 0.0), JOIN_DEFAULT);
    }

    #[test]
    fn the_button_drops_back_to_its_place() {
        let button = Node { name: BUTTON.into(), rect: ui::skin::Rect::new(64, 8, 101, 26), ..Node::default() };
        let mut window = Window::new(Node { children: vec![button], ..Node::default() });
        let mut area = ClubArea::default();
        area.changed(&mut window, &Variables::default(), &membership(12, 17_280), 0.0);
        area.animate(&mut window, 0.0);
        assert_eq!(window.root.children[0].rect.y, -8);
        area.animate(&mut window, 1.0);
        assert_eq!(window.root.children[0].rect.y, 8);
        area.changed(&mut window, &Variables::default(), &membership(0, 0), 0.0);
        area.animate(&mut window, 0.1);
        assert_eq!(window.root.children[0].rect.y, 8);
    }
}
