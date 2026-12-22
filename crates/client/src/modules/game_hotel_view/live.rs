use proto::messages::{
    BonusRareInfo, CommunityGoal, CommunityGoalHallOfFame, CompetitionEntry, ConcurrentUsersGoal, DailyQuest, ExpiringCatalogPage,
    ForwardToCompetitionRoom, GetDailyQuest, NextLimitedOffer, PromoArticle, SecondsUntil, parse_community_vote_received,
    parse_promo_articles, parse_quest_daily,
};
use proto::wire::Reader;
use ui::layout::Node;

use super::kit::{Action, Kit};
use super::portraits::Seat;

pub const PACKETS: [&str; 11] = [
    "SecondsUntil",
    "BonusRareInfo",
    "CommunityGoalProgress",
    "CommunityGoalHallOfFame",
    "CommunityVoteReceived",
    "QuestDaily",
    "CatalogPageWithEarliestExpiry",
    "LimitedOfferAppearingNext",
    "PromoArticles",
    "IsUserPartOfCompetition",
    "ConcurrentUsersGoalProgress",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    SecondsUntil(SecondsUntil),
    BonusRare(BonusRareInfo),
    Goal(CommunityGoal),
    HallOfFame(CommunityGoalHallOfFame),
    VoteReceived,
    DailyQuest(Option<DailyQuest>),
    ExpiringPage(ExpiringCatalogPage),
    NextLimited(NextLimitedOffer),
    Articles(Vec<PromoArticle>),
    Competition(CompetitionEntry),
    ConcurrentUsers(ConcurrentUsersGoal),
    TimingCode { scheduling: String, code: String },
}

impl Reply {
    pub fn parse(name: &str, r: &mut Reader) -> Option<Self> {
        match name {
            "SecondsUntil" => SecondsUntil::parse(r).ok().map(Self::SecondsUntil),
            "BonusRareInfo" => BonusRareInfo::parse(r).ok().map(Self::BonusRare),
            "CommunityGoalProgress" => CommunityGoal::parse(r).ok().map(Self::Goal),
            "CommunityGoalHallOfFame" => CommunityGoalHallOfFame::parse(r).ok().map(Self::HallOfFame),
            "CommunityVoteReceived" => parse_community_vote_received(r).ok().filter(|received| *received).map(|_| Self::VoteReceived),
            "QuestDaily" => parse_quest_daily(r).ok().map(Self::DailyQuest),
            "CatalogPageWithEarliestExpiry" => ExpiringCatalogPage::parse(r).ok().map(Self::ExpiringPage),
            "LimitedOfferAppearingNext" => NextLimitedOffer::parse(r).ok().map(Self::NextLimited),
            "PromoArticles" => parse_promo_articles(r).ok().map(Self::Articles),
            "IsUserPartOfCompetition" => CompetitionEntry::parse(r).ok().map(Self::Competition),
            "ConcurrentUsersGoalProgress" => ConcurrentUsersGoal::parse(r).ok().map(Self::ConcurrentUsers),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    TimingCode(String),
    SecondsUntil(String),
    BonusRare,
    Goal,
    HallOfFame(String),
    Vote(i32),
    DailyQuest(GetDailyQuest),
    ActivateQuest(i32),
    CancelQuest,
    ExpiringPage,
    NextLimited,
    Articles,
    Competition(String),
    AllowRoomCompetition,
    SubmittableRoom,
    CompetitionRoom(ForwardToCompetitionRoom),
    ConcurrentUsers,
    ConcurrentUsersReward,
    Profile(i32),
    Room(i32),
    Perform(Action),
}

#[derive(Debug, Default)]
pub struct Outbox {
    pub now: f64,
    pub requests: Vec<Request>,
}

impl Outbox {
    pub fn push(&mut self, request: Request) {
        self.requests.push(request);
    }

    pub fn perform(&mut self, action: Action) {
        self.push(Request::Perform(action));
    }
}

pub trait Live {
    fn node(&self) -> &Node;

    fn refresh(&mut self, _out: &mut Outbox) {}

    fn receive(&mut self, _reply: &Reply, _out: &mut Outbox) {}

    fn prepare(&mut self, _kit: &mut Kit, _out: &mut Outbox) -> bool {
        false
    }

    fn click(&mut self, _path: &[String], _out: &mut Outbox) {}

    fn hover(&mut self, _path: &[String]) {}

    fn seats(&mut self) -> &mut [Seat] {
        &mut []
    }

    fn overrides(&self) -> Option<Headings> {
        None
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headings {
    pub caption: String,
    pub body: String,
}

pub fn named(path: &[String], name: &str) -> bool {
    path.iter().any(|part| part == name)
}
