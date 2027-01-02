use platform::clock::{Duration, Instant};
use plugin_host::{Fault, Turn};
use plugins::message::{Input, Output};
use plugins::rhythm::Rhythm;

use super::Running;
use crate::host::Ctx;
use crate::modules::client_plugins::desk::{Desk, Wish};
use crate::modules::client_plugins::kept::Wanted;

const TURN: Duration = Duration::from_millis(4);
const IN_A_HURRY: Duration = Duration::from_millis(800);

pub struct Tooling {
    wanted: Wanted,
    output: Option<Box<Output>>,
    has_left_out: bool,
}

pub enum Used {
    Done(Option<Box<Output>>),
    NotYet,
}

impl Running {
    pub(super) fn use_tool(&mut self, ctx: &mut Ctx, wanted: &Wanted) -> (Used, Vec<Wish>) {
        self.use_tool_in(ctx, wanted, false)
    }

    pub(crate) fn use_shared_tool(&mut self, ctx: &mut Ctx, wanted: &Wanted, caller: &str, tool: &str) -> (Used, Vec<Wish>) {
        if self.kept.shared_depth >= 4 {
            return (
                Used::Done(Some(Box::new(Output::Told(plugins::tools::Told::Wrong("the shared tools are too deep".to_owned()))))),
                Vec::new(),
            );
        }
        let mut call = wanted.call.clone();
        call.name = tool.to_owned();
        let key = Wanted {
            talk: format!("shared:{caller}:{}", wanted.talk),
            asked: wanted.asked,
            call,
            rhythm: Rhythm::Automated,
            note: wanted.note.clone(),
        };
        self.use_tool_in(ctx, &key, true)
    }

    fn use_tool_in(&mut self, ctx: &mut Ctx, wanted: &Wanted, shared: bool) -> (Used, Vec<Wish>) {
        if !self.is_well() {
            return (Used::Done(None), Vec::new());
        }
        let slot = if shared { &self.shared_tooling } else { &self.tooling };
        let is_same = slot.as_ref().map(|tooling| tooling.wanted == *wanted);
        match (is_same, self.machine.is_paused()) {
            (Some(false), true) => return (Used::NotYet, Vec::new()),
            (Some(true), false) => {
                let done = if shared { self.shared_tooling.take() } else { self.tooling.take() };
                if shared {
                    self.kept.shared_depth = self.kept.shared_depth.saturating_sub(1);
                } else {
                    self.kept.has_left_out = done.as_ref().is_some_and(|tooling| tooling.has_left_out);
                }
                return (Used::Done(done.and_then(|tooling| tooling.output)), Vec::new());
            }
            (Some(true), true) => {}
            _ => {
                if shared {
                    self.kept.shared_depth = self.kept.shared_depth.saturating_add(1);
                    self.shared_tooling = Some(Tooling { wanted: wanted.clone(), output: None, has_left_out: false });
                } else {
                    self.kept.has_left_out = false;
                    self.tooling = Some(Tooling { wanted: wanted.clone(), output: None, has_left_out: false });
                }
            }
        }
        let wishes = self.tool_turn(ctx, TURN, shared);
        let used = if self.machine.is_paused() {
            Used::NotYet
        } else {
            let done = if shared { self.shared_tooling.take() } else { self.tooling.take() };
            if shared {
                self.kept.shared_depth = self.kept.shared_depth.saturating_sub(1);
            }
            Used::Done(done.and_then(|tooling| tooling.output))
        };
        (used, wishes)
    }

    pub(super) fn finish_tool(&mut self, ctx: &mut Ctx) -> Vec<Wish> {
        if !self.machine.is_paused() || !self.is_well() {
            return Vec::new();
        }
        let wishes = self.tool_turn(ctx, IN_A_HURRY, false);
        if self.machine.is_paused() && self.is_well() {
            self.fault =
                Some(Fault::TooSlow(self.tooling.as_ref().map_or_else(String::new, |tooling| format!("`{}`", tooling.wanted.call.name))));
        }
        wishes
    }

    fn tool_turn(&mut self, ctx: &mut Ctx, lasts: Duration, shared: bool) -> Vec<Wish> {
        let Some(mut tooling) = (if shared { self.shared_tooling.take() } else { self.tooling.take() }) else { return Vec::new() };
        let (start, rhythm) = (Instant::now(), self.kept.rhythm.replace(tooling.wanted.rhythm));
        let mut desk = Desk::new(ctx, self.cover.package(), self.cover.phrases(), &mut self.kept);
        let (mut client, mut is_over) = (|call| desk.answer(call), || start.elapsed() >= lasts);
        let turn = if self.machine.is_paused() {
            self.machine.go_on(&mut client, &mut is_over)
        } else {
            let call = &tooling.wanted.call;
            self.machine.begin(&Input::Tool { name: call.name.clone(), given: call.given.clone() }, &mut client, &mut is_over)
        };
        let wishes = desk.wishes;
        self.kept.rhythm = rhythm;
        self.count(start.elapsed());
        match turn {
            Ok(Turn::Done(output)) => (tooling.output, tooling.has_left_out) = (Some(output), self.kept.has_left_out),
            Ok(Turn::NotYet) => {}
            Err(fault) => self.fault = Some(fault),
        }
        if shared {
            self.shared_tooling = Some(tooling);
        } else {
            self.tooling = Some(tooling);
        }
        wishes
    }
}
