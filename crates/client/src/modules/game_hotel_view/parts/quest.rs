use ui::layout::Node;

use super::timer::floating_at;
use crate::modules::game_hotel_view::config::parse_int;
use crate::modules::game_hotel_view::kit::{Kit, colorize};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply};
use crate::modules::game_hotel_view::quest::{QuestOffer, settle_choice};

const FLOATING: usize = 2;

pub struct QuestPart {
    node: Node,
    template: Node,
    offer: QuestOffer,
    stale: bool,
}

impl QuestPart {
    pub fn build(kit: &mut Kit, params: &[&str]) -> Option<Self> {
        let mut template = kit.widget("element_dailyquest")?;
        for (field, index) in [(&mut template.rect.x, FLOATING + 1), (&mut template.rect.y, FLOATING + 2)] {
            if let Some(value) = params.get(index) {
                *field = parse_int(value).unwrap_or(0);
            }
        }
        colorize(&mut template, &kit.config.common);
        Some(Self { node: kit.autosize(template.clone()), template, offer: QuestOffer::new(kit), stale: false })
    }

    pub fn is_floating(params: &[&str]) -> bool {
        floating_at(params, FLOATING).is_some()
    }
}

impl Live for QuestPart {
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
        let stale = std::mem::take(&mut self.stale);
        if stale {
            let mut node = self.template.clone();
            self.offer.write(kit, &mut node);
            self.node = kit.autosize(node);
            settle_choice(&mut self.node);
        }
        stale
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        self.offer.click(path, out);
    }
}
