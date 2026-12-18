mod paid;
mod paid_view;
mod requirements;
mod texts;
mod welcome;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{NameCheck, PaidNameChangeOffer, PurchaseNameChangeResult, parse_name_reservations};
use proto::wire::Reader;
use ui::layout::Node;
use ui::window::Window;

use self::paid::Paid;
use self::paid_view::Measure;
use self::texts::Texts;
use self::welcome::Welcome;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_name_change";
const LINK_ID: &str = "avatareditor";
const LINK_NAME_CHANGE: &str = "namechange";

pub struct Measurer<'a> {
    pub ui: &'a UiContent,
    pub text: &'a mut TextCache,
}

impl Measure for Measurer<'_> {
    fn height(&mut self, node: &Node) -> i32 {
        crate::windows::text_height(self.ui, self.text, node)
    }

    fn autosize(&mut self, window: &mut Window) {
        crate::windows::autosize(window, self.ui, self.text);
    }
}

fn texts(ctx: &Ctx) -> Option<Texts> {
    ctx.state.boot.as_ref().map(|b| Texts(b.gamedata.clone()))
}

#[derive(Default)]
pub struct NameChange {
    paid: Paid,
    welcome: Welcome,
    refresh: bool,
}

impl ModuleDef<Client> for NameChange {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Paid and free user name change").deps(&["game_session"]).autoload(42).layer(114).packets(&[
            "PaidNameChangeOffer",
            "UserNameReservations",
            "UserRights",
            "CreditBalance",
            "ActivityPoints",
            "ActivityPointNotification",
            "CheckUserNameResult",
            "ChangeUserNameResult",
            "PurchaseNameChangeResult",
        ]);
}

fn center(window: &mut Window, placed: &mut bool, screen: (i32, i32)) {
    if *placed {
        return;
    }
    let b = window.root.rect;
    window.origin = ((screen.0 - b.w) / 2 - b.x, (screen.1 - b.h) / 2 - b.y);
    *placed = true;
}

impl Module<Client> for NameChange {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "PaidNameChangeOffer" => {
                if let Ok(offer) = PaidNameChangeOffer::parse(r) {
                    self.paid.on_offer(ctx, offer);
                }
            }
            "UserNameReservations" => {
                if let Ok(list) = parse_name_reservations(r) {
                    self.paid.on_reservations(ctx, list);
                }
            }
            "UserRights" | "CreditBalance" | "ActivityPoints" | "ActivityPointNotification" => self.refresh = true,
            "CheckUserNameResult" => {
                if let Ok(check) = NameCheck::parse(r) {
                    self.paid.on_check(ctx, &check);
                    self.welcome.on_check(ctx, &check);
                }
            }
            "ChangeUserNameResult" => {
                if let Ok(check) = NameCheck::parse(r) {
                    self.welcome.on_change_result(ctx, &check);
                }
            }
            "PurchaseNameChangeResult" => {
                if let Ok(result) = PurchaseNameChangeResult::parse(r) {
                    self.paid.on_purchase(ctx, &result);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) if link.split('/').take(2).eq([LINK_ID, LINK_NAME_CHANGE]) => self.paid.open(ctx),
            Event::StartNameChange => self.welcome.show(ctx),
            Event::Confirmed(action @ (ConfirmAction::PurchaseNameChange | ConfirmAction::ReleaseNameReservation(_))) => {
                self.paid.on_confirmed(ctx, *action);
            }
            &Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if !self.paid.click(ctx, x, y) {
                    self.welcome.click(ctx, x, y);
                }
            }
            &Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                self.paid.press(ctx, x, y);
                self.welcome.press(ctx, x, y);
            }
            Event::Release { .. } => {
                self.paid.drag = None;
                self.welcome.drag = None;
            }
            &Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                self.paid.hover(x, y);
                self.welcome.hover(x, y);
            }
            Event::Submit { focus } if focus.owner == NAME => ctx.state.focus = None,
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if std::mem::take(&mut self.refresh) {
            self.paid.refresh(ctx);
        }
        self.paid.update(ctx);
        self.welcome.update(ctx);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.paid.is_open() && self.welcome.window.is_none() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let screen = (state.screen.width as i32, state.screen.height as i32);
        if let Some(window) = self.welcome.window.as_mut() {
            if !self.welcome.placed {
                crate::windows::autosize(window, ui, &mut state.text);
            }
            center(window, &mut self.welcome.placed, screen);
        }
        if let Some(view) = self.paid.view.as_mut() {
            center(&mut view.window, &mut self.paid.placed, screen);
        }
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        if let Some(window) = self.welcome.window.as_mut() {
            painter.window(window, &mut state.ui);
            if std::mem::take(&mut self.welcome.activate) {
                state.ui.activate(window.id());
            }
        }
        if let Some(view) = self.paid.view.as_mut() {
            painter.window(&mut view.window, &mut state.ui);
            if std::mem::take(&mut self.paid.activate) {
                state.ui.activate(view.window.id());
            }
            if view.tip.visible {
                painter.window(&mut view.tip, &mut state.ui);
                state.ui.activate(view.tip.id());
            }
        }
    }
}
