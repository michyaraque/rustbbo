mod prizes;
mod recycler;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RecyclerFinished, RecyclerPrizeLevel, RecyclerStatus, parse_recycler_prizes};
use proto::wire::{Reader, WireResult};
use render::Quad;

use self::prizes::Prizes;
use self::recycler::{Recycler, System};
use super::view::CatalogView;
use crate::host::{Client, Ctx, Event};

pub const PACKETS: [&str; 3] = ["RecyclerStatus", "RecyclerFinished", "RecyclerPrizes"];
const LAYOUTS: [(&str, &str); 2] = [("recycler", "layout_recycler"), ("recycler_prizes", "layout_recycler_prizes")];

pub fn layout(code: &str) -> Option<(&'static str, &'static str)> {
    LAYOUTS.into_iter().find(|(known, _)| *known == code)
}

#[derive(Default)]
pub struct SpecialPages;

impl ModuleDef<Client> for SpecialPages {
    const MANIFEST: Manifest = Manifest::new("game_catalog_special")
        .views(views::VIEWS)
        .describe("Views of the shop pages with a machine or a chooser of their own")
        .deps(&["game_catalog"])
        .autoload(41);
}

impl Module<Client> for SpecialPages {}

enum Page {
    Recycler(Box<Recycler>),
    Prizes(Box<Prizes>),
}

#[derive(Default)]
pub struct Special {
    page: Option<Page>,
    system: System,
    prizes: Option<Vec<RecyclerPrizeLevel>>,
    awake: bool,
}

impl Special {
    pub fn open(&mut self, ctx: &mut Ctx, view: &mut CatalogView) {
        self.close(ctx);
        if view.has(recycler::WIDGET) {
            self.page = Recycler::open(ctx, &mut view.window).map(|recycler| Page::Recycler(Box::new(recycler)));
        } else if view.has(prizes::WIDGET) {
            let mut page = Prizes::open(ctx, &mut view.window, self.prizes.as_deref());
            if let Some(levels) = &self.prizes {
                page.fill(ctx, view, levels);
            }
            self.page = Some(Page::Prizes(Box::new(page)));
        }
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        self.awake = false;
        if let Some(Page::Recycler(mut recycler)) = self.page.take() {
            recycler.close(ctx, self.system);
        }
    }

    pub fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader, view: Option<&mut CatalogView>) -> WireResult<()> {
        match name {
            "RecyclerStatus" => {
                let status = RecyclerStatus::parse(r)?;
                match (&mut self.page, view) {
                    (Some(Page::Recycler(recycler)), Some(view)) => {
                        recycler.receive_status(ctx, &mut view.window, &mut self.system, status);
                    }
                    _ => self.system.set(status, ctx.time()),
                }
            }
            "RecyclerFinished" => {
                let finished = RecyclerFinished::parse(r)?;
                if let (Some(Page::Recycler(recycler)), Some(view)) = (&mut self.page, view) {
                    recycler.receive_result(ctx, &mut view.window, self.system, finished);
                }
            }
            _ => {
                let levels = parse_recycler_prizes(r)?;
                if let (Some(Page::Prizes(page)), Some(view)) = (&mut self.page, view)
                    && !page.is_filled()
                {
                    page.fill(ctx, view, &levels);
                }
                self.prizes = Some(levels);
            }
        }
        Ok(())
    }

    pub fn event(&mut self, ctx: &mut Ctx, view: &mut CatalogView, event: &Event) {
        let Some(Page::Recycler(recycler)) = &mut self.page else { return };
        match event {
            Event::Recycler(event) => recycler.offered(ctx, &mut view.window, self.system, event),
            &Event::Release { x, y } if view.window.accepts(&ctx.state.ui, x as i32, y as i32) => {
                let path = view.window.hit(x as i32, y as i32).unwrap_or_default();
                recycler.dropped(ctx, &mut view.window, self.system, &path);
            }
            _ => {}
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, view: &mut CatalogView, path: &[String]) -> bool {
        match &mut self.page {
            Some(Page::Recycler(recycler)) => {
                recycler.click(ctx, &mut view.window, self.system, path);
                false
            }
            Some(Page::Prizes(prizes)) => prizes.click(ctx.state, &mut view.window, path),
            None => false,
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx, view: &mut CatalogView, shown: bool) {
        let Some(Page::Recycler(recycler)) = &mut self.page else { return };
        if self.awake != shown {
            self.awake = shown;
            if shown {
                recycler.activate(ctx, &mut view.window, self.system);
            } else {
                recycler.close(ctx, self.system);
            }
        }
        if shown {
            recycler.update(ctx, &mut view.window, &mut self.system);
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx) {
        if let Some(Page::Prizes(prizes)) = &mut self.page {
            prizes.draw(ctx);
        }
    }

    pub fn slots<'a>(&'a self, slots: &mut Vec<(&'a str, &'a [Quad])>) {
        match &self.page {
            Some(Page::Recycler(recycler)) => recycler.slots(slots),
            Some(Page::Prizes(prizes)) => prizes.slots(slots),
            None => {}
        }
    }
}
