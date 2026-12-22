mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::TALENT_CITIZENSHIP;
use proto::wire::Reader;

use crate::host::{Client, Ctx, Event, Frame};
use crate::session::talents;
use crate::windows::view_panel::{Layer, Panel, has};

const VIEW: &str = "citizenship_welcome";
const ENABLED: &str = "new.user.citizenship.popup.enabled";
const DELAY: f32 = 10.0;

#[derive(Default)]
pub struct CitizenshipWelcome {
    waiting: Vec<f32>,
    was_shown: bool,
    panel: Option<Panel>,
}

impl ModuleDef<Client> for CitizenshipWelcome {
    const MANIFEST: Manifest = Manifest::new("game_talent_citizenship")
        .views(views::VIEWS)
        .describe("Invitation for new users to start the citizenship track")
        .deps(&["game_talent"])
        .autoload(41)
        .packets(&["RoomEntryInfo"])
        .layer(213);
}

fn invites(ctx: &Ctx) -> bool {
    let state = &*ctx.state;
    let Some(boot) = state.boot.as_ref() else { return false };
    let variables = &boot.gamedata.variables;
    talents::enabled(state) && talents::citizenship_enabled(state) && variables.boolean(ENABLED) && state.hotel.is_new_identity(variables)
}

fn expired(waiting: &mut Vec<f32>, dt: f32) -> bool {
    let before = waiting.len();
    waiting.retain_mut(|left| {
        *left -= dt;
        *left > 0.0
    });
    waiting.len() < before
}

impl Module<Client> for CitizenshipWelcome {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, _: &mut Reader) {
        if !self.was_shown && invites(ctx) {
            self.waiting.push(DELAY);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if self.waiting.is_empty() || !expired(&mut self.waiting, dt) {
            return;
        }
        self.was_shown = true;
        self.panel = Panel::open(ctx, VIEW, Layer::Modal);
        if let Some(panel) = self.panel.as_mut() {
            panel.show("header_button_close", false);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(path) = self.panel.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) else { return };
        let accepted = has(&path, "show_citizenship");
        if accepted || has(&path, "postpone_citizenship") {
            self.panel = None;
        }
        if accepted {
            talents::open_track(ctx, TALENT_CITIZENSHIP, "citizenshippopup");
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(panel) = self.panel.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_room_entry_waits_its_own_time() {
        let mut waiting = vec![1.0, 2.0];
        assert!(!expired(&mut waiting, 0.5));
        assert!(expired(&mut waiting, 0.5));
        assert_eq!(waiting, [1.0]);
    }
}
