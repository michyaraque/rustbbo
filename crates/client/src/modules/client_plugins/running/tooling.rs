use platform::clock::{Duration, Instant};
use plugin_host::{Fault, Turn};
use plugins::message::{Input, Output};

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
        if !self.is_well() {
            return (Used::Done(None), Vec::new());
        }
        let is_same = self.tooling.as_ref().map(|tooling| tooling.wanted == *wanted);
        match (is_same, self.machine.is_paused()) {
            (Some(false), true) => return (Used::NotYet, Vec::new()),
            (Some(true), false) => {
                let done = self.tooling.take();
                self.kept.has_left_out = done.as_ref().is_some_and(|tooling| tooling.has_left_out);
                return (Used::Done(done.and_then(|tooling| tooling.output)), Vec::new());
            }
            (Some(true), true) => {}
            _ => {
                self.kept.has_left_out = false;
                self.tooling = Some(Tooling { wanted: wanted.clone(), output: None, has_left_out: false });
            }
        }
        let wishes = self.tool_turn(ctx, TURN);
        let used = if self.machine.is_paused() {
            Used::NotYet
        } else {
            let done = self.tooling.take();
            Used::Done(done.and_then(|tooling| tooling.output))
        };
        (used, wishes)
    }

    pub(super) fn finish_tool(&mut self, ctx: &mut Ctx) -> Vec<Wish> {
        if !self.machine.is_paused() || !self.is_well() {
            return Vec::new();
        }
        let wishes = self.tool_turn(ctx, IN_A_HURRY);
        if self.machine.is_paused() && self.is_well() {
            self.fault =
                Some(Fault::TooSlow(self.tooling.as_ref().map_or_else(String::new, |tooling| format!("`{}`", tooling.wanted.call.name))));
        }
        wishes
    }

    fn tool_turn(&mut self, ctx: &mut Ctx, lasts: Duration) -> Vec<Wish> {
        let Some(mut tooling) = self.tooling.take() else { return Vec::new() };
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
        self.tooling = Some(tooling);
        wishes
    }
}
