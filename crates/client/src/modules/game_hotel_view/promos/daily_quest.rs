use ui::layout::Node;

use crate::modules::game_hotel_view::generic::Placard;
use crate::modules::game_hotel_view::kit::{Kit, caption, position_after_and_stretch};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply};
use crate::modules::game_hotel_view::quest::{QuestOffer, settle_choice};

const LINE: &str = "hdr_line";
const LINE_GAP: i32 = 5;

pub struct QuestWidget {
    node: Node,
    template: Node,
    placard: Placard,
    offer: QuestOffer,
    stale: bool,
}

impl QuestWidget {
    pub fn build(kit: &mut Kit, slot: usize, code: &str) -> Option<Self> {
        let mut template = kit.widget("daily_quest")?;
        let placard = Placard::configure(kit, &mut template, slot, code);
        Some(Self { node: kit.autosize(template.clone()), template, placard, offer: QuestOffer::new(kit), stale: false })
    }

    fn write(&mut self, kit: &mut Kit) {
        let mut node = self.template.clone();
        self.offer.write(kit, &mut node);
        caption(&mut node, "info_txt", self.offer.text(kit, "info"));
        let state = if self.offer.is_accepted() { "accepted" } else { "notaccepted" };
        caption(&mut node, "title_txt", kit.localize(&format!("landing.view.quest.title.{state}")));
        let mut node = kit.autosize(node);
        position_after_and_stretch(&mut node, "title_txt", LINE);
        if let (Some(choice), Some(line)) = (settle_choice(&mut node), node.find_mut(LINE)) {
            line.rect.w = choice - LINE_GAP - line.rect.x;
        }
        self.node = node;
    }
}

impl Live for QuestWidget {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        self.offer.refresh(out);
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::DailyQuest(daily) = reply {
            self.offer.receive(daily.as_ref());
            self.stale = true;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let fitted = self.placard.fit(kit, &mut self.template);
        if !std::mem::take(&mut self.stale) {
            if fitted {
                self.placard.apply(&mut self.node);
            }
            return fitted;
        }
        self.write(kit);
        true
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        self.offer.click(path, out);
    }
}
