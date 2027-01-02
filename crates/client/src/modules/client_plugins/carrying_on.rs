use platform::clock::Instant;
use plugins::message::{Input, Output};

use super::Plugins;
use super::running::{Asked, Cause, Finished};
use crate::host::Ctx;

impl Plugins {
    pub(super) fn go_on(&mut self, ctx: &mut Ctx, dt: f32) {
        self.budget.refill(dt);
        let busy: Vec<usize> = (0..self.running.len()).filter(|&index| self.running[index].is_busy()).collect();
        if let Some(share) = self.budget.left().checked_div(busy.len() as u32) {
            self.turn = self.turn.wrapping_add(1);
            let first = self.turn % busy.len();
            for &index in busy.iter().cycle().skip(first).take(busy.len()) {
                if self.budget.left().is_zero() {
                    break;
                }
                self.running[index].work_off(ctx, share);
            }
        }
        for index in 0..self.running.len() {
            if self.running[index].has_news() {
                self.settle_news(ctx, index);
            }
        }
    }

    fn settle_news(&mut self, ctx: &mut Ctx, index: usize) {
        let (finished, wishes) = self.running[index].take_news();
        let has_done_something = finished.iter().any(|done| !matches!(done.output, Output::View(_) | Output::Overlay(_)));
        for Finished { job, output } in finished {
            match (job.asked, output) {
                (Asked::Plain(Input::Act { action, given, replies }), output) => {
                    let question = self.running[index].question(ctx, action as usize, (given, replies), &output);
                    if let Some((question, purpose)) = question {
                        self.ask(ctx, index, question, String::new(), purpose);
                    }
                    self.renew_words(ctx, index, job.cause);
                }
                (Asked::Plain(Input::View { action, given, touch }), Output::View(widgets)) => {
                    let widgets = self.running[index].polished(widgets);
                    let is_touched = touch.is_some();
                    match self.view_of(index, action as usize, &given) {
                        Some(view) => {
                            let start = Instant::now();
                            self.interface.show(ctx, view, self.running[index].cover(), widgets);
                            self.running[index].count(start.elapsed());
                        }
                        None if is_touched => {}
                        None => {
                            self.running[index].keep_ready(action as usize, given.clone(), widgets);
                            self.interface.outdate();
                            if job.opens {
                                self.open(ctx, index, action as usize, given);
                            }
                        }
                    }
                    if is_touched {
                        self.renew_words(ctx, index, Cause::Player);
                        self.interface.outdate();
                    }
                }
                (Asked::Plain(Input::Overlay { action }), Output::Overlay(marks)) => {
                    let marks = self.running[index].translated(marks);
                    self.overlays.set(&self.running[index].about().id, action as usize, marks);
                    self.overlays.paint_floor(&mut ctx.state.dressing.painted_floor);
                }
                _ => {}
            }
        }
        if has_done_something || !wishes.is_empty() {
            self.grant(ctx, index, wishes);
        }
        if self.running[index].has_missed_something(ctx.time()) {
            self.renew_words(ctx, index, Cause::Player);
        }
    }

    pub(super) fn renew_words(&self, ctx: &mut Ctx, index: usize, cause: Cause) {
        if cause == Cause::Player && self.chooses_words(index) {
            ctx.state.text.words.renew();
        }
    }
}
