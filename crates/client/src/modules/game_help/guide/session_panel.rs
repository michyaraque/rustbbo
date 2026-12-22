use avatar::compose::{Portrait, Scale};
use avatar::figure::parse_figure;

use super::super::panel::{Layer, Panel};
use super::chat::{FACES, Speaker};
use super::session::{Session, Stage};
use super::windows::INPUT;
use super::{CHAT_FIELD, Guide, NAME, review, windows};
use crate::host::{Alert, AlertKind, Ctx, Event};
use crate::imaging::portrait::Faces;
use crate::widgets::chat_bubble::Side;
use crate::widgets::input::InputField;

const CLOSE_BUTTON: &str = "header_button_close";
const SOUTH_EAST: u8 = 3;
const SOUTH_WEST: u8 = 5;

pub(super) fn simple_alert(ctx: &mut Ctx, key: &str, parts: [&str; 3]) {
    let [title, subtitle, summary] = parts.map(|part| format!("${{{key}.{part}}}"));
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Simple { subtitle }, title, summary }));
}

impl Guide {
    pub(super) fn open(&mut self, ctx: &mut Ctx, stage: Stage) -> bool {
        self.session.stage = stage;
        self.close_window(ctx);
        let Some(mut panel) = Panel::open(ctx, stage.view(), Layer::Window) else { return false };
        (panel.window.root.rect.x, panel.window.root.rect.y) = (0, 0);
        let mut panel = panel.at(self.position);
        panel.show(CLOSE_BUTTON, stage.closable());
        self.panel = Some(panel);
        self.input = InputField::new(NAME, CHAT_FIELD, INPUT);
        self.portrayed = None;
        self.restart_typing();
        true
    }

    pub(super) fn close_window(&mut self, ctx: &mut Ctx) {
        if let Some(panel) = self.panel.take() {
            let bounds = panel.window.bounds();
            self.position = (bounds.x.max(0), bounds.y.max(0));
        }
        self.input.release(ctx.state);
        self.conversation = None;
        self.typing.stop();
    }

    pub(super) fn restart_typing(&mut self) {
        self.typing.stop();
        if self.panel.is_none() || !self.session.stage.is_ongoing() {
            return;
        }
        self.typing.restart(self.input.text().chars().count());
        self.show_typing(false);
    }

    pub(super) fn show_typing(&mut self, typing: bool) {
        if let (Some(conversation), Some(panel)) = (self.conversation.as_mut(), self.panel.as_mut()) {
            conversation.show_typing(panel, typing);
        }
    }

    pub(super) fn close(&mut self, ctx: &mut Ctx, reopen_tool: bool) {
        self.session = Session::default();
        self.close_window(ctx);
        if self.on_duty && !self.may_guide {
            self.on_duty = false;
        }
        if reopen_tool && self.on_duty {
            self.open_tool(ctx);
        }
    }

    pub(super) fn open_tool(&mut self, ctx: &mut Ctx) {
        if self.session.is_active() || !self.open(ctx, Stage::GuideTool) {
            return;
        }
        let queues = self.queues(ctx.state);
        if let Some(panel) = self.panel.as_mut() {
            windows::fill_tool(ctx.state, panel, self.status, self.may_review);
            windows::show_queues(panel, queues);
            windows::show_duty(ctx.state, panel, self.on_duty);
        }
    }

    pub(super) fn aim_votes(&mut self, ctx: &Ctx, event: &Event) {
        let (Some(panel), Stage::ReviewVote) = (self.panel.as_mut(), self.session.stage) else { return };
        let (x, y, down) = match *event {
            Event::Hover { x, y } => (x as i32, y as i32, ctx.state.ui.down),
            Event::Press { x, y } => (x as i32, y as i32, true),
            Event::Release { x, y } => (x as i32, y as i32, false),
            _ => return,
        };
        let vote =
            panel.window.accepts(&ctx.state.ui, x, y).then(|| panel.window.hit(x, y)).flatten().and_then(|path| review::vote_at(&path));
        review::highlight_votes(panel, vote, down);
    }

    pub(super) fn portray(&mut self, ctx: &mut Ctx) {
        let (requester, guide) = (&self.session.requester, &self.session.guide);
        let closed = self.session.stage == Stage::GuideClosed;
        if self.conversation.is_none() && !closed {
            return;
        }
        let state = &mut *ctx.state;
        let epoch = state.assets.epoch();
        if self.portrayed == Some(epoch) {
            return;
        }
        self.portrayed = Some(epoch);
        let Some(boot) = state.boot.as_ref() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        if closed {
            let portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
            self.requester.clear();
            faces.at_origin(&mut self.composer, &parse_figure(&requester.figure), portrait, &mut self.requester);
        }
        let Some(conversation) = self.conversation.as_ref() else { return };
        for (quads, (speaker, side, _)) in self.faces.iter_mut().zip(FACES) {
            if !conversation.log.shows(speaker, side) {
                continue;
            }
            let party = if speaker == Speaker::Guide { guide } else { requester };
            let dir = if side == Side::Left { SOUTH_EAST } else { SOUTH_WEST };
            let portrait = Portrait { scale: Scale::Large, dir, head_only: false };
            faces.canvas(&mut self.composer, &parse_figure(&party.figure), portrait, quads);
        }
    }
}
