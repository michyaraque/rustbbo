use ui::layout::Node;

use super::config::{parse_int, property};
use super::kit::{Action, Kit, position_after_and_stretch};
use super::live::Live;
use super::parts::competition::Submission;
use super::parts::crowd::{CrowdInfo, CrowdMeter};
use super::parts::fixed::Fixed;
use super::parts::picture::Picture;
use super::parts::quest::QuestPart;
use super::parts::score::Score;
use super::parts::timer::{Source, Timer, floating_at};
use crate::session::club::CENTER_LINK;

const ROOM_CATEGORY: &str = "landing.view.roomcategory";
const COMPETITION_CATEGORY: &str = "landing.view.community.roomcategory";
const REWARD_BADGE: &str = "rewardbadge";
const TO_THE_SHOP: &str = "generic.go_to_shop";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Caption,
    Subcaption,
    Bodytext,
    Title,
    Spacing,
    CatalogButton,
    Link,
    InternalLinkButton,
    BuyVipButton,
    CreditsButton,
    PromotedRoomButton,
    GoToRoomButton,
    HomeRoomButton,
    CompetitionRoomButton,
    SubmitCompetitionRoom,
    RequestBadgeButton,
    Timer,
    GoalTimer,
    GoalScore,
    Image,
    CrowdMeter,
    CrowdInfo,
    DailyQuest,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "caption" => Self::Caption,
            "subcaption" => Self::Subcaption,
            "bodytext" => Self::Bodytext,
            "title" => Self::Title,
            "spacing" => Self::Spacing,
            "catalogbutton" => Self::CatalogButton,
            "link" => Self::Link,
            "internallinkbutton" => Self::InternalLinkButton,
            "buyvipbutton" => Self::BuyVipButton,
            "credithabbletbutton" => Self::CreditsButton,
            "promotedroombutton" => Self::PromotedRoomButton,
            "gotoroombutton" => Self::GoToRoomButton,
            "gotohomeroombutton" => Self::HomeRoomButton,
            "gotocompetitionroombutton" => Self::CompetitionRoomButton,
            "submitcompetitionroom" => Self::SubmitCompetitionRoom,
            "requestbadgebutton"
            | "requestbadgebuttonsecond"
            | "requestbadgebuttonthird"
            | "requestbadgebuttonfourth"
            | "requestbadgebuttonfifth" => Self::RequestBadgeButton,
            "customtimer" => Self::Timer,
            "communitygoaltimer" => Self::GoalTimer,
            "communitygoalscore" => Self::GoalScore,
            "image" => Self::Image,
            "concurrentusersmeter" => Self::CrowdMeter,
            "concurrentusersinfo" => Self::CrowdInfo,
            "dailyquest" => Self::DailyQuest,
            _ => return None,
        })
    }

    fn is_made_of_words(self) -> bool {
        !matches!(
            self,
            Self::Spacing
                | Self::Timer
                | Self::GoalTimer
                | Self::GoalScore
                | Self::Image
                | Self::CrowdMeter
                | Self::CrowdInfo
                | Self::DailyQuest
        )
    }
}

pub struct Element {
    pub kind: String,
    pub floating: bool,
    pub first: bool,
    pub live: Box<dyn Live>,
}

pub enum Outcome {
    Built(Box<Element>),
    Broken(String),
    Wordless,
    Stop,
}

fn arg<'a>(params: &[&'a str], index: usize) -> &'a str {
    params.get(index).copied().unwrap_or_default()
}

fn caption_of(kit: &Kit, key: &str) -> String {
    kit.localize(key)
}

fn text(kit: &mut Kit, mut node: Node, params: &[&str]) -> Node {
    node.name = kit.actions.widget_name();
    node.caption = caption_of(kit, arg(params, 1));
    if params.len() > 2 {
        let width = parse_int(params[2]).unwrap_or(0);
        node.resize(width, node.rect.h);
    }
    if params.len() > 3 && params[3] == "true" {
        node.vars.insert("border".into(), "true".into());
    }
    kit.autosize(node)
}

fn title(kit: &mut Kit, params: &[&str], pane: Option<i32>) -> Node {
    let mut node = kit.layouts().title.root.clone();
    if let Some(title) = node.find_mut("title_txt") {
        title.caption = caption_of(kit, arg(params, 1));
    }
    let mut node = kit.autosize(node);
    position_after_and_stretch(&mut node, "title_txt", "hdr_line");
    if let Some(pane) = pane {
        node.resize(pane, node.rect.h);
    }
    node
}

fn button(kit: &mut Kit, params: &[&str], action: Option<Action>) -> Node {
    let mut node = kit.layouts().button.root.clone();
    node.set_caption(&caption_of(kit, arg(params, 1)));
    node.name = match action {
        Some(action) => kit.actions.register(action),
        None => kit.actions.widget_name(),
    };
    kit.autosize(node)
}

fn link(kit: &mut Kit, params: &[&str]) -> Node {
    let mut node = kit.layouts().link.root.clone();
    if let Some(label) = node.find_mut("link_txt") {
        label.caption = caption_of(kit, arg(params, 1));
    }
    node.name = kit.actions.register(Action::WebLink(arg(params, 2).to_string()));
    kit.autosize(node)
}

fn promoted_room(category: String) -> Option<Action> {
    (!category.is_empty()).then_some(Action::PromotedRoom(category))
}

fn action(kit: &Kit, kind: Kind, params: &[&str]) -> Option<Action> {
    match kind {
        Kind::CatalogButton => Some(Action::Catalog(arg(params, 2).to_string())),
        Kind::InternalLinkButton => Some(arg(params, 2)).filter(|link| !link.is_empty()).map(|link| Action::ClientLink(link.to_string())),
        Kind::BuyVipButton => Some(Action::ClientLink(CENTER_LINK.into())),
        Kind::CreditsButton => Some(Action::Credits),
        Kind::PromotedRoomButton => promoted_room(arg(params, 2).to_string()),
        Kind::GoToRoomButton => promoted_room(property(kit.variables, ROOM_CATEGORY)),
        Kind::CompetitionRoomButton => promoted_room(property(kit.variables, COMPETITION_CATEGORY)),
        Kind::HomeRoomButton => Some(Action::HomeRoom),
        Kind::RequestBadgeButton => Some(Action::RequestBadge(arg(params, 2).to_string())),
        _ => None,
    }
}

fn fixed(node: Node) -> Option<Box<dyn Live>> {
    Some(Box::new(Fixed(node)))
}

fn live<T: Live + 'static>(part: T) -> Option<Box<dyn Live>> {
    Some(Box::new(part))
}

fn is_floating(kind: Kind, params: &[&str], wide: bool) -> bool {
    match kind {
        Kind::Title => wide || arg(params, 2) == "true",
        Kind::RequestBadgeButton => arg(params, 3) == "true",
        Kind::Timer | Kind::GoalTimer => floating_at(params, 1).is_some(),
        Kind::GoalScore => floating_at(params, 4).is_some(),
        Kind::DailyQuest => QuestPart::is_floating(params),
        Kind::CrowdMeter => true,
        _ => false,
    }
}

fn words(kind: Kind, key: &str, lacks: impl Fn(&str) -> bool) -> Option<&str> {
    let spare = (kind == Kind::CatalogButton).then_some(TO_THE_SHOP);
    [Some(key), spare].into_iter().flatten().find(|key| !lacks(key))
}

pub fn build(kit: &mut Kit, entry: &str, wide: bool, pane: i32) -> Outcome {
    let mut params: Vec<&str> = entry.split(',').collect();
    let name = arg(&params, 0);
    let Some(kind) = Kind::of(name) else {
        return if name == REWARD_BADGE { Outcome::Broken(name.to_string()) } else { Outcome::Stop };
    };
    if kind.is_made_of_words() && params.len() > 1 {
        let Some(words) = words(kind, params[1], |key| kit.lacks(key)) else { return Outcome::Wordless };
        params[1] = words;
    }
    let floating = is_floating(kind, &params, wide);
    let live = match kind {
        Kind::Caption => fixed(text(kit, kit.layouts().caption.root.clone(), &params)),
        Kind::Subcaption => fixed(text(kit, kit.layouts().subcaption.root.clone(), &params)),
        Kind::Bodytext => fixed(text(kit, kit.layouts().bodytext.root.clone(), &params)),
        Kind::Title => fixed(title(kit, &params, floating.then_some(pane))),
        Kind::Spacing => {
            let mut node = kit.layouts().spacing.root.clone();
            if params.len() > 1 {
                node.resize(node.rect.w, parse_int(params[1]).unwrap_or(0));
            }
            fixed(node)
        }
        Kind::Link => fixed(link(kit, &params)),
        Kind::SubmitCompetitionRoom => live(Submission::new(button(kit, &params, None), &params)),
        Kind::Timer => live(Timer::build(kit, &params, Source::Moment(arg(&params, 6).to_string()))),
        Kind::GoalTimer => live(Timer::build(kit, &params, Source::CommunityGoal)),
        Kind::GoalScore => Score::build(kit, &params).and_then(live),
        Kind::Image => Picture::build(kit, &params).and_then(live),
        Kind::CrowdMeter => CrowdMeter::build(kit, &params).and_then(live),
        Kind::CrowdInfo => CrowdInfo::build(kit, &params).and_then(live),
        Kind::DailyQuest => QuestPart::build(kit, &params).and_then(live),
        Kind::CatalogButton
        | Kind::InternalLinkButton
        | Kind::BuyVipButton
        | Kind::CreditsButton
        | Kind::PromotedRoomButton
        | Kind::GoToRoomButton
        | Kind::HomeRoomButton
        | Kind::CompetitionRoomButton
        | Kind::RequestBadgeButton => {
            let action = action(kit, kind, &params);
            fixed(button(kit, &params, action))
        }
    };
    let Some(live) = live else { return Outcome::Stop };
    Outcome::Built(Box::new(Element { kind: name.to_string(), floating, first: true, live }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_hotel_has_not_written_is_left_out_and_the_shop_is_still_reached() {
        let lacks = |key: &str| !["written", TO_THE_SHOP].contains(&key);
        assert_eq!(words(Kind::Caption, "written", lacks), Some("written"));
        assert_eq!(words(Kind::CatalogButton, "written", lacks), Some("written"));
        assert_eq!(words(Kind::CatalogButton, "missing", lacks), Some(TO_THE_SHOP));
        assert_eq!((words(Kind::Caption, "missing", lacks), words(Kind::Link, "missing", lacks)), (None, None));
        assert_eq!(words(Kind::CatalogButton, "missing", |_| true), None);
    }
}
