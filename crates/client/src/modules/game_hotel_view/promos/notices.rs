use ui::layout::Node;

use crate::modules::game_hotel_view::kit::{Action, Kit, caption, position_after_and_stretch};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request};

const GO_BUTTON: &str = "go_button";
const COUNTER: &str = "counter_txt";

pub struct Notice {
    node: Node,
}

fn act_on(node: &mut Node, kit: &mut Kit, action: Action) {
    if let Some(button) = node.find_mut(GO_BUTTON) {
        button.name = kit.actions.register(action);
    }
}

impl Notice {
    fn titled(kit: &mut Kit, node: Node) -> Self {
        let mut node = kit.autosize(node);
        position_after_and_stretch(&mut node, "title_txt", "hdr_line");
        Self { node }
    }

    pub fn moderation(kit: &mut Kit) -> Option<Self> {
        let node = kit.widget("moderation_promo")?;
        Some(Self::titled(kit, node))
    }

    pub fn talents(kit: &mut Kit) -> Option<Self> {
        let mut node = kit.widget("talents_promo")?;
        act_on(&mut node, kit, Action::Talents);
        Some(Self::titled(kit, node))
    }
}

impl Live for Notice {
    fn node(&self) -> &Node {
        &self.node
    }
}

pub struct WayPromo {
    node: Node,
    score: i32,
    shown: Option<i32>,
}

impl WayPromo {
    pub fn build(kit: &mut Kit) -> Option<Self> {
        let mut node = kit.widget("way_promo")?;
        act_on(&mut node, kit, Action::WayBooklet);
        Some(Self { node: kit.autosize(node), score: 0, shown: None })
    }
}

impl Live for WayPromo {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        out.push(Request::Goal);
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::Goal(goal) = reply {
            self.score = goal.total_score;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        if self.shown == Some(self.score) {
            return false;
        }
        self.shown = Some(self.score);
        caption(&mut self.node, COUNTER, format!("{:0>8}", self.score.to_string()));
        self.node = kit.autosize(std::mem::take(&mut self.node));
        true
    }
}
