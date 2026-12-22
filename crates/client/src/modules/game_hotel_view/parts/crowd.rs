use proto::messages::{ConcurrentUsersGoal, ConcurrentUsersState};
use ui::layout::Node;

use crate::modules::game_hotel_view::config::parse_int;
use crate::modules::game_hotel_view::kit::{Kit, caption, colorize, image, set_image, show};
use crate::modules::game_hotel_view::live::{Headings, Live, Outbox, Reply, Request, named};

const ACTIVE: &str = "state.active";
const ACHIEVED: &str = "state.achieved";
const BUTTON: &str = "action_button";
const TEXTS: &str = "landing.view.concurrentusers";
const DOMAIN: &str = "landing.view.hotel.domain";
const SUCCESS: &str = ".success";
const DEFAULT_BADGE: &str = "ConcurrentUsersReward";
const POLL: f64 = 5.0;
const EMPTIEST: i64 = 20;
const FULLEST: i64 = 100;

fn meter_image(goal: &ConcurrentUsersGoal) -> Option<String> {
    let total = i64::from(goal.goal);
    let percent = (total > 0).then(|| (i64::from(goal.user_count) * 100 / total).clamp(EMPTIEST, FULLEST))?;
    Some(format!("${{image.library.url}}reception/challenge_meter_{}.png", percent / 10 * 10))
}

pub struct CrowdMeter {
    node: Node,
    uri: String,
    fitted: bool,
    stale: bool,
}

impl CrowdMeter {
    pub fn build(kit: &mut Kit, params: &[&str]) -> Option<Self> {
        let param = |index: usize| params.get(index).copied().unwrap_or_default();
        let mut node = kit.widget("element_concurrentusersmeter")?;
        (node.rect.x, node.rect.y) = (parse_int(param(2)).unwrap_or(0), parse_int(param(3)).unwrap_or(0));
        set_image(&mut node, param(1));
        Some(Self { node, uri: param(1).to_owned(), fitted: false, stale: false })
    }
}

impl Live for CrowdMeter {
    fn node(&self) -> &Node {
        &self.node
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::ConcurrentUsers(goal) = reply
            && let Some(uri) = meter_image(goal).filter(|uri| *uri != self.uri)
        {
            set_image(&mut self.node, uri.as_str());
            self.uri = uri;
            (self.fitted, self.stale) = (false, true);
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        if !self.fitted
            && let Some(size) = kit.image_size(&self.uri)
        {
            (self.node.rect.w, self.node.rect.h) = size;
            (self.fitted, self.stale) = (true, true);
        }
        std::mem::take(&mut self.stale)
    }
}

pub struct CrowdInfo {
    node: Node,
    key: String,
    goal: ConcurrentUsersGoal,
    headings: Headings,
    ask_at: Option<f64>,
    stale: bool,
}

impl CrowdInfo {
    pub fn build(kit: &mut Kit, params: &[&str]) -> Option<Self> {
        let mut node = kit.widget("element_concurrentusersinfo")?;
        let badge = params.get(2).copied().unwrap_or(DEFAULT_BADGE);
        image(&mut node, "badge_image", format!("${{image.library.url}}album1584/{badge}.png"));
        colorize(&mut node, &kit.config.common);
        Some(Self {
            node,
            key: params.get(1).copied().unwrap_or_default().to_owned(),
            goal: ConcurrentUsersGoal { state: None, user_count: -1, goal: -1 },
            headings: Headings::default(),
            ask_at: Some(kit.now + POLL),
            stale: true,
        })
    }

    fn write(&mut self, kit: &mut Kit) {
        let (count, goal) = (self.goal.user_count.to_string(), self.goal.goal.to_string());
        let counts = [("userCount", count.as_str()), ("userGoal", goal.as_str())];
        caption(&mut self.node, "users_desc", kit.text_with(&self.key, &counts));
        let achieved = matches!(self.goal.state, Some(ConcurrentUsersState::Redeem | ConcurrentUsersState::Rewarded));
        if self.goal.state.is_some() {
            show(&mut self.node, ACTIVE, !achieved);
            show(&mut self.node, ACHIEVED, achieved);
            show(&mut self.node, BUTTON, self.goal.state == Some(ConcurrentUsersState::Redeem));
        }
        self.headings = if achieved {
            Headings {
                caption: kit.localize(&format!("{TEXTS}.caption{SUCCESS}")),
                body: kit.localize(&format!("{TEXTS}.bodytext{SUCCESS}")),
            }
        } else {
            let domain = kit.localize(DOMAIN);
            Headings {
                caption: kit.localize(&format!("{TEXTS}.caption")),
                body: kit.text_with(&format!("{TEXTS}.bodytext"), &[counts[0], counts[1], ("domain", &domain)]),
            }
        };
        self.node = kit.autosize(std::mem::take(&mut self.node));
    }
}

impl Live for CrowdInfo {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        out.push(Request::ConcurrentUsers);
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::ConcurrentUsers(goal) = reply {
            self.goal = ConcurrentUsersGoal { state: goal.state.or(self.goal.state), ..*goal };
            if matches!(self.goal.state, Some(ConcurrentUsersState::Redeem | ConcurrentUsersState::Rewarded)) {
                self.ask_at = None;
            }
            self.stale = true;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, out: &mut Outbox) -> bool {
        if self.ask_at.is_some_and(|at| at <= kit.now) {
            self.ask_at = Some(kit.now + POLL);
            self.refresh(out);
        }
        let stale = std::mem::take(&mut self.stale);
        if stale {
            self.write(kit);
        }
        stale
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        if named(path, BUTTON) {
            out.push(Request::ConcurrentUsersReward);
            out.push(Request::ConcurrentUsers);
        }
    }

    fn overrides(&self) -> Option<Headings> {
        Some(self.headings.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_meter_fills_in_steps_of_ten_from_twenty() {
        let picture = |user_count: i32, goal: i32| meter_image(&ConcurrentUsersGoal { state: None, user_count, goal });
        let file = |percent: i32| Some(format!("${{image.library.url}}reception/challenge_meter_{percent}.png"));
        assert_eq!(picture(1, 100), file(20));
        assert_eq!(picture(79, 100), file(70));
        assert_eq!(picture(500, 100), file(100));
        assert_eq!(picture(5, 0), None);
    }
}
