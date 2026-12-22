use ui::layout::localize;

use super::flow::{Container, ReportKind};
use super::report::{MAX_MESSAGE, MIN_MESSAGE, Unlawful};
use super::view::Templates;
use super::{FIELDS, Help, NAME, modal_alert, view};
use crate::host::{Ctx, Event};
use crate::session::notification::HelpRequest;

const LICENSES_KEY: &str = "memenu.settings.other.licenses";
const LICENSES_FALLBACK: &str = "Third-party licenses";
const MIN_LENGTH_VAR: &str = "help.cfh.length.minimum";

pub(super) struct Dialog {
    pub(super) window: ui::window::Window,
    pub(super) templates: Templates,
    pub(super) current: Container,
    pub(super) placed: bool,
}

impl Help {
    pub(super) fn open(&mut self, ctx: &mut Ctx) {
        if self.dialog.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let texts = |k: &str| boot.gamedata.texts.get(k);
        let (mut window, templates) = view::build(&ui.help.topics_flow.root, &ui.messenger.input.root, |t| localize(t, texts));
        let licenses = texts(LICENSES_KEY).unwrap_or_else(|| LICENSES_FALLBACK.into());
        window.caption("third_party_licenses_link", licenses);
        if !boot.gamedata.variables.get("my.reports.status.enabled").is_some_and(|v| v == "true" || v == "1") {
            window.show("reports_status_bitmap", false);
            window.show("reports_status", false);
        }
        self.chats.deselect();
        self.ims.deselect();
        self.dialog = Some(Dialog { window, templates, current: Container::Start, placed: false });
        self.faces_ready = false;
    }

    pub(super) fn close(&mut self, ctx: &mut Ctx) {
        self.dialog = None;
        self.faces.clear();
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
        self.focused = None;
    }

    pub(super) fn leave_to(&mut self, ctx: &mut Ctx, request: HelpRequest) {
        self.close(ctx);
        ctx.emit(Event::Help(request));
    }

    pub(super) fn toggle(&mut self, ctx: &mut Ctx) {
        if self.dialog.is_some() {
            self.close(ctx);
            return;
        }
        self.report.kind = ReportKind::Default;
        self.open(ctx);
        self.show(ctx, Container::Start);
    }

    pub(super) fn show(&mut self, ctx: &Ctx, container: Container) {
        let unlawful = self.report.unlawful();
        let kind = self.report.kind;
        let Some(dialog) = self.dialog.as_mut() else { return };
        dialog.current = container;
        let texts = ctx.state.boot.as_ref().map(|b| b.gamedata.clone());
        let localize = |t: &str| localize(t, |k| texts.as_ref().and_then(|g| g.texts.get(k)));
        view::show_container(&mut dialog.window, container, kind, unlawful, localize);
        if container.needs_user_data() {
            self.update_user_data();
        }
        self.refresh_inputs();
        self.faces_ready = false;
        if let Some(d) = self.dialog.as_mut() {
            d.window.arrange();
        }
    }

    pub(super) fn advance(&mut self, ctx: &mut Ctx, current: Container) {
        match current {
            Container::Users if self.report.user_id == -1 => modal_alert(ctx, "${guide.bully.request.usermissing}"),
            Container::Users => {
                self.show(ctx, Container::Chat);
                self.populate_chats(ctx);
            }
            Container::Message => {
                let minimum = ctx
                    .state
                    .boot
                    .as_ref()
                    .and_then(|b| b.gamedata.variables.get(MIN_LENGTH_VAR))
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(MIN_MESSAGE);
                let unlawful = Unlawful { confirmed: self.confirmed, name: &self.inputs[1], email: &self.inputs[2] };
                match self.report.check_message(&self.inputs[0], unlawful, minimum) {
                    Ok(()) => {
                        self.report.message = self.inputs[0].clone();
                        self.show(ctx, Container::Summary);
                    }
                    Err(e) => modal_alert(ctx, e.text()),
                }
            }
            Container::Chat if !self.report.has_selection(&self.chats, &self.ims) => modal_alert(ctx, "${help.cfh.error.chatmissing}"),
            Container::Chat => {
                self.show(ctx, Container::Reason);
                self.populate_reasons(ctx);
            }
            _ => {}
        }
    }

    pub(super) fn refresh_inputs(&mut self) {
        let Some(d) = self.dialog.as_mut() else { return };
        view::set_inputs(&mut d.window, [&self.inputs[0], &self.inputs[1], &self.inputs[2]], self.focused);
    }

    pub(super) fn sync_focus(&mut self, ctx: &mut Ctx) {
        let focus = ctx.state.focus.as_mut().filter(|f| f.owner == NAME);
        let Some(focus) = focus else {
            if self.focused.take().is_some() {
                self.refresh_inputs();
            }
            return;
        };
        let Some(i) = FIELDS.iter().position(|f| *f == focus.field) else { return };
        if i == 0 && focus.text.chars().count() > MAX_MESSAGE {
            focus.text = focus.text.chars().take(MAX_MESSAGE).collect();
        }
        if focus.text != self.inputs[i] || self.focused != Some(i) {
            self.inputs[i] = focus.text.clone();
            self.focused = Some(i);
            self.refresh_inputs();
        }
    }
}
