mod interface;

use std::sync::Arc;

use framework::{Manifest, Module, ModuleDef};

use self::interface::Interface;
use super::desk::Desk;
use crate::content::{ClientContent, UiContent};
use crate::host::{Client, Ctx, Event, Frame, State};

#[derive(Default)]
pub struct UpdateEntrance {
    interface: Interface,
    desk: Desk,
}

enum Drawn {
    OfTheHotel(Arc<ClientContent>),
    OfTheLogin(Arc<UiContent>),
}

impl Drawn {
    fn ui(&self) -> &UiContent {
        match self {
            Self::OfTheHotel(content) => &content.ui,
            Self::OfTheLogin(ui) => ui,
        }
    }
}

impl ModuleDef<Client> for UpdateEntrance {
    const MANIFEST: Manifest = Manifest::new("client_update_entrance")
        .describe("Shows what there is to say about a newer release before the login")
        .deps(&["client_update"])
        .autoload(19)
        .layer(255);
}

fn is_before_the_game(state: &State) -> bool {
    !platform::RUNS_IN_A_PAGE && (state.boot.is_none() || state.updates.keeps_login_waiting())
}

impl UpdateEntrance {
    fn drawn(&self, state: &State) -> Option<Drawn> {
        match &state.boot {
            Some(boot) => Some(Drawn::OfTheHotel(boot.content.clone())),
            None => self.interface.ready().map(Drawn::OfTheLogin),
        }
    }
}

impl Module<Client> for UpdateEntrance {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let state = &mut *ctx.state;
        if state.boot.is_some() {
            self.interface = Interface::default();
        }
        if !is_before_the_game(state) {
            return self.desk.clear();
        }
        if state.updates.prompt().is_some() && state.boot.is_none() && !state.loading.visible {
            self.interface.ask(state);
        }
        self.interface.follow();
        if let Some(drawn) = self.drawn(state) {
            self.desk.follow(state, drawn.ui());
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::TicketEntered { .. } if !self.desk.is_empty() => ctx.state.updates.put_off_notice(&mut ctx.state.options.updates),
            Event::Click { x, y } => self.desk.click(ctx.state, (x, y)),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(drawn) = self.drawn(ctx.state) {
            self.desk.draw(ctx, frame, drawn.ui());
        }
    }
}
