mod rewards;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetIncomeRewardStatus, IncomeRewardClaim, IncomeRewardClaimResponse, IncomeRewardStatus};
use proto::wire::Reader;

use self::view::{Action, EarningsView, Features};
use crate::activity_points::flag;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};
use crate::notification::{Notification, NotificationStyle};
use crate::wallet::DUCKETS;
use crate::windows::WindowPainter;

const LINK_PREFIX: &str = "habboUI";
const LINK_OPEN: &str = "open";
const LINK_VAULT: &str = "vault";
const VAULT_LINK: &str = "habboUI/open/vault";
const NEW_EARNING: &str = "${notification.earning.new}";
const LIMIT_TITLE: &str = "${generic.alert.title}";
const LIMIT_TEXT: &str = "${earning.exceeding_limit}";
const SOFT_LIMIT: &str = "duckets.soft_limit";
const GAMES_ICON: &str = "games_icon_enabled";
const GAME_EARNINGS: &str = "wired.game_earnings";

#[derive(Default)]
pub struct Earnings {
    view: Option<EarningsView>,
    placed: bool,
    activate: bool,
    drag: Option<(i32, i32)>,
    status_seen: bool,
    indicator: bool,
}

impl ModuleDef<Client> for Earnings {
    const MANIFEST: Manifest = Manifest::new("game_catalog_earnings")
        .views(views::VIEWS)
        .describe("Earnings window opened from the purse, with its rewards and claims")
        .autoload(41)
        .layer(113)
        .packets(&["IncomeRewardStatus", "IncomeRewardClaimResponse", "IncomeRewardNotification"]);
}

fn opens_vault(link: &str) -> bool {
    let parts: Vec<&str> = link.split('/').collect();
    parts.len() >= 3 && parts[0] == LINK_PREFIX && parts[1] == LINK_OPEN && parts[2] == LINK_VAULT
}

impl Earnings {
    fn set_indicator(&mut self, ctx: &mut Ctx, showing: bool) {
        self.indicator = showing;
        ctx.emit(Event::EarningsIndicator(showing));
    }

    fn show(&mut self, ctx: &mut Ctx) {
        if self.indicator {
            self.set_indicator(ctx, false);
        }
        ctx.post(&GetIncomeRewardStatus);
        if self.view.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let features = Features {
            games_icon: flag(&boot.gamedata.variables, GAMES_ICON),
            game_earnings: flag(&boot.gamedata.variables, GAME_EARNINGS),
        };
        let mut view = EarningsView::build(&boot.content.ui.catalog.earnings.root, features);
        crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
        self.view = Some(view);
        self.placed = false;
        self.activate = true;
    }

    fn close(&mut self) {
        self.view = None;
        self.drag = None;
    }

    fn on_status(&mut self, ctx: &mut Ctx, status: IncomeRewardStatus) {
        if let Some(view) = self.view.as_mut() {
            view.on_data(&status.0);
        }
        if self.status_seen {
            return;
        }
        self.status_seen = true;
        if rewards::unseen(&status.0) {
            self.set_indicator(ctx, true);
        }
    }

    fn on_notification(&mut self, ctx: &mut Ctx) {
        ctx.emit(Event::Notify(Notification::new(NEW_EARNING, NotificationStyle::Earning).link(VAULT_LINK)));
        if self.view.is_some() {
            ctx.post(&GetIncomeRewardStatus);
            return;
        }
        self.set_indicator(ctx, true);
    }

    fn claim(&mut self, ctx: &mut Ctx, category: i8) {
        let Some(view) = self.view.as_ref() else { return };
        let claimed = view.duckets(category);
        let owned = i64::from(ctx.state.wallet.points(DUCKETS));
        let variables = ctx.state.boot.as_ref().map(|b| &b.gamedata.variables);
        let limit = variables.and_then(|v| v.get(SOFT_LIMIT)).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(i64::MAX);
        if rewards::exceeds_soft_limit(claimed, owned, limit) {
            ctx.emit(Event::Alert(Alert {
                kind: AlertKind::ConfirmThen(ConfirmAction::ClaimIncomeReward(category)),
                title: LIMIT_TITLE.into(),
                summary: LIMIT_TEXT.into(),
            }));
            return;
        }
        self.perform_claim(ctx, category);
    }

    fn perform_claim(&mut self, ctx: &mut Ctx, category: i8) {
        let Some(view) = self.view.as_mut() else { return };
        if let Some(button) = rewards::claim_button(category) {
            view.set_enabled(&button, false);
        }
        ctx.post(&IncomeRewardClaim { category });
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|v| v.window.accepts(&ctx.state.ui, x, y)) else { return };
        let Some(path) = view.window.hit(x, y) else { return };
        match view::classify(&path) {
            Some(Action::Close) => self.close(),
            Some(Action::Claim(category)) if rewards::claim_button(category).is_some_and(|b| view.enabled(&b)) => self.claim(ctx, category),
            Some(Action::Claim(_)) | None => {}
        }
    }
}

impl Module<Client> for Earnings {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "IncomeRewardStatus" => {
                if let Ok(status) = IncomeRewardStatus::parse(r) {
                    self.on_status(ctx, status);
                }
            }
            "IncomeRewardClaimResponse" => {
                if let (Ok(response), Some(view)) = (IncomeRewardClaimResponse::parse(r), self.view.as_mut()) {
                    view.on_claim_response(response.category, response.result);
                }
            }
            "IncomeRewardNotification" => self.on_notification(ctx),
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => ctx.post(&GetIncomeRewardStatus),
            Event::ClientLink(link) if opens_vault(link) => self.show(ctx),
            Event::Confirmed(ConfirmAction::ClaimIncomeReward(category)) => self.perform_claim(ctx, *category),
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(w) = self.view.as_ref().map(|v| &v.window).filter(|w| w.drag_handle(x, y)) {
                    self.drag = Some((x - w.origin.0, y - w.origin.1));
                }
            }
            Event::Release { .. } => self.drag = None,
            &Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(w) = self.view.as_mut().map(|v| &mut v.window) {
                    if let Some((dx, dy)) = self.drag {
                        w.origin = (x - dx, y - dy);
                    }
                    w.hover(x, y, false);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(view) = self.view.as_mut() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        if !self.placed {
            let (screen, b) = ((ctx.state.screen.width as i32, ctx.state.screen.height as i32), view.window.root.rect);
            view.window.origin = ((screen.0 - b.w) / 2 - b.x, (screen.1 - b.h) / 2 - b.y);
            self.placed = true;
        }
        let state = &mut *ctx.state;
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut view.window, &mut state.ui);
        if self.activate {
            state.ui.activate(view.window.id());
            self.activate = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_vault_link_opens_the_window() {
        assert!(opens_vault(VAULT_LINK));
        assert!(opens_vault("habboUI/open/vault/extra"));
        assert!(!opens_vault("habboUI/open/hccenter"));
        assert!(!opens_vault("habboUI/open"));
    }
}
