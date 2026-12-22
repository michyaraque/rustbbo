mod views;

use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{DeletePendingCallsForHelp, GuideReportingStatus, GuideTicket, PendingGuideTicket, parse_pending_calls};
use proto::wire::Reader;
use render::Quad;
use ui::skin::Rect;

use super::panel::{Layer, Panel, has, is_close};
use crate::content::localization::fill;
use crate::host::{Client, Ctx, Event, Frame};
use crate::imaging::portrait::Faces;
use crate::session::notification::HelpRequest;

const CALLS_VIEW: &str = "pending_request";
const AVATAR: &str = "user_avatar";
const MOST_CALLS: usize = 10;

fn ticket_view(ticket: &PendingGuideTicket) -> Option<&'static str> {
    match ticket.ticket {
        _ if ticket.is_guide => Some("pending_guide_session"),
        GuideTicket::NewUserTour | GuideTicket::UserTour => Some("pending_tour_request"),
        GuideTicket::Instructions => Some("pending_instructions_request"),
        GuideTicket::BullyReport => Some("pending_bully_request"),
        GuideTicket::Other(_) => None,
    }
}

#[derive(Default)]
pub struct Pending {
    calls: Option<Panel>,
    ticket: Option<Panel>,
    figure: Option<String>,
    face: Vec<Quad>,
    face_epoch: Option<u64>,
    composer: Composer,
}

impl ModuleDef<Client> for Pending {
    const MANIFEST: Manifest = Manifest::new("game_help_pending")
        .views(views::VIEWS)
        .describe("Notices about help requests still pending")
        .deps(&["game_help"])
        .autoload(40)
        .packets(&["CallForHelpPendingCalls", "GuideReportingStatus"])
        .layer(99);
}

impl Pending {
    fn show_ticket(&mut self, ctx: &mut Ctx, ticket: PendingGuideTicket) {
        let Some(view) = ticket_view(&ticket) else { return };
        let Some(mut panel) = Panel::open(ctx, view, Layer::Window).map(Panel::centred) else { return };
        self.figure = None;
        if !ticket.is_guide && !ticket.ticket.is_tour() {
            panel.stamp(ctx.state, "timestamp", f64::from(ticket.seconds_ago), ctx.time());
        }
        match ticket.ticket {
            GuideTicket::Instructions if !ticket.is_guide => panel.caption("description", ticket.description),
            GuideTicket::BullyReport if !ticket.is_guide => {
                let texts = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.texts);
                let room = texts.and_then(|texts| texts.get("guide.pending.bully.room")).unwrap_or_default();
                panel.caption("user_name", ticket.party_name);
                panel.caption("room_name", fill(&room, "room", &ticket.room_name));
                self.figure = Some(ticket.party_figure);
                self.face_epoch = None;
            }
            _ => {}
        }
        self.ticket = Some(panel);
    }

    fn portray(&mut self, ctx: &mut Ctx) {
        let (Some(figure), Some(panel)) = (self.figure.as_ref(), self.ticket.as_ref()) else { return };
        let state = &mut *ctx.state;
        let epoch = state.assets.epoch();
        let held = self.face.first().is_some_and(|face| state.compositions.hold(face.tex));
        if held && self.face_epoch == Some(epoch) {
            return;
        }
        let (Some(boot), Some(area)) = (state.boot.as_ref(), panel.window.rect_of(AVATAR)) else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let Some(face) = faces.user_face(&mut self.composer, &mut state.compositions, &parse_figure(figure), |crop| crop) else { return };
        let Rect { w, h, .. } = area;
        self.face = vec![Quad::sprite(face, ((w - i32::from(face.w)) / 2) as f32, ((h - i32::from(face.h)) / 2) as f32, false)];
        self.face_epoch = (face.page != crate::engine::compose::PENDING_PAGE).then_some(epoch);
    }
}

impl Module<Client> for Pending {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "CallForHelpPendingCalls" {
            let Ok(calls) = parse_pending_calls(r) else { return };
            if calls.is_empty() {
                ctx.emit(Event::Help(HelpRequest::ReportGuideSession));
                return;
            }
            self.calls = Panel::open(ctx, CALLS_VIEW, Layer::Window).map(Panel::centred);
            if let Some(panel) = self.calls.as_mut() {
                panel.caption("request_message", calls[..calls.len().min(MOST_CALLS)].join("\n"));
            }
            return;
        }
        match GuideReportingStatus::parse(r) {
            Ok(GuideReportingStatus::Allowed) => ctx.emit(Event::Help(HelpRequest::Toggle)),
            Ok(GuideReportingStatus::Pending(ticket)) => self.show_ticket(ctx, ticket),
            Ok(GuideReportingStatus::Refused(code)) => ctx.emit(Event::Help(HelpRequest::Feedback(code))),
            Err(_) => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Some(path) = self.calls.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) {
            let discard = has(&path, "discard_button");
            if discard {
                ctx.post(&DeletePendingCallsForHelp);
            }
            if discard || is_close(&path) || has(&path, "keep_button") {
                self.calls = None;
            }
        }
        if let Some(path) = self.ticket.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event))
            && (is_close(&path) || has(&path, "close_button"))
        {
            self.ticket = None;
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        let now = ctx.time();
        if let Some(panel) = self.ticket.as_mut() {
            panel.tick(ctx.state, now);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(panel) = self.calls.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
        self.portray(ctx);
        if let Some(panel) = self.ticket.as_mut() {
            panel.draw(ctx, frame, &[(AVATAR, &self.face)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guide_always_sees_the_ongoing_session() {
        let ticket = |ticket: GuideTicket, is_guide: bool| PendingGuideTicket {
            ticket,
            seconds_ago: 0,
            is_guide,
            party_name: String::new(),
            party_figure: String::new(),
            description: String::new(),
            room_name: String::new(),
        };
        assert_eq!(ticket_view(&ticket(GuideTicket::BullyReport, true)), Some("pending_guide_session"));
        assert_eq!(ticket_view(&ticket(GuideTicket::BullyReport, false)), Some("pending_bully_request"));
        assert_eq!(ticket_view(&ticket(GuideTicket::UserTour, false)), Some("pending_tour_request"));
        assert_eq!(ticket_view(&ticket(GuideTicket::Other(9), false)), None);
    }
}
