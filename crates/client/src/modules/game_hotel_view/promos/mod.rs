mod articles;
mod bonus_rare;
mod catalog;
mod community_goal;
mod daily_quest;
mod expiring_page;
mod hall_of_fame;
mod needle;
mod next_limited;
mod notices;
mod prizes;
mod room_network;
mod safety_quiz;

use self::articles::Articles;
use self::bonus_rare::BonusRare;
use self::catalog::CatalogPromo;
use self::community_goal::GoalWidget;
use self::daily_quest::QuestWidget;
use self::expiring_page::ExpiringPage;
use self::hall_of_fame::HallOfFame;
use self::needle::GoalMode;
use self::next_limited::NextLimited;
use self::notices::{Notice, WayPromo};
use self::prizes::Prizes;
use self::room_network::RoomNetwork;
use self::safety_quiz::SafetyQuiz;
use super::generic::GenericWidget;
use super::kit::Kit;
use super::live::{Live, Outbox};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Promo {
    Generic,
    BonusRare,
    ExpiringPage,
    Goal(GoalMode),
    Catalog,
    CatalogSmall,
    HallOfFame,
    Prizes,
    DailyQuest,
    NextLimited,
    Moderation,
    Talents,
    Way,
    RoomNetwork,
    SafetyQuiz,
    Articles,
}

const NAMES: [(&str, Promo); 19] = [
    ("generic", Promo::Generic),
    ("bonusrare", Promo::BonusRare),
    ("expiringcatalogpage", Promo::ExpiringPage),
    ("expiringcatalogpagesmall", Promo::ExpiringPage),
    ("communitygoal", Promo::Goal(GoalMode::Levels)),
    ("communitygoalvsmode", Promo::Goal(GoalMode::Versus)),
    ("communitygoalvsmodevote", Promo::Goal(GoalMode::Vote)),
    ("catalogpromo", Promo::Catalog),
    ("catalogpromosmall", Promo::CatalogSmall),
    ("achievementcompetition_hall_of_fame", Promo::HallOfFame),
    ("achievementcompetition_prizes", Promo::Prizes),
    ("dailyquest", Promo::DailyQuest),
    ("nextlimitedrarecountdown", Promo::NextLimited),
    ("habbomoderationpromo", Promo::Moderation),
    ("habbotalentspromo", Promo::Talents),
    ("habbowaypromo", Promo::Way),
    ("roomhoppernetwork", Promo::RoomNetwork),
    ("safetyquizpromo", Promo::SafetyQuiz),
    ("promoarticle", Promo::Articles),
];

fn live<T: Live + 'static>(widget: Option<T>) -> Option<Box<dyn Live>> {
    widget.map(|widget| Box::new(widget) as Box<dyn Live>)
}

impl Promo {
    pub fn named(name: &str) -> Option<Self> {
        NAMES.iter().find(|(known, _)| *known == name).map(|&(_, promo)| promo)
    }

    pub fn build(self, kit: &mut Kit, slot: usize, code: &str, out: &mut Outbox) -> Option<Box<dyn Live>> {
        match self {
            Self::Generic => live(GenericWidget::build(kit, slot, code)),
            Self::BonusRare => live(Some(BonusRare::build(kit, out))),
            Self::ExpiringPage => live(ExpiringPage::build(kit)),
            Self::Goal(mode) => live(GoalWidget::build(kit, mode)),
            Self::Catalog => live(CatalogPromo::build(kit, "catalog_promo")),
            Self::CatalogSmall => live(CatalogPromo::build(kit, "catalog_promo_small")),
            Self::HallOfFame => live(HallOfFame::build(kit)),
            Self::Prizes => live(Prizes::build(kit)),
            Self::DailyQuest => live(QuestWidget::build(kit, slot, code)),
            Self::NextLimited => live(NextLimited::build(kit, out)),
            Self::Moderation => live(Notice::moderation(kit)),
            Self::Talents => live(Notice::talents(kit)),
            Self::Way => live(WayPromo::build(kit)),
            Self::RoomNetwork => live(RoomNetwork::build(kit)),
            Self::SafetyQuiz => live(SafetyQuiz::build(kit)),
            Self::Articles => live(Articles::build(kit)),
        }
    }
}
