mod page;
mod scroll;
mod view;
mod views;

use assets::fetch::Fetcher;
use bytes::Bytes;
use framework::{Manifest, Module, ModuleDef};

use self::page::{Page, URL_VARIABLE, page_of, page_url};
use self::scroll::WHEEL_DELTA;
use self::view::PageView;
use crate::host::{Client, Ctx, Event, Frame};

const NAME: &str = "client_pages";
const WORKERS: usize = 1;

fn decode(bytes: Bytes) -> Result<Page, String> {
    String::from_utf8(bytes.to_vec()).map(|text| Page::parse(&text)).map_err(|e| e.to_string())
}

#[derive(Default)]
pub struct Pages {
    view: Option<PageView>,
    fetcher: Option<Fetcher<Page>>,
}

impl ModuleDef<Client> for Pages {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS).describe("Help pages opened from habbopages links").autoload(32).layer(115);
}

impl Pages {
    fn open(&mut self, ctx: &mut Ctx, page: &str) {
        let Some(base) = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(URL_VARIABLE)) else { return };
        let url = page_url(&base, page, &ctx.state.settings.gamedata);
        let http = ctx.state.assets.http.clone();
        let fetcher = self.fetcher.get_or_insert_with(|| Fetcher::new(http, WORKERS));
        fetcher.request(&url, &url, decode);
    }

    fn arrived(&mut self, ctx: &mut Ctx) {
        let Some(fetcher) = self.fetcher.as_mut() else { return };
        while let Some(done) = fetcher.poll() {
            let page = match done.result {
                Ok(page) => page,
                Err(e) => {
                    log::warn!("help page download failed: {e}");
                    continue;
                }
            };
            let Some(boot) = ctx.state.boot.as_ref() else { return };
            let pages = &boot.content.ui.pages;
            let view = self.view.get_or_insert_with(|| PageView::new(&pages.window.root, pages.style_sheet.clone()));
            view.show(&page);
            ctx.state.ui.activate(view.window.id());
        }
    }

    fn visible(&mut self) -> Option<&mut PageView> {
        self.view.as_mut().filter(|v| v.window.visible)
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_mut().filter(|v| v.window.accepts(&ctx.state.ui, x, y)) else { return };
        if view.closes(x, y) {
            view.window.visible = false;
            return;
        }
        if let Some(link) = view.link_at(x, y) {
            ctx.emit(Event::ClientLink(link));
        }
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_mut().filter(|v| v.window.accepts(&ctx.state.ui, x, y)) else { return };
        if view.press(x, y) {
            return;
        }
        if view.window.drag_handle(x, y) {
            view.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        let Some(view) = self.visible() else { return };
        if let Some((dx, dy)) = view.drag {
            view.window.origin = (x - dx, y - dy);
        }
        view.drag_lift(y);
        view.window.hover(x, y, false);
    }
}

impl Module<Client> for Pages {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) => {
                if let Some(page) = page_of(link) {
                    self.open(ctx, &page);
                }
            }
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            &Event::Hover { x, y } => self.hover(x as i32, y as i32),
            Event::Release { .. } => {
                if let Some(view) = self.view.as_mut() {
                    view.release();
                }
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(view) = self.visible() {
                    view.wheel(x as i32, y as i32, steps as f64 * WHEEL_DELTA);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.arrived(ctx);
        let Some(view) = self.view.as_mut() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        view.draw(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay, &mut state.ui);
    }
}
