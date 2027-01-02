mod desk;
mod dialogs;
mod downloads;
pub mod entrance;
mod jobs;
mod machine;
mod release;
mod source;
mod texts;
mod updater;
mod views;
mod workshop;

use framework::{Manifest, Module, ModuleDef};

use self::desk::{Desk, go_on};
pub use self::machine::Status;
use self::updater::Game;
pub use self::updater::{UpdateRequest, Updater};
use crate::host::{Client, Ctx, Event, Frame};

#[derive(Default)]
pub struct UpdateWindows {
    desk: Desk,
}

impl ModuleDef<Client> for UpdateWindows {
    const MANIFEST: Manifest = Manifest::new("client_update")
        .views(views::VIEWS)
        .describe("Looks for newer releases of the client and installs them when the user says so")
        .autoload(18)
        .layer(195);
}

impl Module<Client> for UpdateWindows {
    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if platform::RUNS_IN_A_PAGE {
            return;
        }
        let state = &mut *ctx.state;
        let game = if state.boot.is_some() { Game::Loaded } else { Game::Loading };
        let next = state.updates.advance(&mut state.options.updates, &state.settings, game, dt);
        go_on(state, next);
        if state.updates.keeps_login_waiting() {
            return self.desk.clear();
        }
        let Some(boot) = state.boot.clone() else { return };
        if state.updates.prompt().is_none() || !state.loading.visible {
            self.desk.follow(state, &boot.content.ui);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let state = &mut *ctx.state;
        match *event {
            Event::Update(request) => {
                let next = state.updates.request(request, &mut state.options.updates);
                go_on(state, next);
            }
            Event::Click { x, y } => self.desk.click(state, (x, y)),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(boot) = ctx.state.boot.clone() {
            self.desk.draw(ctx, frame, &boot.content.ui);
        }
    }
}
