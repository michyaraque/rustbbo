use ui::window::Window;

use super::logos;
use crate::assistant::{Doing, texts};
use crate::host::{Ctx, Event, Frame, State};
use crate::windows::path::has;
use crate::windows::{WindowPainter, panel};

const VIEW: &str = "assistant_doing";
const STOP: &str = "doing_stop";
const TOP: i32 = 10;

#[derive(Default)]
pub struct Strip {
    window: Option<Window>,
    drawn: Option<(Doing, u64)>,
}

impl Strip {
    fn open(state: &mut State) -> Option<Window> {
        let boot = state.boot.clone()?;
        let captions = [(STOP, texts::of(state).stop.to_owned())];
        state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions)
    }

    fn fill(window: &mut Window, state: &State, doing: &Doing, seconds: u64) {
        let texts = texts::of(state);
        let (note, progress) = (&doing.progress.note, &doing.progress.progress);
        let note = if note.is_empty() { texts.thinking } else { note };
        let told = [texts.step(doing.progress.step, doing.progress.spent), format!("{seconds} s"), progress.clone()];
        let told: Vec<&str> = told.iter().map(String::as_str).filter(|part| !part.is_empty()).collect();
        window.caption("doing_title", &*doing.name);
        window.caption("doing_note", note.lines().next().unwrap_or_default());
        window.caption("doing_step", told.join(" · "));
        if let Some(logo) = window.node_mut("doing_logo") {
            logo.visible = doing.progress.service.is_some();
            doing.progress.service.into_iter().for_each(|service| logo.set_image(logos::asset(service)));
        }
    }

    pub fn event(&self, ctx: &mut Ctx, event: &Event) {
        let (Some(window), Some((doing, _)), &Event::Click { x, y }) = (&self.window, &self.drawn, event) else { return };
        if panel::clicked(window, &ctx.state.ui, x as i32, y as i32).is_some_and(|path| has(&path, STOP)) {
            ctx.emit(Event::StopAssistant(doing.plugin.clone()));
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        let state = &mut *ctx.state;
        let Some(doing) = state.assistant.doing().cloned() else {
            (self.window, self.drawn) = (None, None);
            return;
        };
        if self.window.is_none() {
            self.window = Self::open(state);
        }
        let Some(window) = self.window.as_mut() else { return };
        let seconds = (now - doing.since).max(0.0) as u64;
        let seen = (doing, seconds);
        if self.drawn.as_ref() != Some(&seen) {
            Self::fill(window, state, &seen.0, seconds);
            self.drawn = Some(seen);
        }
        let (width, _) = state.screen.size();
        window.origin = ((width - window.root.rect.w) / 2 - window.root.rect.x, TOP - window.root.rect.y);
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
