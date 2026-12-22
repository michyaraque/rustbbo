use proto::messages::CommunityGoal;
use ui::layout::Node;

use super::needle::{GoalMode, Meter};
use crate::modules::game_hotel_view::kit::{Action, Kit, caption, colorize, image, position_after_and_stretch, show};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request, named};
use crate::windows::text_height;

const CATALOG_BUTTON: &str = "community_catalog_button";
const VOTE_BUTTONS: [(&str, &str); 2] = [
    ("community_vote_one_button", "landing.view.vote_one_button.text"),
    ("community_vote_two_button", "landing.view.vote_two_button.text"),
];
const CAPTIONS: [(&str, &str); 4] = [
    ("community_title", "landing.view.community.headline"),
    ("goal_caption", "landing.view.community.caption"),
    ("goal_info", INFO_KEY),
    (CATALOG_BUTTON, "landing.view.community_catalog_button.text"),
];
const INFO_KEY: &str = "landing.view.community.info";
const STATUS: &str = "community_total_status";
const STATUS_KEY: &str = "landing.view.community.meter";
const INFO: &str = "goal_info";
const INFO_PADDING: i32 = 6;
const NEEDLE: &str = "meter_needle";
const NEEDLE_ASSET: &str = "landing_view_needle_meter_needle";
const INTERACTIVE: &str = "landing.view.community.interactive";
const TARGET: &str = "landing.view.community.catalog.target";
const LEVELS: usize = 3;

pub struct GoalWidget {
    mode: GoalMode,
    node: Node,
    goal: Option<CommunityGoal>,
    campaign: Option<String>,
    target: String,
    requested: bool,
    stale: bool,
    rearrange: bool,
    since: f64,
    meter: Option<Meter>,
    settled: bool,
}

fn campaign_image(uri: &str, code: &str) -> Option<String> {
    uri.find(".png").map(|at| format!("{}_{code}.png", &uri[..at]))
}

fn show_meter(node: &mut Node, meter: Meter) {
    for level in 1..=LEVELS {
        let reached = level <= meter.levels;
        show(node, &format!("meter_level_{level}"), reached);
        show(node, &format!("meter_level_{level}_icon"), reached);
        show(node, &format!("meter_level_{level}_icon_locked"), !reached);
    }
    image(node, NEEDLE, format!("{NEEDLE_ASSET}{}", meter.frame));
}

impl GoalWidget {
    pub fn build(kit: &mut Kit, mode: GoalMode) -> Option<Self> {
        let mut node = kit.widget(if mode == GoalMode::Vote { "community_goal_voting" } else { "community_goal" })?;
        if mode != GoalMode::Vote {
            show(&mut node, CATALOG_BUTTON, kit.flag(INTERACTIVE));
        }
        if mode != GoalMode::Levels {
            show(&mut node, STATUS, false);
        }
        colorize(&mut node, &kit.config.common);
        let mut node = kit.autosize(node);
        position_after_and_stretch(&mut node, "community_title", "hdr_line");
        node.visible = false;
        Some(Self {
            mode,
            node,
            goal: None,
            campaign: None,
            target: kit.property(TARGET),
            requested: false,
            stale: false,
            rearrange: false,
            since: 0.0,
            meter: None,
            settled: true,
        })
    }

    fn start_campaign(&mut self, kit: &Kit, code: &str) {
        for level in 0..=LEVELS {
            for suffix in ["", "_icon", "_icon_locked"] {
                if let Some(picture) = self.node.find_mut(&format!("meter_level_{level}{suffix}"))
                    && let Some(uri) = picture.var("asset_uri").and_then(|uri| campaign_image(uri, code))
                {
                    picture.vars.insert("asset_uri".into(), uri.into());
                }
            }
        }
        for (name, key) in CAPTIONS {
            caption(&mut self.node, name, kit.localize(&format!("{key}.{code}")));
        }
    }

    fn write(&mut self, kit: &mut Kit) {
        let Some(goal) = self.goal.take() else { return };
        if self.campaign.is_none() {
            self.start_campaign(kit, &goal.code);
            self.campaign = Some(goal.code.clone());
        }
        for level in 1..=LEVELS {
            for suffix in ["", "_icon", "_icon_locked"] {
                show(&mut self.node, &format!("meter_level_{level}{suffix}"), false);
            }
        }
        let total = goal.total_score.to_string();
        let status = kit.text_with(&format!("{STATUS_KEY}.{}", goal.code), &[("totalAmount", &total)]);
        caption(&mut self.node, STATUS, status);
        if self.mode == GoalMode::Vote {
            for (name, key) in VOTE_BUTTONS {
                caption(&mut self.node, name, kit.localize(&format!("{key}.{}", goal.code)));
            }
        }
        if let Some(info) = self.node.find_mut(INFO) {
            info.rect.h = text_height(kit.ui, kit.text, info) + INFO_PADDING;
        }
        self.node.visible = true;
        self.node = kit.autosize(std::mem::take(&mut self.node));
        self.goal = Some(goal);
    }

    fn show_votes(&mut self, visible: bool) {
        if self.mode == GoalMode::Vote {
            for (name, _) in VOTE_BUTTONS {
                show(&mut self.node, name, visible);
            }
            self.rearrange = true;
        }
    }
}

impl Live for GoalWidget {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        if !self.requested {
            self.requested = true;
            out.push(Request::Goal);
        }
        self.stale = self.goal.is_some();
        if let Some(goal) = &self.goal {
            self.show_votes(goal.personal_score == 0);
        }
    }

    fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        match reply {
            Reply::Goal(goal) => {
                self.goal = Some(goal.clone());
                self.requested = false;
                self.stale = true;
                self.since = out.now;
                self.meter = None;
                self.settled = false;
            }
            Reply::VoteReceived => self.show_votes(false),
            _ => {}
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let mut changed = std::mem::take(&mut self.stale);
        if changed {
            self.write(kit);
            match self.meter.filter(|_| self.mode != GoalMode::Levels) {
                Some(meter) => show_meter(&mut self.node, meter),
                None => self.meter = None,
            }
        }
        if std::mem::take(&mut self.rearrange) && !changed {
            self.node = kit.autosize(std::mem::take(&mut self.node));
            changed = true;
        }
        let Some(goal) = self.goal.as_ref().filter(|_| !self.settled) else { return changed };
        let elapsed = kit.now - self.since;
        self.settled = self.mode.is_settled(elapsed);
        let meter = self.mode.meter(goal, elapsed);
        if let Some(shown) = meter.filter(|_| meter != self.meter) {
            show_meter(&mut self.node, shown);
            self.meter = meter;
            changed = true;
        }
        changed
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        if named(path, CATALOG_BUTTON) && !self.target.is_empty() {
            out.perform(Action::Catalog(self.target.clone()));
        }
        for (option, (name, _)) in (1..).zip(VOTE_BUTTONS) {
            if named(path, name) {
                self.show_votes(false);
                out.push(Request::Vote(option));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_with_a_file_get_the_campaign() {
        assert_eq!(
            campaign_image("${image.library.url}reception/meter_level_1.png", "x").as_deref(),
            Some("${image.library.url}reception/meter_level_1_x.png")
        );
        assert_eq!(campaign_image("", "x"), None);
    }
}
