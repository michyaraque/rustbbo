use proto::messages::CommunityGoal;
use ui::layout::Node;

use crate::imaging::likeness::Cut;
use crate::modules::game_hotel_view::kit::{Kit, caption, colorize, image, show};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply};
use crate::modules::game_hotel_view::portraits::{SOUTH_EAST, Seat, Who, head};

const TEXTS: &str = "landing.view.competition.prizes";
const PORTRAIT: &str = "avatar_image";
const RANKS: usize = 3;
const CAPTIONS: [(&str, &str); 7] = [
    ("caption_txt", "caption"),
    ("info_txt", "info"),
    ("reward_name_txt", "rewardname"),
    ("reward_info_txt", "rewardinfo"),
    ("rank_1_txt", "rank1"),
    ("rank_2_txt", "rank2"),
    ("rank_3_txt", "rank3"),
];

pub struct Prizes {
    node: Node,
    goal: Option<CommunityGoal>,
    seats: [Seat; 1],
    stale: bool,
}

fn rank_span(limits: &[i32], rank: usize) -> (i32, i32) {
    let sum = |count: usize| limits.iter().take(count).fold(0i32, |sum, limit| sum.saturating_add(*limit));
    (sum(rank - 1).saturating_add(1), sum(rank))
}

fn own_rank(goal: &CommunityGoal) -> &'static str {
    match goal {
        CommunityGoal { expired: true, .. } => "yourfinalrank",
        CommunityGoal { personal_rank: 1.., .. } => "yourrank",
        _ => "youarenotranked",
    }
}

impl Prizes {
    pub fn build(kit: &mut Kit) -> Option<Self> {
        let mut node = kit.widget("achievement_competition_prizes")?;
        colorize(&mut node, &kit.config.common);
        node.visible = false;
        let slot: Box<str> = format!("{}_portrait", node.name).into();
        if let Some(canvas) = node.find_mut(PORTRAIT) {
            canvas.name.clone_from(&slot);
        }
        let seats = [Seat::new(slot, Who::Me, head(SOUTH_EAST), Cut::Cropped)];
        Some(Self { node: kit.autosize(node), goal: None, seats, stale: false })
    }

    fn write(&mut self, kit: &Kit, goal: &CommunityGoal) {
        let node = &mut self.node;
        let text = |part: &str| kit.localize(&format!("{TEXTS}.{}.{part}", goal.code));
        for rank in 1..=RANKS {
            let (start, end) = rank_span(&goal.reward_user_limits, rank);
            let key = format!("{TEXTS}.{}", if start == end { "rank" } else { "ranks" });
            let span = kit.text_with(&key, &[("start", &start.to_string()), ("end", &end.to_string())]);
            caption(node, &format!("rank_{rank}_info_txt"), span);
        }
        for (name, part) in CAPTIONS {
            caption(node, name, text(part));
        }
        let ranked = goal.personal_rank > 0;
        show(node, "user_rank_border", !goal.expired || ranked);
        let rank = kit.text_with(&format!("{TEXTS}.{}", own_rank(goal)), &[("rank", &goal.personal_rank.to_string())]);
        caption(node, "user_rank_txt", rank);
        show(node, "user_rank_info_txt", !goal.expired);
        let info = if ranked {
            kit.text_with(&format!("{TEXTS}.{}.yourrankinfo", goal.code), &[("points", &goal.personal_score.to_string())])
        } else {
            text("youarenotrankedinfo")
        };
        caption(node, "user_rank_info_txt", info);
        image(node, "reward_image", format!("${{image.library.url}}reception/{}Reward.png", goal.code));
    }
}

impl Live for Prizes {
    fn node(&self) -> &Node {
        &self.node
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::Goal(goal) = reply {
            self.goal = Some(goal.clone());
            self.stale = true;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let Some(goal) = self.goal.take_if(|_| std::mem::take(&mut self.stale)) else { return false };
        self.write(kit, &goal);
        self.goal = Some(goal);
        self.node.visible = true;
        self.node = kit.autosize(std::mem::take(&mut self.node));
        true
    }

    fn seats(&mut self) -> &mut [Seat] {
        &mut self.seats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prize_starts_after_the_ranks_of_the_better_ones() {
        let limits = [1, 9, 90];
        assert_eq!([1, 2, 3].map(|rank| rank_span(&limits, rank)), [(1, 1), (2, 10), (11, 100)]);
        assert_eq!(rank_span(&[], 2), (1, 0));
    }

    #[test]
    fn the_own_rank_depends_on_the_goal_and_the_place() {
        let goal = |expired: bool, personal_rank: i32| CommunityGoal { expired, personal_rank, ..CommunityGoal::default() };
        assert_eq!(own_rank(&goal(true, 0)), "yourfinalrank");
        assert_eq!(own_rank(&goal(false, 4)), "yourrank");
        assert_eq!(own_rank(&goal(false, 0)), "youarenotranked");
    }
}
