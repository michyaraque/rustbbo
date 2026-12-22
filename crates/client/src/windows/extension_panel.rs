use super::view_panel::{Layer, Panel};
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Ctx, Frame, State};

pub struct ExtensionPanel {
    pub panel: Panel,
    id: Extension,
    slot: Option<usize>,
}

impl ExtensionPanel {
    pub fn open(ctx: &mut Ctx, view: &str, id: Extension) -> Option<Self> {
        let panel = Panel::open(ctx, view, Layer::Window)?.anchored();
        Some(Self { panel, id, slot: None })
    }

    pub fn in_slot(mut self, slot: usize) -> Self {
        self.slot = Some(slot);
        self
    }

    pub fn close(self, state: &mut State) {
        state.extensions.detach(self.id);
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.panel.settle(ctx.state);
        let height = self.panel.window.root.rect.h;
        let extensions = &mut ctx.state.extensions;
        match self.slot {
            Some(slot) => extensions.attach_at(self.id, height, slot),
            None => extensions.attach(self.id, height),
        }
        let Some(top) = extensions.top(self.id) else { return };
        self.panel.window.origin = (Extensions::left(ctx.state.screen.width), top);
        self.panel.draw(ctx, frame, &[]);
    }
}
