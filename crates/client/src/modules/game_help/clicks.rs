use proto::messages::GuideTicket;

use super::flow::{BackStep, Container, ReportKind};
use super::report::{ROOM_REPORT_TOPIC, topic_named};
use super::view::Click;
use super::{FAQ_URL, FIELDS, Help, NAME, flow, modal_alert, view};
use crate::engine::browser;
use crate::host::{Ctx, Event, Focus};
use crate::session::notification::HelpRequest;

const WAY_ENABLED: &str = "habboway.enabled";
const WAY_URL: &str = "habboway.url";
const ACCOUNT_URL: &str = "zendesk.url";
const LICENSES_LINK: &str = "toolbar/third-party-licenses";

fn open_web_page(ctx: &Ctx, key: &str) {
    let url = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(key)).unwrap_or_default();
    if url.starts_with("http") {
        browser::open(&url);
    }
}

impl Help {
    pub(super) fn click(&mut self, ctx: &mut Ctx, click: Click) {
        let current = self.dialog.as_ref().map_or(Container::Start, |d| d.current);
        if !matches!(click, Click::Input(_)) && ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
            self.focused = None;
            self.refresh_inputs();
        }
        match click {
            Click::Close => self.close(ctx),
            Click::Back => match flow::back(current) {
                BackStep::Show(c) => self.show(ctx, c),
                BackStep::Reasons => {
                    self.show(ctx, Container::Reason);
                    self.populate_reasons(ctx);
                }
                BackStep::UsersOrStart => {
                    let next = if self.populate_users(ctx) { Container::Users } else { Container::Start };
                    self.show(ctx, next);
                }
            },
            Click::Continue => self.advance(ctx, current),
            Click::HelpTopics => self.show(ctx, Container::Help),
            Click::UserReport => {
                if self.populate_users(ctx) {
                    self.show(ctx, Container::Users);
                } else {
                    modal_alert(ctx, "${help.cfh.error.nochathistory}");
                }
            }
            Click::Account => {
                open_web_page(ctx, ACCOUNT_URL);
                self.close(ctx);
            }
            Click::Faq => open_web_page(ctx, FAQ_URL),
            Click::Way if !Self::flag(ctx, WAY_ENABLED) => {
                open_web_page(ctx, WAY_URL);
                self.close(ctx);
            }
            Click::Way => self.leave_to(ctx, HelpRequest::Way),
            Click::SafetyBooklet => self.leave_to(ctx, HelpRequest::SafetyBooklet),
            Click::SanctionInfo => self.leave_to(ctx, HelpRequest::Sanctions),
            Click::ReportsStatus => self.leave_to(ctx, HelpRequest::ReportStatus),
            Click::Instructions => self.leave_to(ctx, HelpRequest::Guide(GuideTicket::Instructions)),
            Click::Tour => {
                let new = ctx.state.boot.as_ref().is_some_and(|boot| ctx.state.hotel.is_new_identity(&boot.gamedata.variables));
                self.leave_to(ctx, HelpRequest::Guide(if new { GuideTicket::NewUserTour } else { GuideTicket::UserTour }));
            }
            Click::Bully => {
                self.close(ctx);
                self.toggle(ctx);
            }
            Click::Licenses => {
                self.close(ctx);
                ctx.emit(Event::ClientLink(LICENSES_LINK.into()));
            }
            Click::Submit => match self.report.topic.is_some() {
                true => {
                    self.submit(ctx, true);
                    self.close(ctx);
                }
                false => modal_alert(ctx, "${help.cfh.error.notopic}"),
            },
            Click::User(id) => {
                self.report.user_id = id;
                if let Some(user) = self.users.get(id) {
                    self.report.room_id = user.room_id;
                }
                if let Some(d) = self.dialog.as_mut() {
                    view::select_user(&mut d.window, id);
                }
            }
            Click::Category(i) => self.populate_topics(ctx, i),
            Click::Topic(i) => {
                let category = self.categories.iter().find(|c| c.name == self.report.category);
                self.report.topic = category.and_then(|c| c.topics.get(i)).cloned();
                self.show(ctx, Container::Message);
            }
            Click::RoomReport => {
                self.report.topic = topic_named(&self.categories, ROOM_REPORT_TOPIC).cloned();
                self.show(ctx, Container::Message);
            }
            Click::Chat(index) => {
                let toggled = match self.report.kind {
                    ReportKind::InstantMessage => self.report.toggle_message(&mut self.ims, index),
                    _ => self.report.toggle_chat(&mut self.chats, index),
                };
                if let (Some(selected), Some(d)) = (toggled, self.dialog.as_mut()) {
                    view::check(&mut d.window, index, selected);
                }
            }
            Click::Input(i) => {
                ctx.state.focus = Some(Focus::new(NAME, FIELDS[i], self.inputs[i].clone()));
                self.focused = Some(i);
                self.refresh_inputs();
            }
            Click::Confirm => {
                self.confirmed = !self.confirmed;
                if let Some(d) = self.dialog.as_mut() {
                    d.window.select(view::UNLAWFUL_CONFIRM, self.confirmed);
                }
            }
        }
    }
}
