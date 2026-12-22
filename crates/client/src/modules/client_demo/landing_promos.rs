use proto::messages::{ArticleLink, CommunityGoal, CommunityGoalHallOfFame, HallOfFameEntry, PromoArticle, QuestData};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 12] = [
    "GetCommunityGoalProgress",
    "GetCommunityGoalHallOfFame",
    "CommunityGoalVote",
    "GetDailyQuest",
    "CancelQuest",
    "GetCatalogPageWithEarliestExpiry",
    "GetLimitedOfferAppearingNext",
    "GetPromoArticles",
    "GetIsUserPartOfCompetition",
    "GetConcurrentUsersGoalProgress",
    "GetConcurrentUsersReward",
    "ForwardToASubmittableRoom",
];

const GOAL: &str = "26worldcup1";
const FIGURES: [(&str, &str); 6] = [
    ("DemoChampion", "hr-515-45.hd-600-1.ch-635-70.lg-716-66.sh-735-68"),
    ("DemoSecond", "hr-831-45.hd-180-1.ch-210-66.lg-270-82.sh-290-80"),
    ("DemoThird", "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62"),
    ("DemoFourth", "hr-515-33.hd-600-3.ch-630-92.lg-700-82.sh-725-62"),
    ("DemoFifth", "hr-100-61.hd-180-7.ch-215-92.lg-280-64.sh-300-91"),
    ("DemoSixth", "hr-890-35.hd-600-8.ch-822-73.lg-720-82.sh-740-62"),
];
const EASY_QUESTS: i32 = 3;
const HARD_QUESTS: i32 = 2;
const CAMPAIGN: (&str, &str) = ("2013CNY1", "1358933120103");
const EXPIRING_PAGE: &str = "gardening_set";
const HOUR: i32 = 3_600;
const REDEEM: i32 = 2;
const REWARDED: i32 = 3;

type Sent = Result<(), String>;

#[derive(Default)]
pub struct DemoPromos {
    voted: bool,
    accepted: bool,
    rewarded: bool,
    score: i32,
}

fn articles() -> [PromoArticle; 3] {
    let article = |id: i32, title: &str, link: ArticleLink, image: &str| PromoArticle {
        id,
        title: title.into(),
        body: "An invented piece of news, long enough to fill more than a single line of the demo hotel view.".into(),
        button: "Read more".into(),
        link,
        image: image.into(),
    };
    [
        article(1, "The demo hotel opens", ArticleLink::Client("catalog/open".into()), "web_promo_small/spromo_Chess_Bundle.png"),
        article(
            2,
            "A new invented room",
            ArticleLink::Web("https://news.example/rooms".into()),
            "web_promo_small/spromo_Military_Camp.png",
        ),
        article(3, "Nothing to press here", ArticleLink::None, ""),
    ]
}

impl DemoPromos {
    fn goal(&mut self) -> CommunityGoal {
        self.score += 7;
        CommunityGoal {
            expired: false,
            personal_score: i32::from(self.voted),
            personal_rank: 12,
            total_score: 48_000 + self.score,
            achieved_level: 1,
            score_until_next_level: 1_500,
            percent_towards_next_level: 60,
            code: GOAL.into(),
            seconds_left: 5 * HOUR,
            reward_user_limits: vec![1, 24, 75],
        }
    }

    fn daily_quest(&self, out: &mut impl Sink, easy: bool, index: i32) -> Sent {
        let quest = QuestData {
            campaign_code: CAMPAIGN.0.into(),
            chain_code: CAMPAIGN.1.into(),
            id: 900 + index,
            accepted: self.accepted,
            localization_code: "PLACEITEM".into(),
            total_steps: 1,
            easy,
            ..QuestData::default()
        };
        out.send("QuestDaily", |w| {
            w.bool(true);
            quest.write(w);
            w.int(EASY_QUESTS).int(HARD_QUESTS);
        })
    }

    pub fn accept(&mut self, out: &mut impl Sink) -> Sent {
        self.accepted = true;
        self.daily_quest(out, true, 0)
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Sent {
        match name {
            "GetCommunityGoalProgress" => {
                let goal = self.goal();
                out.send("CommunityGoalProgress", |w| goal.write(w))
            }
            "GetCommunityGoalHallOfFame" => {
                let entries = (1..).zip(FIGURES).map(|(rank, (name, figure))| HallOfFameEntry {
                    user_id: 7100 + rank,
                    user_name: name.into(),
                    figure: figure.into(),
                    rank,
                    score: 1_000 / rank,
                });
                let fame = CommunityGoalHallOfFame { goal_code: "gamesmaker".into(), entries: entries.collect() };
                out.send("CommunityGoalHallOfFame", |w| fame.write(w))
            }
            "CommunityGoalVote" => {
                self.voted = true;
                out.send("CommunityVoteReceived", |w| {
                    w.bool(true);
                })
            }
            "GetDailyQuest" => self.daily_quest(out, r.bool().unwrap_or(true), r.int().unwrap_or(0)),
            "CancelQuest" => {
                self.accepted = false;
                self.daily_quest(out, true, 0)
            }
            "GetCatalogPageWithEarliestExpiry" => out.send("CatalogPageWithEarliestExpiry", |w| {
                w.str(EXPIRING_PAGE).int(30 * HOUR).str("");
            }),
            "GetLimitedOfferAppearingNext" => out.send("LimitedOfferAppearingNext", |w| {
                w.int(2 * HOUR).int(-1).int(-1).str("");
            }),
            "GetPromoArticles" => out.send("PromoArticles", |w| {
                let articles = articles();
                w.int(articles.len() as i32);
                articles.iter().for_each(|article| article.write(w));
            }),
            "GetIsUserPartOfCompetition" => out.send("IsUserPartOfCompetition", |w| {
                w.bool(false).int(0);
            }),
            "GetConcurrentUsersGoalProgress" => out.send("ConcurrentUsersGoalProgress", |w| {
                w.int(if self.rewarded { REWARDED } else { REDEEM }).int(74_000).int(100_000);
            }),
            "GetConcurrentUsersReward" => {
                self.rewarded = true;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
