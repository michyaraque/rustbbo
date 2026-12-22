mod release;
mod texts;
mod views;

use crossbeam_channel::Receiver;
use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use self::release::Release;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const VIEW: &str = "update_notice";
const URL: &str = "client.update.url";
const DEFAULT_URL: &str = "https://api.github.com/repos/michyaraque/rustbbo/releases/latest";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const TOP: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Download,
    Later,
}

fn classify(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|p| match p.as_str() {
        "download" => Some(Answer::Download),
        "later" | "header_button_close" => Some(Answer::Later),
        _ => None,
    })
}

#[derive(Default)]
pub struct UpdateNotice {
    checking: Option<Receiver<Option<Release>>>,
    started: bool,
    release: Option<Release>,
    window: Option<Window>,
    screen: (i32, i32),
}

impl ModuleDef<Client> for UpdateNotice {
    const MANIFEST: Manifest = Manifest::new("client_update")
        .views(views::VIEWS)
        .describe("Tells when a newer release of the client is out")
        .autoload(18)
        .layer(195);
}

impl UpdateNotice {
    fn open(&mut self, ctx: &mut Ctx, release: &Release) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = texts::for_hotel(ctx.state.net.hotel.as_deref());
        let captions = [
            ("update_frame", texts.title.to_string()),
            ("headline", texts.headline.to_string()),
            ("detail", texts::detail(texts, release.version(), CURRENT)),
            ("later", texts.later.to_string()),
            ("download", texts.download.to_string()),
        ];
        let state = &mut *ctx.state;
        self.window = state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions);
        self.screen = (0, 0);
    }
}

impl Module<Client> for UpdateNotice {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if !platform::RUNS_IN_A_PAGE
            && !self.started
            && let Some(boot) = ctx.state.boot.as_ref()
        {
            self.started = true;
            let url = boot.gamedata.variables.get(URL).unwrap_or_else(|| DEFAULT_URL.into());
            self.checking = Some(release::check(ctx.state.assets.http.clone(), url, CURRENT));
        }
        if let Some(Ok(found)) = self.checking.as_ref().map(Receiver::try_recv) {
            self.checking = None;
            self.release = found;
        }
        if self.window.is_none()
            && !ctx.state.loading.visible
            && let Some(release) = self.release.take()
        {
            self.open(ctx, &release);
            self.release = self.window.is_some().then_some(release);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Hover { x, y } => {
                if let Some(window) = self.window.as_mut() {
                    window.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } => {
                let Some(window) = self.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x as i32, y as i32)) else { return };
                let Some(answer) = window.hit(x as i32, y as i32).and_then(|p| classify(&p)) else { return };
                if answer == Answer::Download
                    && let Some(release) = self.release.as_ref()
                {
                    crate::engine::browser::open(&release.html_url);
                }
                self.window = None;
                self.release = None;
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
            window.origin = ((screen.0 - window.root.rect.w) / 2, TOP);
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_buttons_download_or_put_it_off() {
        assert_eq!(classify(&path(&["update_frame", "footer", "download"])), Some(Answer::Download));
        assert_eq!(classify(&path(&["update_frame", "footer", "later"])), Some(Answer::Later));
        assert_eq!(classify(&path(&["update_frame", "header_button_close"])), Some(Answer::Later));
        assert_eq!(classify(&path(&["update_frame", "detail"])), None);
    }
}
