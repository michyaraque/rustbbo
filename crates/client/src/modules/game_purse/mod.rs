use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::window::Window;

use crate::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const DUCKETS: i32 = 0;
const DIAMONDS: i32 = 5;
const ZERO_CLUB: &str = "purse.clubdays.zero.amount.text";

#[derive(Default)]
pub struct Purse {
    window: Option<Window>,
    credits: i32,
    points: Vec<(i32, i32)>,
    dirty: bool,
}

impl ModuleDef<Client> for Purse {
    const MANIFEST: Manifest = Manifest::new("game_purse")
        .describe("Credits, duckets and diamonds in the top right corner")
        .autoload(36)
        .packets(&["CreditBalance", "ActivityPoints", "ActivityPointNotification"])
        .layer(96);
}

impl Purse {
    fn set_points(&mut self, kind: i32, amount: i32) {
        match self.points.iter_mut().find(|(k, _)| *k == kind) {
            Some(entry) => entry.1 = amount,
            None => self.points.push((kind, amount)),
        }
        self.dirty = true;
    }

    fn points(&self, kind: i32) -> i32 {
        self.points.iter().find(|(k, _)| *k == kind).map_or(0, |(_, v)| *v)
    }

    fn refresh(&mut self, club: String) {
        let (credits, duckets, diamonds) = (self.credits, self.points(DUCKETS), self.points(DIAMONDS));
        let Some(window) = self.window.as_mut() else { return };
        window.caption("credit_count", credits.to_string());
        window.caption("ducket_count", duckets.to_string());
        window.caption("diamond_count", diamonds.to_string());
        window.caption("days", club);
        window.arrange();
        self.dirty = false;
    }
}

impl Module<Client> for Purse {
    fn packet(&mut self, _ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "CreditBalance" => {
                if let Ok(balance) = r.str() {
                    self.credits = balance.split('.').next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    self.dirty = true;
                }
            }
            "ActivityPoints" => {
                for _ in 0..r.int().unwrap_or(0).max(0) {
                    let (Ok(kind), Ok(amount)) = (r.int(), r.int()) else { break };
                    self.set_points(kind, amount);
                }
            }
            "ActivityPointNotification" => {
                if let (Ok(amount), Ok(_), Ok(kind)) = (r.int(), r.int(), r.int()) {
                    self.set_points(kind, amount);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(window) = self.window.as_mut() else { return };
        match *event {
            Event::Authenticated { .. } => ctx.send("GetCreditsInfo", |_| {}),
            Event::Hover { x, y } => window.hover(x as i32, y as i32, false),
            Event::Click { x, y } => {
                if let Some(item) = window.hit(x as i32, y as i32).and_then(|p| p.last().cloned()) {
                    log::info!("purse: {item} is not ported yet");
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.window.is_none() {
            self.window = Some(Window::new(ui.purse.root.clone()));
            self.dirty = true;
        }
        if self.dirty {
            self.refresh(boot.gamedata.texts.get(ZERO_CLUB).unwrap_or_else(|| "Get".into()));
            if let Some(window) = self.window.as_mut() {
                crate::windows::autosize(window, ui, &mut ctx.state.text);
            }
        }
        let state = &mut *ctx.state;
        let Some(window) = self.window.as_mut() else { return };
        state.extensions.attach(Extension::Purse, window.root.rect.h);
        let top = state.extensions.top(Extension::Purse).unwrap_or_default();
        window.origin = (Extensions::left(state.screen.width), top);
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
