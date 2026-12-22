use ui::layout::Node;

use crate::modules::game_hotel_view::config::parse_int;
use crate::modules::game_hotel_view::kit::{Kit, set_image};
use crate::modules::game_hotel_view::live::{Live, Outbox};

pub struct Picture {
    node: Node,
    uri: String,
    fitted: bool,
}

impl Picture {
    pub fn build(kit: &mut Kit, params: &[&str]) -> Option<Self> {
        let mut node = kit.widget("element_image")?;
        let uri = params.get(1).copied().unwrap_or_default().to_owned();
        for (field, index) in [(&mut node.rect.x, 2), (&mut node.rect.y, 3)] {
            if let Some(value) = params.get(index) {
                *field = parse_int(value).unwrap_or(0);
            }
        }
        set_image(&mut node, uri.as_str());
        Some(Self { node, uri, fitted: false })
    }
}

impl Live for Picture {
    fn node(&self) -> &Node {
        &self.node
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let Some(size) = Some(&self.uri).filter(|uri| !self.fitted && !uri.is_empty()).and_then(|uri| kit.image_size(uri)) else {
            return false;
        };
        self.fitted = true;
        (self.node.rect.w, self.node.rect.h) = size;
        true
    }
}
