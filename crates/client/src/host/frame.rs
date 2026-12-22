use render::DrawList;

use crate::scene::painter::Painter;

#[derive(Default)]
pub struct Frame {
    pub painter: Painter,
    pub overlay: DrawList,
}

impl Frame {
    pub fn clear(&mut self) {
        self.painter.clear();
        self.overlay.clear();
    }
}
