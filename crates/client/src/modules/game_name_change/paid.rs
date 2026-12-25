use proto::messages::{
    CheckUserName, GetExtendedProfile, InfoRetrieve, NameCheck, NameReservation, NameResult, PaidNameChangeOffer, PaidNameChangeResult,
    PurchaseNameChange, PurchaseNameChangeResult, ReleaseNameReservation,
};

use ui::window::Caret;

use super::paid_view::{Click, Form, INPUT, Measure, PaidView, Prices, classify};
use super::requirements::Requirements;
use super::texts::Texts;
use super::{Measurer, NAME, texts};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event, Focus};
use crate::windows::panel;

const NAME_FIELD: &str = "paid_name";
const DIAMONDS: i32 = 5;
const DEFAULT_MIN: i32 = 3;
const DEFAULT_MAX: i32 = 15;
const DEFAULT_ALLOWED: &str = "_-=?!@:.";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Phase {
    #[default]
    Idle,
    Checking(String),
    Checked(String),
    Purchasing,
    Releasing,
}

#[derive(Default)]
pub struct Paid {
    offer: Option<PaidNameChangeOffer>,
    reservations: Option<Vec<NameReservation>>,
    showing_reservations: bool,
    phase: Phase,
    message: String,
    pub view: Option<PaidView>,
    input: String,
    pending_purchase: Option<(String, String)>,
    pending_release: Option<i32>,
    pub placed: bool,
    pub activate: bool,
    pub drag: Option<(i32, i32)>,
}

fn own_name(ctx: &Ctx) -> String {
    ctx.state.me.as_ref().map(|m| m.name.clone()).unwrap_or_default()
}

fn min_length(t: &Texts) -> i32 {
    t.integer("register.name.min_length", DEFAULT_MIN)
}

fn max_length(t: &Texts) -> i32 {
    t.integer("register.name.max_length", DEFAULT_MAX)
}

fn prices(t: &Texts, offer: Option<PaidNameChangeOffer>) -> Prices {
    let credits = offer.filter(|o| o.credits > 0).map(|o| format!("{} {}", o.credits, t.or("purse_coins", "Credits", &[])));
    let currency = offer.filter(|o| o.currency > 0).map(|o| {
        let mut name = t.activity_point_name(o.activity_point_type);
        if name.is_empty() {
            name = if o.activity_point_type == DIAMONDS {
                t.or("achievements.activitypoint.5", "Diamonds", &[])
            } else {
                t.or("avatareditor.name.points", "points", &[])
            };
        }
        format!("{} {name}", o.currency)
    });
    let (credits, currency) = (credits.unwrap_or_default(), currency.unwrap_or_default());
    let parts: Vec<&str> = [credits.as_str(), currency.as_str()].into_iter().filter(|p| !p.is_empty()).collect();
    let total = if parts.is_empty() { t.or("catalog.purchase.price.none", "Free!", &[]) } else { parts.join(" + ") };
    Prices { credits, currency, diamonds: offer.is_some_and(|o| o.activity_point_type == DIAMONDS), total }
}

fn check_error(t: &Texts, result: NameResult) -> String {
    match result {
        NameResult::Required | NameResult::TooShort => {
            t.or("login.create_avatar.choose_name.name_too_short", "Sorry, the name you picked is too short.", &[])
        }
        NameResult::TooLong => t.or("login.create_avatar.choose_name.name_too_long", "Sorry, the name you picked is too long.", &[]),
        NameResult::NotValid => t.or("login.create_avatar.choose_name.invalid_name", "Sorry, the name you picked cannot be used.", &[]),
        NameResult::InUse => {
            t.or("login.create_avatar.choose_name.name_already_in_use", "Sorry, the name you picked is already in use.", &[])
        }
        NameResult::ChangeNotAllowed => {
            t.or("login.create_avatar.choose_name.change_not_allowed", "The hotel does not allow a username change on this account.", &[])
        }
        _ => hotel_down(t),
    }
}

fn hotel_down(t: &Texts) -> String {
    t.or(
        "help.tutorial.name.merge_hotel.down",
        "We're currently having technical problems verifying new Habbo names. Please try again in a few minutes!",
        &[],
    )
}

fn instructions(t: &Texts) -> (String, String) {
    let (min, max) = (min_length(t), max_length(t));
    let length = if min == DEFAULT_MIN && max == DEFAULT_MAX {
        t.or("profile.namechange.description03", "3-15 characters", &[])
    } else {
        let (lo, hi) = (min.to_string(), max.to_string());
        t.or(
            "login.create_avatar.choose_name.character_count",
            &format!("{min}-{max} characters."),
            &[("minLength", &lo), ("maxLength", &hi)],
        )
    };
    let mut allowed = t.property("register.allowed.characters");
    if allowed.is_empty() {
        allowed = DEFAULT_ALLOWED.to_string();
    }
    let characters = if allowed == DEFAULT_ALLOWED {
        t.or(
            "profile.namechange.description02",
            "Your name can contain lowercase and uppercase letters, numbers, and the characters _-=?!@:.",
            &[],
        )
    } else {
        t.or(
            "avatareditor.name.allowed_characters",
            &format!("Your name can contain letters, numbers, and the characters {allowed}"),
            &[("characters", &allowed)],
        )
    };
    let reservations =
        t.or("avatareditor.name.reservations_help", "Your old name stays reserved for you. Releasing it lets another Habbo use it.", &[]);
    let rules = [length.clone(), characters].join("\n");
    let notes = [
        t.or("avatareditor.name.cooldown", "You can change again in 30 days.", &[]),
        t.or("profile.namechange.description05", "Your friends will see your new name right away.", &[]),
        reservations,
    ]
    .join("\n");
    (length, format!("{rules}\n\n{notes}"))
}

impl Paid {
    pub fn is_open(&self) -> bool {
        self.view.is_some()
    }

    fn entered(&self) -> String {
        self.input.trim().to_string()
    }

    fn requirements(&self, ctx: &Ctx) -> Requirements {
        let club = ctx.state.me.as_ref().is_some_and(|m| m.has_club());
        Requirements::new(self.offer, self.reservations.as_ref().map(Vec::len), club, &ctx.state.wallet)
    }

    fn title(t: &Texts) -> String {
        t.or("tutorial.name_change.title.main", "Change your name", &[])
    }

    pub fn open(&mut self, ctx: &mut Ctx) {
        if self.view.is_some() {
            self.activate = true;
            return;
        }
        let (Some(boot), Some(t)) = (ctx.state.boot.clone(), texts(ctx)) else { return };
        let mut view = PaidView::build(&boot.content.ui.name_change.paid.root);
        let me = own_name(ctx);
        view.set_title(&Self::title(&t));
        let (length, about) = instructions(&t);
        view.caption("new_name_label", t.or("avatareditor.name.new_habbo_name", "New Habbo name", &[]));
        view.caption("about_title", t.or("avatareditor.name.rules", "Name rules", &[]));
        view.caption("name_length", length);
        view.caption("reserved_help", t.or("avatareditor.name.release_help", "Releasing a name lets another Habbo use it.", &[]));
        view.caption("about_text", about);
        view.caption("current_name", t.or("avatareditor.name.currently", &format!("Currently {me}"), &[("name", &me)]));
        view.caption("price_label", t.or("catalog.purchase.confirmation.dialog.cost", "Price", &[]));
        view.caption("name_rules", t.or("avatareditor.name.rules", "Name rules", &[]));
        let reserved = t.or("avatareditor.name.reserved_names", "Reserved names", &[]);
        view.caption("close_requirements", t.or("generic.close", "Close", &[]));
        view.caption("manage_reserved", reserved.clone());
        view.caption("show_reserved", reserved.clone());
        view.caption("back_reservations", t.or("generic.back", "Back", &[]));
        view.caption("check_name", t.or("avatareditor.name.check_availability", "Check availability", &[]));
        view.caption("purchase_name", t.or("avatareditor.name.review", "Review change", &[]));
        view.caption("reserved_empty", t.or("profile.namechange.nopreviousnames", "You have no reserved names.", &[]));
        view.caption("reserved_names_label", reserved);
        let state = &mut *ctx.state;
        let mut measure = Measurer { ui: &boot.content.ui, text: &mut state.text };
        measure.autosize(&mut view.window);
        view.place_rules_link();
        let release = t.or("avatareditor.name.release", "Release name", &[]);
        view.render_reservations(self.reservations.as_deref().unwrap_or_default(), &release, &mut measure);
        self.view = Some(view);
        self.placed = false;
        self.activate = true;
        self.refresh(ctx);
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        self.showing_reservations = false;
        self.view = None;
        self.drag = None;
        self.input.clear();
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, NAME_FIELD)) {
            ctx.state.focus = None;
        }
        if !matches!(self.phase, Phase::Purchasing | Phase::Releasing) {
            self.phase = Phase::Idle;
            self.message.clear();
        }
    }

    pub fn refresh(&mut self, ctx: &mut Ctx) {
        if self.view.is_none() {
            return;
        }
        let (Some(boot), Some(t)) = (ctx.state.boot.clone(), texts(ctx)) else { return };
        let requirements = self.requirements(ctx);
        let blocked = requirements.blocking.is_some();
        if blocked {
            if let Some(view) = self.view.as_mut() {
                view.tip.visible = false;
            }
            if matches!(self.phase, Phase::Checking(_) | Phase::Checked(_)) {
                self.phase = Phase::Idle;
                self.message.clear();
            }
        }
        let busy = !matches!(self.phase, Phase::Idle | Phase::Checked(_));
        let status = if requirements.blocking == Some(super::requirements::Blocking::Loading) {
            t.or("avatareditor.name.checking_requirements", "Checking requirements\u{2026}", &[])
        } else if self.message.is_empty() {
            t.or("avatareditor.name.cooldown", "You can change again in 30 days.", &[])
        } else {
            self.message.clone()
        };
        let prices = prices(&t, self.offer);
        let entered = self.entered();
        let preview = if blocked { String::new() } else { entered.clone() };
        let preview = if preview.is_empty() { own_name(ctx) } else { preview };
        let form = Form {
            requirements: &requirements,
            checked: matches!(self.phase, Phase::Checked(_)),
            busy,
            showing_reservations: self.showing_reservations,
            min_length: min_length(&t).max(0) as usize,
            entered: &entered,
            status,
            prices: &prices,
        };
        let state = &mut *ctx.state;
        let ui = &boot.content.ui;
        let mut measure = Measurer { ui, text: &mut state.text };
        let Some(view) = self.view.as_mut() else { return };
        view.update_reserved_count(requirements.reservation_limit(), !busy, &mut measure);
        view.refresh(&form, &t, &mut measure);
        view.preview(&preview, |node| crate::windows::text_width(ui, measure.text, node));
        if !view.window.root.find(INPUT).is_some_and(|n| n.state != ui::skin::State::Disabled)
            && state.focus.as_ref().is_some_and(|f| f.is(NAME, NAME_FIELD))
        {
            state.focus = None;
        }
    }

    pub fn on_offer(&mut self, ctx: &mut Ctx, offer: PaidNameChangeOffer) {
        self.offer = Some(offer);
        self.refresh(ctx);
    }

    pub fn on_reservations(&mut self, ctx: &mut Ctx, reservations: Vec<NameReservation>) {
        if self.phase == Phase::Releasing {
            self.phase = Phase::Idle;
        }
        if let (Some(view), Some(boot), Some(t)) = (self.view.as_mut(), ctx.state.boot.clone(), texts(ctx)) {
            let mut measure = Measurer { ui: &boot.content.ui, text: &mut ctx.state.text };
            view.render_reservations(&reservations, &t.or("avatareditor.name.release", "Release name", &[]), &mut measure);
        }
        self.reservations = Some(reservations);
        self.refresh(ctx);
    }

    fn check(&mut self, ctx: &mut Ctx) {
        let Some(t) = texts(ctx) else { return };
        if !matches!(self.phase, Phase::Idle | Phase::Checked(_)) || self.requirements(ctx).blocking.is_some() {
            return;
        }
        let name = self.entered();
        if (name.chars().count() as i32) < min_length(&t) {
            return;
        }
        if name == own_name(ctx) {
            self.message = t.or("hotel_merge.name_change.current", &format!("Your current name is {name}"), &[("name", &name)]);
            self.refresh(ctx);
            return;
        }
        ctx.post(&CheckUserName(name.clone()));
        self.phase = Phase::Checking(name);
        self.message = t.or("help.tutorial.name.wait_while_checking", "Checking username\u{2026}", &[]);
        self.refresh(ctx);
    }

    pub fn on_check(&mut self, ctx: &mut Ctx, check: &NameCheck) {
        let Phase::Checking(pending) = &self.phase else { return };
        if pending.to_lowercase() != check.name.to_lowercase() {
            return;
        }
        let Some(t) = texts(ctx) else { return };
        let name = check.name.clone();
        let me = own_name(ctx);
        let reserved = self.reservations.as_ref().is_some_and(|list| list.iter().any(|r| r.name == name));
        let recase = name.to_lowercase() == me.to_lowercase() && name != me;
        let taken = matches!(check.result, NameResult::InUse | NameResult::NotValid);
        let accepted = check.result == NameResult::Ok || (taken && (reserved || recase));
        if accepted {
            self.input = name.clone();
            if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, NAME_FIELD)) {
                focus.text = name.clone();
            }
        }
        self.phase = if accepted && self.view.is_some() { Phase::Checked(name.clone()) } else { Phase::Idle };
        self.message = if accepted {
            t.or("help.tutorial.name.available", &format!("Habbo name {name} is free, so you can get it."), &[("name", &name)])
        } else {
            check_error(&t, check.result)
        };
        self.refresh(ctx);
    }

    fn purchase(&mut self, ctx: &mut Ctx) {
        let Phase::Checked(name) = self.phase.clone() else { return };
        if self.requirements(ctx).blocking.is_some() || self.entered().to_lowercase() != name.to_lowercase() {
            return;
        }
        let Some(t) = texts(ctx) else { return };
        let price = prices(&t, self.offer).total;
        let summary = [
            t.or("profile.namechange.beforepurchase01", "Are you sure you want to change your name?", &[]),
            format!("{} {name}", t.or("profile.namechange.beforepurchase02", "Your new name will be:", &[])),
            format!("{} {price}", t.or("catalog.purchase.confirmation.dialog.cost", "Price:", &[])),
        ]
        .join("\n");
        self.pending_purchase = Some((name, price));
        let title = Self::title(&t);
        ctx.emit(Event::Alert(Alert { kind: AlertKind::ConfirmThen(ConfirmAction::PurchaseNameChange), title, summary }));
    }

    fn release(&mut self, ctx: &mut Ctx, id: i32) {
        if !matches!(self.phase, Phase::Idle | Phase::Checked(_)) {
            return;
        }
        let Some(reservation) = self.reservations.as_ref().and_then(|l| l.iter().find(|r| r.id == id)).cloned() else { return };
        let Some(t) = texts(ctx) else { return };
        let summary = [
            t.or("profile.notification.freeupname", "Are you sure you want to free up this name for other Habbos to use?", &[]),
            reservation.name,
        ]
        .join("\n");
        self.pending_release = Some(id);
        let title = Self::title(&t);
        ctx.emit(Event::Alert(Alert { kind: AlertKind::ConfirmThen(ConfirmAction::ReleaseNameReservation(id)), title, summary }));
    }

    pub fn on_confirmed(&mut self, ctx: &mut Ctx, action: ConfirmAction) {
        let Some(t) = texts(ctx) else { return };
        match action {
            ConfirmAction::PurchaseNameChange => {
                let Some((name, price)) = self.pending_purchase.take() else { return };
                let still = self.phase == Phase::Checked(name.clone()) && prices(&t, self.offer).total == price;
                if !still || self.requirements(ctx).blocking.is_some() {
                    return;
                }
                self.phase = Phase::Purchasing;
                self.message = t.or("generic.processing.purchase", "Processing purchase", &[]);
                self.refresh(ctx);
                ctx.post(&PurchaseNameChange(name));
            }
            ConfirmAction::ReleaseNameReservation(id) => {
                if self.pending_release.take() != Some(id) || !self.reservations.as_ref().is_some_and(|l| l.iter().any(|r| r.id == id)) {
                    return;
                }
                self.phase = Phase::Releasing;
                self.message.clear();
                self.refresh(ctx);
                ctx.post(&ReleaseNameReservation(id));
            }
            _ => {}
        }
    }

    pub fn on_purchase(&mut self, ctx: &mut Ctx, result: &PurchaseNameChangeResult) {
        if self.phase != Phase::Purchasing {
            return;
        }
        self.phase = Phase::Idle;
        if result.result == PaidNameChangeResult::Success {
            self.close(ctx);
            self.message.clear();
            ctx.post(&InfoRetrieve);
            if let Some(id) = ctx.state.me.as_ref().map(|m| m.id) {
                ctx.post(&GetExtendedProfile { user_id: id, open: false });
            }
            return;
        }
        let Some(t) = texts(ctx) else { return };
        self.message = if matches!(result.result, PaidNameChangeResult::NameInUse | PaidNameChangeResult::NameReserved) {
            t.or("login.create_avatar.choose_name.name_already_in_use", "Sorry, the name you picked is already in use.", &[])
        } else {
            t.or(
                "profile.namechange.beforepurchase04",
                "Something went wrong when changing your name. Please try again later. You didn't lose any credits or diamonds.",
                &[],
            )
        };
        self.refresh(ctx);
    }

    fn show_panel(&mut self, ctx: &mut Ctx, reservations: bool) {
        if let Some(view) = self.view.as_mut() {
            view.tip.visible = false;
        }
        self.showing_reservations = reservations;
        self.refresh(ctx);
    }

    fn toggle_rules(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let screen = ctx.state.screen.size();
        let mut measure = Measurer { ui: &boot.content.ui, text: &mut ctx.state.text };
        if let Some(view) = self.view.as_mut() {
            view.toggle_tip(screen, &mut measure);
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(view) = self.view.as_ref() else { return false };
        if view.tip.visible && view.tip.accepts(&ctx.state.ui, x, y) {
            return true;
        }
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        let path = view.window.hit(x, y).unwrap_or_default();
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        let disabled = view.window.node_at(&refs).is_some_and(|n| n.state == ui::skin::State::Disabled);
        let focused = ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, NAME_FIELD));
        match classify(&path).filter(|_| !disabled) {
            Some(Click::Input) => ctx.state.focus = Some(Focus::new(NAME, NAME_FIELD, self.input.clone())),
            Some(Click::Close) => self.close(ctx),
            Some(Click::Check) => self.check(ctx),
            Some(Click::Purchase) => self.purchase(ctx),
            Some(Click::Rules) => self.toggle_rules(ctx),
            Some(Click::ShowReservations) => self.show_panel(ctx, true),
            Some(Click::Back) => self.show_panel(ctx, false),
            Some(Click::Release(id)) => self.release(ctx, id),
            None => {}
        }
        if focused && !matches!(classify(&path), Some(Click::Input)) && ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, NAME_FIELD)) {
            ctx.state.focus = None;
        }
        true
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_mut() else { return };
        let on_link = view.window.hit(x, y).is_some_and(|p| p.iter().any(|n| n == "name_rules"));
        if view.tip.visible && !on_link && !view.tip.contains(x, y) {
            view.tip.visible = false;
        }
        if view.window.visible && view.window.accepts(&ctx.state.ui, x, y) && view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let Some(view) = self.view.as_mut() else { return };
        if let Some((dx, dy)) = self.drag {
            let origin = (x - dx, y - dy);
            if origin != view.window.origin {
                view.window.origin = origin;
                view.tip.visible = false;
            }
        }
        view.window.hover(x, y, false);
        view.tip.hover(x, y, false);
    }

    pub fn wheel(&mut self, steps: i32, x: i32, y: i32) {
        if let Some(view) = self.view.as_mut() {
            let is_over_rules = view.tip.visible && view.tip.contains(x, y);
            panel::wheel(if is_over_rules { &mut view.tip } else { &mut view.window }, steps, x, y);
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx) {
        let Some(t) = texts(ctx) else { return };
        let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, NAME_FIELD)) else {
            self.sync_input(false);
            return;
        };
        let max = max_length(&t).max(0) as usize;
        if focus.text.chars().count() > max {
            focus.text = focus.text.chars().take(max).collect();
        }
        let text = focus.text.clone();
        self.sync_input(true);
        if text == self.input {
            return;
        }
        self.input = text;
        if matches!(self.phase, Phase::Checked(_)) {
            self.phase = Phase::Idle;
        }
        self.message.clear();
        self.refresh(ctx);
        self.sync_input(true);
    }

    fn sync_input(&mut self, focused: bool) {
        let Some(view) = self.view.as_mut() else { return };
        view.window.write(&[INPUT], &self.input, Caret::when(focused));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game_chat::translate::engine::Language;
    use assets::gamedata::Gamedata;
    use std::sync::Arc;

    fn texts() -> Texts {
        let gamedata = Gamedata {
            variables: Default::default(),
            texts: Default::default(),
            furnidata: Default::default(),
            resources: Default::default(),
            pets: Default::default(),
        };
        Texts { gamedata: Arc::new(gamedata), language: Language::English }
    }

    #[test]
    fn prices_join_credits_and_points_or_read_free() {
        let offer = PaidNameChangeOffer { credits: 10, currency: 5, activity_point_type: 5, ..PaidNameChangeOffer::default() };
        let p = prices(&texts(), Some(offer));
        assert_eq!((p.credits.as_str(), p.currency.as_str(), p.diamonds), ("10 Credits", "5 Diamonds", true));
        assert_eq!(p.total, "10 Credits + 5 Diamonds");
        assert_eq!(prices(&texts(), None).total, "Free!");
    }

    #[test]
    fn check_errors_follow_the_result_codes() {
        assert_eq!(check_error(&texts(), NameResult::TooShort), "Sorry, the name you picked is too short.");
        assert!(check_error(&texts(), NameResult::MergeHotelDown).starts_with("We're currently"));
    }

    #[test]
    fn default_instructions_use_the_short_length_text() {
        let (length, about) = instructions(&texts());
        assert_eq!(length, "3-15 characters");
        assert!(about.contains("\n\nYou can change again in 30 days."));
    }
}
