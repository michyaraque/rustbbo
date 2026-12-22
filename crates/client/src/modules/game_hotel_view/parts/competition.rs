use proto::messages::CompetitionEntry;
use ui::layout::Node;

use crate::modules::game_hotel_view::kit::Kit;
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request};

pub struct Submission {
    node: Node,
    submitted: String,
    goal: String,
    entry: CompetitionEntry,
    stale: bool,
}

impl Submission {
    pub fn new(node: Node, params: &[&str]) -> Self {
        let param = |index: usize| params.get(index).copied().unwrap_or_default().to_owned();
        Self { node, submitted: param(2), goal: param(3), entry: CompetitionEntry::default(), stale: false }
    }
}

impl Live for Submission {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        out.push(Request::Competition(self.goal.clone()));
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::Competition(entry) = reply {
            self.entry = *entry;
            self.stale = entry.submitted;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let stale = std::mem::take(&mut self.stale);
        if stale {
            self.node.set_caption(&kit.localize(&self.submitted));
            self.node = kit.autosize(std::mem::take(&mut self.node));
        }
        stale
    }

    fn click(&mut self, _: &[String], out: &mut Outbox) {
        out.push(Request::AllowRoomCompetition);
        out.push(if self.entry.submitted { Request::Room(self.entry.room_id) } else { Request::SubmittableRoom });
    }
}
