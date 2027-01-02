use plugins::message::{Input, Output};

use super::work::{Haste, Job};
use super::{Cause, Running};
use crate::host::Ctx;
use crate::modules::client_plugins::desk::Wish;
use crate::modules::client_plugins::kept::Wanted;

#[derive(Default)]
enum Progress {
    #[default]
    Working,
    Done {
        output: Box<Output>,
        has_left_out: bool,
    },
}

pub struct Tooling {
    wanted: Wanted,
    progress: Progress,
}

pub enum Used {
    Done(Option<Box<Output>>),
    NotYet,
}

impl Running {
    pub(super) fn use_tool(&mut self, ctx: &mut Ctx, wanted: &Wanted) -> (Used, Vec<Wish>) {
        let mut wishes = Vec::new();
        let is_another_working = matches!(&self.tooling, Some(Tooling { wanted: other, progress: Progress::Working }) if other != wanted);
        if self.is_well() && is_another_working {
            return (Used::NotYet, wishes);
        }
        if self.is_well() && self.tooling.as_ref().is_none_or(|tooling| tooling.wanted != *wanted) {
            self.tooling = Some(Tooling { wanted: wanted.clone(), progress: Progress::Working });
            let input = Input::Tool { name: wanted.call.name.clone(), given: wanted.call.given.clone() };
            let (output, wished) = self.attempt(ctx, Job::new(input, Cause::Clock).in_rhythm(Some(wanted.rhythm)), Haste::Later);
            wishes = wished;
            if let Some(output) = output {
                self.end_tool(output);
            }
        }
        let used = match self.tooling.take() {
            Some(Tooling { progress: Progress::Done { output, has_left_out }, .. }) => {
                self.kept.has_left_out = has_left_out;
                Used::Done(Some(output))
            }
            working if self.is_well() => {
                self.tooling = working;
                Used::NotYet
            }
            _ => {
                self.kept.has_left_out = false;
                Used::Done(None)
            }
        };
        (used, wishes)
    }

    pub(super) fn end_tool(&mut self, output: Output) {
        if let Some(tooling) = self.tooling.as_mut() {
            tooling.progress = Progress::Done { output: Box::new(output), has_left_out: self.kept.has_left_out };
        }
    }
}
