mod club;
mod plugins;
mod seasonal;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::layout::Node;
use ui::window::Window;

use self::club::ClubArea;
use self::seasonal::{FIRST_SLOT, SeasonalIndicator};
use crate::additions::PLUGINS_LINK;
use crate::session::activity_points::{DIAMONDS, diamonds_enabled};
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::club::open_center;
use crate::session::notification::HelpRequest;
use crate::session::wallet::{self, DUCKETS, Wallet};
use crate::widgets::spotlight::Source;
use crate::windows::{GUTTER, WindowPainter, autosize, fitting_width};

const DUCKETS_INFO: &str = "ducket_info";
const LOYALTY_POINTS_INFO: &str = "loyalty_info";
const VAULT_LINK: &str = "habboUI/open/vault";
const CONTENTS: &str = "purse_contents";
const SETTINGS_BUTTON: &str = "settings_button";
const CINEMATIC_SETTINGS: &str = "cinematic_settings_button";
const EARNINGS: &str = "earnings_button";
const EARNINGS_TITLE: &str = "earnings";
const EARNINGS_UNSEEN: &str = "earnings_unseen_indicator";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PurseClick {
    Help,
    Settings,
    Plugins,
    Logout,
    Duckets,
    Diamonds,
    Earnings,
    Club,
    Credits,
}

fn classify(path: &[String]) -> Option<PurseClick> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "help_button" => Some(PurseClick::Help),
        SETTINGS_BUTTON | CINEMATIC_SETTINGS => Some(PurseClick::Settings),
        plugins::BUTTON => Some(PurseClick::Plugins),
        "logout_button" => Some(PurseClick::Logout),
        "ducket_count_button" => Some(PurseClick::Duckets),
        "diamond_count_button" => Some(PurseClick::Diamonds),
        EARNINGS => Some(PurseClick::Earnings),
        "hc_join_button" => Some(PurseClick::Club),
        "credit_count_button" => Some(PurseClick::Credits),
        _ => None,
    })
}

#[derive(Default)]
pub struct Purse {
    window: Option<Window>,
    dirty: bool,
    seasonal: Vec<SeasonalIndicator>,
    earnings_unseen: bool,
    club: ClubArea,
}

fn fit_earnings(window: &mut Window, fitting: impl FnOnce(&Node) -> i32) {
    let Some(button) = window.node_mut(EARNINGS) else { return };
    let width = button.rect.w;
    if let Some(title) = button.find_mut(EARNINGS_TITLE) {
        title.rect.x = title.rect.x.min(width - fitting(title) + GUTTER as i32);
    }
}

impl ModuleDef<Client> for Purse {
    const MANIFEST: Manifest = Manifest::new("game_purse").views(views::VIEWS)
        .describe("Credits, duckets and diamonds in the top right corner")
        .autoload(36)
        .packets(&["CreditBalance", "ActivityPoints", "ActivityPointNotification"])
        .layer(96);
}

impl Purse {
    fn balance_changed(&mut self, kind: i32, amount: i32) {
        for indicator in self.seasonal.iter_mut().filter(|i| i.kind == kind) {
            indicator.on_balance(amount);
        }
    }

    fn create(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let mut window = Window::new(ui.purse.root.clone());
        window.reword(&ctx.state.ui.wording);
        if !diamonds_enabled(&boot.gamedata.variables)
            && let Some(list) = window.node_mut("purse_itemlist")
        {
            list.children.retain(|c| &*c.name != "diamond_count_button");
        }
        window.show(EARNINGS_UNSEEN, self.earnings_unseen);
        if let Some(mut button) = window.root.find(SETTINGS_BUTTON).cloned() {
            button.name = CINEMATIC_SETTINGS.into();
            (button.rect.x, button.rect.y) = (window.root.rect.w - button.rect.w, 0);
            button.visible = false;
            window.root.children.push(button);
        }
        if let Some(title) = ctx.state.additions.plugins_title {
            plugins::share_place(&mut window.root, title);
        }
        self.club.changed(&mut window, &boot.gamedata.texts, &ctx.state.club.membership, ctx.time());
        window.arrange();
        self.window = Some(window);
        self.dirty = true;
        self.seasonal = seasonal::active_types(&boot.gamedata)
            .into_iter()
            .map(|kind| {
                let mut indicator = SeasonalIndicator::new(&ui.purse_seasonal.root, kind, &boot.gamedata);
                indicator.on_balance(ctx.state.wallet.points(kind));
                autosize(&mut indicator.window, ui, &mut ctx.state.text);
                indicator
            })
            .collect();
    }

    fn show_cinematic(window: &mut Window, shown: bool) {
        window.show(CONTENTS, !shown);
        window.show(CINEMATIC_SETTINGS, shown);
        let sized = if shown { CINEMATIC_SETTINGS } else { CONTENTS };
        if let Some(height) = window.root.find(sized).map(|n| n.rect.h).filter(|&height| height != window.root.rect.h) {
            window.root.rect.h = height;
        }
    }

    fn draw_seasonal(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        for (index, indicator) in self.seasonal.iter_mut().enumerate() {
            let id = Extension::SeasonalCurrency(indicator.kind);
            state.extensions.attach_at(id, indicator.window.root.rect.h, FIRST_SLOT + index);
            let Some(top) = state.extensions.top(id) else { continue };
            indicator.window.origin = (Extensions::left(state.screen.width), top);
            indicator.window.anchored = true;
            painter.window(&mut indicator.window, &mut state.ui);
        }
    }

    fn refresh(&mut self, wallet: &Wallet) {
        let (credits, duckets, diamonds) = (wallet.credits, wallet.points(DUCKETS), wallet.points(DIAMONDS));
        let Some(window) = self.window.as_mut() else { return };
        window.caption("credit_count", credits.to_string());
        window.caption("ducket_count", duckets.to_string());
        window.caption("diamond_count", diamonds.to_string());
        self.club.show(window);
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
                    self.balance_changed(kind, amount);
                    self.dirty = true;
                }
            }
            "ActivityPointNotification" => {
                if let (Ok(amount), Ok(_), Ok(kind)) = (r.int(), r.int(), r.int()) {
                    wallet.set_points(kind, amount);
                    self.balance_changed(kind, amount);
                    self.dirty = true;
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, _ctx: &mut Ctx, dt: f32) {
        for indicator in &mut self.seasonal {
            indicator.update(dt);
        }
        if let Some(window) = self.window.as_mut() {
            self.club.animate(window, dt);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::EarningsIndicator(showing) = *event {
            self.earnings_unseen = showing;
            if let Some(window) = self.window.as_mut() {
                window.show(EARNINGS_UNSEEN, showing);
            }
            return;
        }
        if let Event::LanguageChanged = event {
            self.window = None;
            return;
        }
        if let Event::ClubChanged = event {
            if let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.as_ref()) {
                self.club.changed(window, &boot.gamedata.texts, &ctx.state.club.membership, ctx.time());
                self.dirty = true;
            }
            return;
        }
        if let Event::Hover { x, y } = *event {
            for indicator in &mut self.seasonal {
                indicator.hover(x as i32, y as i32);
            }
        }
        if let Event::Click { x, y } = *event
            && self.seasonal.iter().any(|i| i.window.accepts(&ctx.state.ui, x as i32, y as i32))
        {
            if let Some(boot) = ctx.state.boot.as_ref() {
                ctx.emit(Event::OpenCatalogPage(seasonal::catalog_page(&boot.gamedata)));
            }
            return;
        }
        let Some(window) = self.window.as_mut() else { return };
        match *event {
            Event::Authenticated { .. } => ctx.send("GetCreditsInfo", |_| {}),
            Event::Hover { x, y } => window.hover(x as i32, y as i32, false),
            Event::Click { x, y } => match window.hit(x as i32, y as i32).as_deref().and_then(classify) {
                Some(PurseClick::Logout) => ctx.emit(Event::ExitRequested),
                Some(PurseClick::Settings) => ctx.emit(Event::ToggleSettings),
                Some(PurseClick::Plugins) => ctx.emit(Event::ClientLink(PLUGINS_LINK.into())),
                Some(PurseClick::Help) => ctx.emit(Event::Help(HelpRequest::Toggle)),
                Some(PurseClick::Duckets) => ctx.emit(Event::OpenCatalogPage(DUCKETS_INFO.into())),
                Some(PurseClick::Diamonds) => ctx.emit(Event::OpenCatalogPage(LOYALTY_POINTS_INFO.into())),
                Some(PurseClick::Club) => ctx.emit(open_center()),
                Some(PurseClick::Earnings) => ctx.emit(Event::ClientLink(VAULT_LINK.into())),
                Some(PurseClick::Credits) => {
                    if let Some(boot) = ctx.state.boot.as_ref() {
                        wallet::open_shop(&boot.gamedata.variables);
                    }
                }
                None => {}
            },
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.window.is_none() {
            self.create(ctx);
        }
        if self.dirty {
            self.refresh(&ctx.state.wallet);
            if let Some(window) = self.window.as_mut() {
                autosize(window, ui, &mut ctx.state.text);
                fit_earnings(window, |title| fitting_width(ui, &mut ctx.state.text, title));
            }
        }
        let state = &mut *ctx.state;
        let Some(window) = self.window.as_mut() else { return };
        Self::show_cinematic(window, state.cinematic.controls_camera());
        state.extensions.attach(Extension::Purse, window.root.rect.h);
        let top = state.extensions.top(Extension::Purse).unwrap_or_default();
        window.origin = (Extensions::left(state.screen.width), top);
        window.anchored = true;
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
        state.spotlight.offer(Source::Purse, window);
        state.hud.credits = window.rect_of("credit_count");
        self.draw_seasonal(ctx, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_earnings_title_moves_left_to_end_inside_its_button() {
        let rect = |x, w| ui::skin::Rect { x, y: 0, w, h: 17 };
        let title = Node { name: EARNINGS_TITLE.into(), rect: rect(25, 79), ..Node::default() };
        let button = Node { name: EARNINGS.into(), rect: rect(64, 101), children: vec![title], ..Node::default() };
        let mut window = Window::new(Node { children: vec![button], ..Node::default() });
        for (width, left) in [(70, 25), (81, 22), (70, 22)] {
            fit_earnings(&mut window, |_| width);
            assert_eq!(window.root.find(EARNINGS_TITLE).unwrap().rect.x, left);
        }
    }

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_to_the_nearest_named_button() {
        assert_eq!(classify(&path(&["purse", "grid_purse", "logout_button"])), Some(PurseClick::Logout));
        assert_eq!(classify(&path(&["purse", "help_button", "label"])), Some(PurseClick::Help));
        assert_eq!(classify(&path(&["purse", "ducket_count_button", "ducket_count"])), Some(PurseClick::Duckets));
        assert_eq!(classify(&path(&["purse", "hc_join_button", "days"])), Some(PurseClick::Club));
        assert_eq!(classify(&path(&["purse", "plugins_and_settings", "plugins_button"])), Some(PurseClick::Plugins));
        assert_eq!(classify(&path(&["purse", "grid_purse"])), None);
    }
}
