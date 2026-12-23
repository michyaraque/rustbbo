mod panel;
mod sign;
mod views;

use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{PollAnswer, QuestionAnswered, QuestionFinished, QuizQuestion, UnitKind, Vote, VoteCounts};
use proto::wire::{Reader, WireResult};

use self::panel::{Kind, Panel, vote_at};
use self::sign::{Sign, TICK_MS, view_of};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::scene::unit_rect::user_rect;
use crate::windows::WindowPainter;
use crate::windows::panel::clicked;

const BUBBLE_SECONDS: (&str, i32) = ("poll.word.quiz.answer.bubble.seconds", 3);
const RESULT_SECONDS: (&str, i32) = ("poll.word.quiz.result.view.seconds", 4);
const GESTURE_SMILE: i32 = 1;
const GESTURE_SAD: i32 = 4;
const SECOND_MS: f64 = 1000.0;

struct Asked {
    poll_id: i32,
    question_id: i32,
    topic: String,
    answered: bool,
}

#[derive(Default)]
pub struct WordQuiz {
    asked: Option<Asked>,
    panel: Option<Panel>,
    closes_at: Option<f64>,
    ends_at: Option<f64>,
    signs: Vec<Sign>,
    next_tick: Option<f64>,
}

impl ModuleDef<Client> for WordQuiz {
    const MANIFEST: Manifest = Manifest::new("game_room_word_quiz")
        .views(views::VIEWS)
        .describe("Quick questions answered with a thumb up or down")
        .deps(&["game_room", "game_avatar"])
        .autoload(41)
        .layer(112)
        .packets(&["Question", "QuestionAnswered", "QuestionFinished"]);
}

fn milliseconds(variables: &Variables, (key, fallback): (&str, i32)) -> f64 {
    let seconds = variables.get(key).and_then(|value| value.trim().parse().ok()).unwrap_or(fallback);
    f64::from(seconds) * SECOND_MS
}

fn configured(state: &State, setting: (&str, i32)) -> f64 {
    state.boot.as_ref().map_or(f64::from(setting.1) * SECOND_MS, |boot| milliseconds(&boot.gamedata.variables, setting))
}

fn react(state: &mut State, user_id: i32, value: &str, now_ms: f64) -> bool {
    let unit = state.units.map.values_mut().find(|unit| unit.info.web_id == user_id && unit.info.kind == UnitKind::User);
    let Some(unit) = unit else { return false };
    unit.actions.set_gesture(if value == Vote::DISLIKE { GESTURE_SAD } else { GESTURE_SMILE }, now_ms);
    true
}

impl WordQuiz {
    fn close_panel(&mut self) {
        self.panel = None;
        self.closes_at = None;
    }

    fn open_panel(&mut self, ctx: &mut Ctx, kind: Kind) {
        self.close_panel();
        let topic = self.asked.as_ref().map_or("", |asked| asked.topic.as_str());
        self.panel = Panel::open(ctx.state, kind, topic);
    }

    fn ask(&mut self, ctx: &mut Ctx, question: QuizQuestion, now: f64) {
        self.asked = Some(Asked { poll_id: question.poll_id, question_id: question.id, topic: question.content, answered: false });
        self.open_panel(ctx, Kind::Question);
        if question.duration_ms > 0 {
            let seconds = question.duration_ms / 1000;
            self.ends_at = (seconds > 0).then(|| now + f64::from(seconds) * SECOND_MS);
            self.next_tick = Some(now + TICK_MS);
        }
    }

    fn voted(&mut self, ctx: &mut Ctx, vote: &QuestionAnswered, now: f64) {
        if !react(ctx.state, vote.user_id, &vote.value, now) {
            return;
        }
        self.count(ctx, vote.counts);
        let Some(root) = ctx.state.instantiate(view_of(&vote.value)) else { return };
        let mut sign = Sign::new(vote.user_id, root, configured(ctx.state, BUBBLE_SECONDS));
        if let Some(rect) = user_rect(ctx.state, vote.user_id) {
            sign.follow(rect.left, rect.top);
        }
        self.signs.push(sign);
        self.next_tick.get_or_insert(now + TICK_MS);
    }

    fn count(&mut self, ctx: &mut Ctx, counts: VoteCounts) {
        if let Some(panel) = self.panel.as_mut() {
            panel.count(ctx.state, counts);
        }
    }

    fn stop_clocks(&mut self) {
        self.ends_at = None;
        self.next_tick = None;
    }

    fn finished(&mut self, ctx: &mut Ctx, result: QuestionFinished, now: f64) {
        self.stop_clocks();
        if self.asked.as_ref().is_some_and(|asked| asked.question_id == result.question_id) {
            self.open_panel(ctx, Kind::Result);
            self.count(ctx, result.counts);
            self.closes_at = Some(now + configured(ctx.state, RESULT_SECONDS));
        }
        self.signs.clear();
    }

    fn answer(&mut self, ctx: &mut Ctx, vote: Vote) {
        self.close_panel();
        let Some(asked) = self.asked.as_mut().filter(|asked| !asked.answered) else { return };
        asked.answered = true;
        let (poll_id, question_id) = (asked.poll_id, asked.question_id);
        ctx.post(&PollAnswer { poll_id, question_id, answers: vec![vote.wire().to_owned()] });
        self.open_panel(ctx, Kind::Result);
    }

    fn tick(&mut self, state: &State, now: f64) {
        while let Some(at) = self.next_tick.filter(|&at| at <= now) {
            self.next_tick = Some(at + TICK_MS);
            self.signs.retain_mut(|sign| user_rect(state, sign.user_id).is_some() && sign.tick());
            if self.signs.is_empty() && self.ends_at.is_none() {
                self.next_tick = None;
            }
        }
        if self.next_tick.is_none() {
            return;
        }
        for sign in &mut self.signs {
            if let Some(rect) = user_rect(state, sign.user_id) {
                sign.follow(rect.left, rect.top);
            }
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        let now = ctx.time() * SECOND_MS;
        match name {
            "Question" => self.ask(ctx, QuizQuestion::parse(r)?, now),
            "QuestionAnswered" => self.voted(ctx, &QuestionAnswered::parse(r)?, now),
            _ => self.finished(ctx, QuestionFinished::parse(r)?, now),
        }
        Ok(())
    }
}

impl Module<Client> for WordQuiz {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if ctx.state.room.is_none() {
            return;
        }
        if let Err(error) = self.handle(ctx, name, r) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } => *self = Self::default(),
            Event::Hover { x, y } => {
                let panel = self.panel.iter_mut().map(|panel| &mut panel.window);
                for window in panel.chain(self.signs.iter_mut().map(|sign| &mut sign.window)) {
                    window.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } => {
                let question = self.panel.as_ref().filter(|panel| panel.is_question());
                let path = question.and_then(|panel| clicked(&panel.window, &ctx.state.ui, x as i32, y as i32));
                if let Some(vote) = path.as_deref().and_then(vote_at) {
                    self.answer(ctx, vote);
                }
            }
            Event::AnswerQuiz(vote) => self.answer(ctx, vote),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * SECOND_MS;
        if self.closes_at.is_some_and(|at| at <= now) {
            self.close_panel();
        }
        if self.ends_at.is_some_and(|at| at <= now) {
            self.stop_clocks();
            self.close_panel();
        }
        self.tick(ctx.state, now);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.panel.is_none() && self.signs.is_empty() {
            return;
        }
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        for sign in &mut self.signs {
            painter.window(&mut sign.window, &mut state.ui);
        }
        if let Some(panel) = self.panel.as_mut() {
            panel.place(state.screen.width as i32);
            painter.window(&mut panel.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_come_from_the_configuration_or_the_reference() {
        let variables = Variables::parse("poll.word.quiz.answer.bubble.seconds=5");
        assert_eq!(milliseconds(&variables, BUBBLE_SECONDS), 5000.0);
        assert_eq!(milliseconds(&variables, RESULT_SECONDS), 4000.0);
    }
}
