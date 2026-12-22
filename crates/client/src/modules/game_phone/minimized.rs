use crate::engine::extensions::Extension;
use crate::host::{Ctx, Event, Frame, State};
use crate::windows::extension_panel::ExtensionPanel;

const VIEW: &str = "phonenumber_collect_minimized";
const SLOT: usize = 12;
const BACKGROUND_TAG: &str = "BGCOLOR";
const LIGHT: u32 = 0xff78_746d;
const DARK: u32 = 0xff55_534e;

pub struct Minimized {
    bar: ExtensionPanel,
    pointed: bool,
}

impl Minimized {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let bar = ExtensionPanel::open(ctx, VIEW, Extension::PhoneNumber)?.in_slot(SLOT);
        let mut minimized = Self { bar, pointed: false };
        minimized.paint();
        Some(minimized)
    }

    fn paint(&mut self) {
        if let Some(background) = self.bar.panel.window.root.find_tag_mut(BACKGROUND_TAG) {
            background.color = Some(if self.pointed { LIGHT } else { DARK });
        }
    }

    pub fn close(self, state: &mut State) {
        self.bar.close(state);
    }

    pub fn event(&mut self, state: &State, event: &Event) -> bool {
        if let Event::Hover { x, y } = *event {
            let over = self.bar.panel.window.accepts(&state.ui, x as i32, y as i32);
            if std::mem::replace(&mut self.pointed, over) != over {
                self.paint();
            }
        }
        self.bar.panel.clicked(&state.ui, event).is_some()
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.bar.draw(ctx, frame);
    }
}
