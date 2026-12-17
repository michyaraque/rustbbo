use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::window::Window;

use crate::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame};
use crate::notification::HelpRequest;
use crate::wallet::{DUCKETS, Wallet};
use crate::windows::WindowPainter;

const DIAMONDS: i32 = 5;
const ZERO_CLUB: &str = "purse.clubdays.zero.amount.text";
const DUCKETS_INFO: &str = "ducket_info";
const LOYALTY_POINTS_INFO: &str = "loyalty_info";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PurseClick {
    Help,
    Settings,
    Logout,
    Duckets,
    Diamonds,
    Unported,
}

fn classify(path: &[String]) -> Option<PurseClick> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "help_button" => Some(PurseClick::Help),
        "settings_button" => Some(PurseClick::Settings),
        "logout_button" => Some(PurseClick::Logout),
        "ducket_count_button" => Some(PurseClick::Duckets),
        "diamond_count_button" => Some(PurseClick::Diamonds),
        "earnings_button" | "hc_join_button" | "credit_count_button" => Some(PurseClick::Unported),
        _ => None,
    })
}

#[derive(Default)]
pub struct Purse {
    window: Option<Window>,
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
    fn refresh(&mut self, wallet: &Wallet, club: String) {
        let (credits, duckets, diamonds) = (wallet.credits, wallet.points(DUCKETS), wallet.points(DIAMONDS));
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
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let wallet = &mut ctx.state.wallet;
        match name {
            "CreditBalance" => {
                if let Ok(balance) = r.str() {
                    wallet.credits = balance.split('.').next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    self.dirty = true;
                }
            }
            "ActivityPoints" => {
                for _ in 0..r.int().unwrap_or(0).max(0) {
                    let (Ok(kind), Ok(amount)) = (r.int(), r.int()) else { break };
                    wallet.set_points(kind, amount);
                    self.dirty = true;
                }
            }
            "ActivityPointNotification" => {
                if let (Ok(amount), Ok(_), Ok(kind)) = (r.int(), r.int(), r.int()) {
                    wallet.set_points(kind, amount);
                    self.dirty = true;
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
            Event::Click { x, y } => match window.hit(x as i32, y as i32).as_deref().and_then(classify) {
                Some(PurseClick::Logout) => ctx.state.exit = true,
                Some(PurseClick::Settings) => ctx.emit(Event::ToggleSettings),
                Some(PurseClick::Help) => ctx.emit(Event::Help(HelpRequest::Toggle)),
                Some(PurseClick::Duckets) => ctx.emit(Event::OpenCatalogPage(DUCKETS_INFO.into())),
                Some(PurseClick::Diamonds) => ctx.emit(Event::OpenCatalogPage(LOYALTY_POINTS_INFO.into())),
                Some(other) => log::info!("purse: {other:?} is not ported yet"),
                None => {}
            },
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
            self.refresh(&ctx.state.wallet, boot.gamedata.texts.get(ZERO_CLUB).unwrap_or_else(|| "Get".into()));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_to_the_nearest_named_button() {
        assert_eq!(classify(&path(&["purse", "grid_purse", "logout_button"])), Some(PurseClick::Logout));
        assert_eq!(classify(&path(&["purse", "help_button", "label"])), Some(PurseClick::Help));
        assert_eq!(classify(&path(&["purse", "ducket_count_button", "ducket_count"])), Some(PurseClick::Duckets));
        assert_eq!(classify(&path(&["purse", "grid_purse"])), None);
    }
}
