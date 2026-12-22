use ui::layout::Node;

use crate::modules::game_hotel_view::config::integer;
use crate::modules::game_hotel_view::kit::{Action, Kit, colorize, image};
use crate::modules::game_hotel_view::live::Live;

const NETWORK: &str = "landing.view.roomhopper.network.id";
const IMAGE: &str = "landing.view.roomhopper.image.uri";
const BUTTON: &str = "button";

pub struct RoomNetwork {
    node: Node,
}

impl RoomNetwork {
    pub fn build(kit: &mut Kit) -> Option<Self> {
        let mut node = kit.widget("room_hopper_network")?;
        image(&mut node, "bitmap", kit.property(IMAGE));
        if let Some(button) = node.find_mut(BUTTON) {
            button.name = kit.actions.register(Action::RoomNetwork(integer(kit.variables, NETWORK, 0)));
        }
        colorize(&mut node, &kit.config.common);
        Some(Self { node: kit.autosize(node) })
    }
}

impl Live for RoomNetwork {
    fn node(&self) -> &Node {
        &self.node
    }
}
