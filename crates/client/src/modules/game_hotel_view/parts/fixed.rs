use ui::layout::Node;

use crate::modules::game_hotel_view::live::Live;

pub struct Fixed(pub Node);

impl Live for Fixed {
    fn node(&self) -> &Node {
        &self.0
    }
}
