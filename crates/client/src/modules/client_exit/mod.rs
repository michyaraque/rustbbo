mod texts;
mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use crate::host::{Client, Ctx, Event, Exit, Frame};
use crate::windows::WindowPainter;

const VIEW: &str = "exit_confirm";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Exit(Exit),
    Cancel,
}

fn classify(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|p| match p.as_str() {
        "quit" => Some(Answer::Exit(Exit::Quit)),
        "login" => Some(Answer::Exit(Exit::Login)),
        "cancel" | "header_button_close" => Some(Answer::Cancel),
        _ => None,
    })
}

#[derive(Default)]
pub struct ExitConfirm {
    window: Option<Window>,
    screen: (i32, i32),
}

impl ModuleDef<Client> for ExitConfirm {
    const MANIFEST: Manifest = Manifest::new("client_exit")
        .views(views::VIEWS)
        .describe("Asks whether to close the client or go back to the login")
        .autoload(17)
        .layer(205);
}

impl ExitConfirm {
    fn open(&mut self, ctx: &mut Ctx) {
        if self.window.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else {
            ctx.state.exit = Some(Exit::Quit);
            return;
        };
        let state = &mut *ctx.state;
        let captions = texts::for_hotel(state.net.hotel.as_deref()).captions();
        let Some(dialog) = state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions) else {
            state.exit = Some(Exit::Quit);
            return;
        };
        self.window = Some(crate::windows::modal::window(dialog.root.into_node()));
        self.screen = (0, 0);
    }
}

impl Module<Client> for ExitConfirm {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ExitRequested => self.open(ctx),
            Event::Hover { x, y } => {
                if let Some(window) = self.window.as_mut() {
                    window.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } => {
                let Some(window) = self.window.as_ref() else { return };
                let Some(answer) = window.hit(x as i32, y as i32).and_then(|p| classify(&p)) else { return };
                if let Answer::Exit(exit) = answer {
                    ctx.state.exit = Some(exit);
                }
                self.window = None;
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(window) = self.window.as_mut() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        let screen = state.screen.size();
        if screen != self.screen {
            self.screen = screen;
            crate::windows::modal::fit(window, screen);
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
        state.ui.activate(window.id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn each_button_answers_the_dialog() {
        assert_eq!(classify(&path(&["", "frame", "footer", "quit"])), Some(Answer::Exit(Exit::Quit)));
        assert_eq!(classify(&path(&["", "frame", "footer", "login"])), Some(Answer::Exit(Exit::Login)));
        assert_eq!(classify(&path(&["", "frame", "cancel"])), Some(Answer::Cancel));
        assert_eq!(classify(&path(&["", "frame", "header_button_close"])), Some(Answer::Cancel));
        assert_eq!(classify(&path(&["", "frame", "question"])), None);
    }
}
