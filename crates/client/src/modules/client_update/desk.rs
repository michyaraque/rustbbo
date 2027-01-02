use assets::gamedata::Variables;
use ui::window::{CLOSE_BUTTON, Window};

use super::dialogs::{self, Place, Writer};
use super::machine::{Prompt, Status};
use super::texts::{self, Texts};
use super::updater::Next;
use crate::content::UiContent;
use crate::host::{Ctx, Exit, Frame, State};
use crate::windows::{WindowPainter, panel};

const TOP: i32 = 8;

struct Shown {
    prompt: Prompt,
    texts: &'static Texts,
    window: Window,
    place: Place,
    screen: (i32, i32),
    percent: Option<u8>,
}

#[derive(Default)]
pub struct Desk {
    shown: Option<Shown>,
}

pub fn go_on(state: &mut State, next: Next) {
    if next == Next::Quit {
        state.exit = Some(Exit::Quit);
    }
}

fn open(state: &mut State, ui: &UiContent, prompt: Prompt) -> Option<Shown> {
    let texts = texts::for_hotel(state.language_hotel());
    let writer = Writer { texts, shop: state.updates.shop()?, keep_previous: state.options.updates.keep_previous };
    let dialog = writer.write(&prompt);
    let mut window = state.views.window(dialog.view, ui, &Variables::default(), &mut state.text, &dialog.captions)?;
    if prompt == Prompt::Working {
        window.show(CLOSE_BUTTON, false);
    }
    let place = if state.loading.visible { Place::Middle } else { dialog.place() };
    Some(Shown { prompt, texts, window, place, screen: (0, 0), percent: None })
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

impl Desk {
    pub fn follow(&mut self, state: &mut State, ui: &UiContent) {
        let texts = texts::for_hotel(state.language_hotel());
        let prompt = state.updates.prompt();
        let is_shown = match (&self.shown, prompt) {
            (Some(shown), Some(prompt)) => shown.prompt == *prompt && std::ptr::eq(shown.texts, texts),
            (shown, prompt) => shown.is_none() && prompt.is_none(),
        };
        if is_shown {
            return;
        }
        let prompt = prompt.cloned();
        self.shown = prompt.and_then(|prompt| open(state, ui, prompt));
        if let Some(shown) = self.shown.as_ref().filter(|shown| shown.place == Place::Middle) {
            state.ui.activate(shown.window.id());
        }
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_none()
    }

    pub fn clear(&mut self) {
        self.shown = None;
    }

    pub fn click(&self, state: &mut State, (x, y): (f32, f32)) {
        let Some(shown) = &self.shown else { return };
        let answer = panel::clicked(&shown.window, &state.ui, x as i32, y as i32).and_then(|path| dialogs::choice(&path));
        if let Some(choice) = answer {
            let next = state.updates.answer(choice, &mut state.options.updates);
            go_on(state, next);
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, ui: &UiContent) {
        let state = &mut *ctx.state;
        let Some(shown) = &mut self.shown else { return };
        shown.settle(state);
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut shown.window, &mut state.ui);
    }
}
