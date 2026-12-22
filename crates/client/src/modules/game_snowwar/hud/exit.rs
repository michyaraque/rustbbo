use super::Pane;
use crate::host::{Frame, State};
use crate::windows::dialog::named;
use crate::windows::panel::{Drag, clicked, is_close};

const VIEW: &str = "snowwar_exit";
const CONFIRMATION_VIEW: &str = "snowwar_exit_confirmation";
const TOP: i32 = 10;

pub struct Exit {
    pane: Pane,
    confirmation: Option<Pane>,
    drag: Drag,
}

impl Exit {
    pub fn open(state: &mut State) -> Option<Self> {
        let mut pane = Pane::open(state, VIEW)?;
        pane.at(0, TOP);
        Some(Self { pane, confirmation: None, drag: Drag::default() })
    }

    fn ask(&mut self, state: &mut State) {
        if self.confirmation.is_none() {
            self.confirmation = Pane::open(state, CONFIRMATION_VIEW);
        }
        if let Some(confirmation) = self.confirmation.as_mut() {
            confirmation.window.visible = true;
            state.ui.activate(confirmation.window.id());
        }
    }

    pub fn click(&mut self, state: &mut State, x: i32, y: i32) -> bool {
        if let Some(path) = self.confirmation.as_ref().and_then(|confirmation| clicked(&confirmation.window, &state.ui, x, y)) {
            let is_confirmed = named(&path, "yes");
            if (is_confirmed || named(&path, "no") || is_close(&path))
                && let Some(confirmation) = self.confirmation.as_mut()
            {
                confirmation.window.visible = false;
            }
            return is_confirmed;
        }
        if clicked(&self.pane.window, &state.ui, x, y).is_some() {
            self.ask(state);
        }
        false
    }

    pub fn press(&mut self, state: &State, x: i32, y: i32) {
        if let Some(confirmation) = &self.confirmation {
            self.drag.press(&confirmation.window, &state.ui, x, y);
        }
    }

    pub fn release(&mut self) {
        self.drag.release();
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some(confirmation) = self.confirmation.as_mut() {
            self.drag.hover(&mut confirmation.window, x, y);
        }
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame) {
        self.pane.draw(state, frame, &[]);
        if let Some(confirmation) = self.confirmation.as_mut() {
            confirmation.draw(state, frame, &[]);
        }
    }
}
