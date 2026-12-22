use proto::messages::{DailyQuest, GetDailyQuest};
use ui::layout::Node;

use super::kit::{Action, Kit, caption, show};
use super::live::{Outbox, Request, named};

const ROOM_CATEGORY: &str = "landing.view.roomcategory";
const TASK_KEY: &str = "landing.view.quest.currenttask";
const DIFFICULTY: &str = "difficulty_container";
const LABEL: &str = "label_txt";
const SPACING: i32 = 5;
const REGIONS: [&str; 2] = ["easy_region", "hard_region"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestOffer {
    daily: Option<DailyQuest>,
    index: i32,
    rooms: String,
}

impl QuestOffer {
    pub fn new(kit: &Kit) -> Self {
        Self { rooms: kit.property(ROOM_CATEGORY), ..Self::default() }
    }

    pub fn refresh(&mut self, out: &mut Outbox) {
        self.index = 0;
        self.ask(true, out);
    }

    pub fn receive(&mut self, daily: Option<&DailyQuest>) {
        self.daily = daily.cloned();
    }

    fn ask(&self, easy: bool, out: &mut Outbox) {
        out.push(Request::DailyQuest(GetDailyQuest { easy, index: self.index }));
    }

    fn is_easy(&self) -> bool {
        self.daily.as_ref().is_some_and(|daily| daily.quest.easy)
    }

    pub fn is_accepted(&self) -> bool {
        self.daily.as_ref().is_some_and(|daily| daily.quest.accepted)
    }

    fn is_offered(&self) -> bool {
        self.daily.is_some() && !self.is_accepted()
    }

    fn has_another(&self) -> bool {
        let count = |daily: &DailyQuest| if daily.quest.easy { daily.easy_quest_count } else { daily.hard_quest_count };
        self.is_offered() && self.daily.as_ref().map_or(0, count) > 1
    }

    fn has_both_difficulties(&self) -> bool {
        self.is_offered() && self.daily.as_ref().is_some_and(|daily| daily.easy_quest_count > 0 && daily.hard_quest_count > 0)
    }

    pub fn text(&self, kit: &Kit, part: &str) -> String {
        match &self.daily {
            Some(daily) => kit.localize(&format!("{}.{}.chain{part}", daily.quest.campaign_key(), daily.quest.chain_code)),
            None => kit.localize(&format!("{TASK_KEY}.alldone.{part}")),
        }
    }

    pub fn write(&self, kit: &mut Kit, node: &mut Node) {
        caption(node, "caption_txt", self.text(kit, "caption"));
        for (name, visible) in [
            ("accept_button", self.is_offered()),
            ("next_quest_region", self.has_another()),
            ("cancel_quest_region", self.is_accepted()),
            ("current_quest_border", self.is_accepted()),
        ] {
            show(node, name, visible);
        }
        let next = if self.is_easy() { "easy" } else { "hard" };
        caption(node, "next_quest_txt", kit.localize(&format!("landing.view.quest.nextquest.{next}")));
        if let Some(daily) = &self.daily {
            let name = kit.localize(&format!("{}.name", daily.quest.quest_key()));
            caption(node, "current_quest_txt", kit.text_with(TASK_KEY, &[("task", &name)]));
        }
        if let Some(choice) = node.find_mut(DIFFICULTY) {
            choice.visible = self.has_both_difficulties();
            for (name, underlined) in REGIONS.into_iter().zip([!self.is_easy(), self.is_easy()]) {
                if let Some(label) = choice.find_mut(name).and_then(|region| region.find_mut(LABEL)) {
                    label.vars.insert("underline".into(), if underlined { "true" } else { "false" }.into());
                }
            }
        }
    }

    pub fn click(&mut self, path: &[String], out: &mut Outbox) {
        for (name, easy) in REGIONS.into_iter().zip([true, false]) {
            if named(path, name) {
                return self.ask(easy, out);
            }
        }
        if named(path, "cancel_quest_region") {
            return out.push(Request::CancelQuest);
        }
        if named(path, "go_button") {
            if !self.rooms.is_empty() {
                out.perform(Action::PromotedRoom(self.rooms.clone()));
            }
            return;
        }
        let Some(quest) = self.daily.as_ref().map(|daily| &daily.quest) else { return };
        if named(path, "accept_button") {
            out.push(Request::ActivateQuest(quest.id));
        } else if named(path, "next_quest_region") {
            let easy = quest.easy;
            self.index += 1;
            self.ask(easy, out);
        }
    }
}

pub fn settle_choice(node: &mut Node) -> Option<i32> {
    let choice = node.find_mut(DIFFICULTY)?;
    let right = choice.rect.x + choice.rect.w;
    for name in REGIONS {
        if let Some(region) = choice.find_mut(name) {
            let width = region.children.first().map_or(0, |label| label.rect.w);
            region.rect.w = width;
        }
    }
    let mut x = 0;
    for child in &mut choice.children {
        child.rect.x = x;
        x += child.rect.w + SPACING;
    }
    choice.rect.w = x - SPACING;
    choice.rect.x = right - choice.rect.w;
    choice.visible.then_some(choice.rect.x)
}

#[cfg(test)]
mod tests {
    use proto::messages::QuestData;
    use ui::skin::Rect;

    use super::*;

    fn offer(easy: bool, accepted: bool) -> QuestOffer {
        let quest = QuestData { id: 7, easy, accepted, ..QuestData::default() };
        QuestOffer { daily: Some(DailyQuest { quest, easy_quest_count: 2, hard_quest_count: 1 }), index: 0, rooms: "parties".into() }
    }

    fn clicked(offer: &mut QuestOffer, name: &str) -> Vec<Request> {
        let mut out = Outbox::default();
        offer.click(&[String::new(), name.to_owned()], &mut out);
        out.requests
    }

    #[test]
    fn an_offered_quest_can_be_changed_while_there_are_others() {
        let easy = offer(true, false);
        assert!(easy.is_offered() && easy.has_another() && easy.has_both_difficulties());
        assert!(!offer(false, false).has_another());
        let accepted = offer(true, true);
        assert!(!accepted.is_offered() && !accepted.has_another() && !accepted.has_both_difficulties());
        assert!(!QuestOffer::default().is_offered());
    }

    #[test]
    fn clicks_ask_for_quests_and_take_them() {
        let mut offer = offer(true, false);
        assert_eq!(clicked(&mut offer, "next_quest_region"), [Request::DailyQuest(GetDailyQuest { easy: true, index: 1 })]);
        assert_eq!(clicked(&mut offer, "hard_region"), [Request::DailyQuest(GetDailyQuest { easy: false, index: 1 })]);
        assert_eq!(clicked(&mut offer, "accept_button"), [Request::ActivateQuest(7)]);
        assert_eq!(clicked(&mut offer, "cancel_quest_region"), [Request::CancelQuest]);
        assert_eq!(clicked(&mut offer, "go_button"), [Request::Perform(Action::PromotedRoom("parties".into()))]);
        assert!(clicked(&mut QuestOffer::default(), "accept_button").is_empty());
    }

    #[test]
    fn the_difficulty_choice_keeps_its_right_edge() {
        let child = |name: &str, x: i32, w: i32| Node { name: name.into(), rect: Rect::new(x, 0, w, 18), ..Node::default() };
        let region = |name: &str, x: i32, label: i32| Node { children: vec![child(LABEL, 0, label)], ..child(name, x, 100) };
        let children = vec![region("easy_region", 0, 30), child("divider", 103, 2), region("hard_region", 112, 40)];
        let mut root = Node { children: vec![Node { children, ..child(DIFFICULTY, 285, 211) }], ..Node::default() };
        assert_eq!(settle_choice(&mut root), Some(496 - 82));
        let choice = &root.children[0];
        assert_eq!(choice.children.iter().map(|c| c.rect.x).collect::<Vec<_>>(), [0, 35, 42]);
        assert_eq!(choice.rect.w, 82);
    }
}
