mod dialogs;
mod downloads;
mod jobs;
mod machine;
mod release;
mod signature;
mod source;
mod texts;
mod updater;
mod views;
mod workshop;

use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use self::dialogs::{Place, Writer};
use self::machine::Prompt;
pub use self::machine::Status;
use self::updater::{Game, Next};
pub use self::updater::{UpdateRequest, Updater};
use crate::host::{Client, Ctx, Event, Exit, Frame, State};
use crate::windows::{WindowPainter, panel};

const TOP: i32 = 8;

struct Shown {
    prompt: Prompt,
    window: Window,
    place: Place,
    screen: (i32, i32),
    percent: Option<u8>,
}

#[derive(Default)]
pub struct UpdateWindows {
    shown: Option<Shown>,
    drag: panel::Drag,
}

impl ModuleDef<Client> for UpdateWindows {
    const MANIFEST: Manifest = Manifest::new("client_update")
        .views(views::VIEWS)
        .describe("Looks for newer releases of the client and installs them when the user says so")
        .autoload(18)
        .layer(195);
}

fn go_on(state: &mut State, next: Next) {
    if next == Next::Quit {
        state.exit = Some(Exit::Quit);
    }
}

fn open(state: &mut State, prompt: Prompt) -> Option<Shown> {
    let boot = state.boot.clone()?;
    let writer = Writer {
        texts: texts::for_hotel(state.net.hotel.as_deref()),
        shop: state.updates.shop()?,
        keep_previous: state.options.updates.keep_previous,
    };
    let dialog = writer.write(&prompt);
    let mut window = state.views.window(dialog.view, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &dialog.captions)?;
    if prompt == Prompt::Working {
        window.show("header_button_close", false);
    }
    Some(Shown { prompt, window, place: dialog.place(), screen: (0, 0), percent: None })
}

impl Shown {
    fn settle(&mut self, state: &State) {
        let screen = state.screen.size();
        if screen != self.screen {
            self.screen = screen;
            match self.place {
                Place::Top => self.window.origin = ((screen.0 - self.window.root.rect.w) / 2, TOP),
                Place::Middle => self.window.center(screen),
            }
        }
        let Status::Downloading(_, percent) = state.updates.status() else { return };
        if self.percent != Some(percent) {
            self.percent = Some(percent);
            let width = self.window.rect_of(dialogs::BAR).map_or(0, |bar| bar.w) * i32::from(percent) / 100;
            if let Some(fill) = self.window.node_mut(dialogs::BAR_FILL) {
                fill.visible = width > 0;
                fill.rect.w = width;
            }
        }
    }
}

impl UpdateWindows {
    fn follow(&mut self, state: &mut State) {
        let prompt = state.updates.prompt();
        if prompt == self.shown.as_ref().map(|shown| &shown.prompt) || (prompt.is_some() && state.loading.visible) {
            return;
        }
        let prompt = prompt.cloned();
        self.drag.release();
        self.shown = prompt.and_then(|prompt| open(state, prompt));
        if let Some(shown) = self.shown.as_ref().filter(|shown| shown.place == Place::Middle) {
            state.ui.activate(shown.window.id());
        }
    }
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
        self.follow(state);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let state = &mut *ctx.state;
        match *event {
            Event::Update(request) => {
                let next = state.updates.request(request, &mut state.options.updates);
                go_on(state, next);
            }
            Event::Press { x, y } => {
                if let Some(shown) = &self.shown {
                    self.drag.press(&shown.window, &state.ui, x as i32, y as i32);
                }
            }
            Event::Hover { x, y } => {
                if let Some(shown) = &mut self.shown {
                    self.drag.hover(&mut shown.window, x as i32, y as i32);
                }
            }
            Event::Release { .. } => self.drag.release(),
            Event::Wheel { steps, x, y } => {
                if let Some(shown) = &mut self.shown {
                    panel::wheel(&mut shown.window, steps, x as i32, y as i32);
                }
            }
            Event::Click { x, y } => {
                let Some(shown) = &self.shown else { return };
                let answer = panel::clicked(&shown.window, &state.ui, x as i32, y as i32).and_then(|path| dialogs::choice(&path));
                if let Some(choice) = answer {
                    let next = state.updates.answer(choice, &mut state.options.updates);
                    go_on(state, next);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(shown), Some(boot)) = (&mut self.shown, state.boot.clone()) else { return };
        shown.settle(state);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut shown.window, &mut state.ui);
    }
}
