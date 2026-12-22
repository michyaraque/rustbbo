mod place;
mod timeline;
mod view;

use proto::messages::{CinematicSpeech, RoomObjectRef, SpeechResult};
use render::DrawList;
use ui::layout::Node;

pub use self::place::Area;
use self::place::{Height, place};
use self::timeline::{Step, Timeline};
use self::view::SpeechView;
pub use self::view::{Portrait, Speaker};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Boot, State};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reply {
    pub message_id: i32,
    pub result: SpeechResult,
}

#[derive(Debug, Clone, Copy)]
pub struct Sight {
    pub location: [f64; 2],
    pub body: Area,
    pub unit: f64,
    pub mirrored: bool,
}

pub struct Moment<'a> {
    pub ui: &'a UiContent,
    pub text: &'a mut TextCache,
    pub screen: Area,
    pub now_ms: f64,
    pub dt_ms: f64,
}

pub struct Speech {
    pub speaker: RoomObjectRef,
    order: CinematicSpeech,
    waiting: Option<CinematicSpeech>,
    timeline: Timeline,
    view: SpeechView,
    height: Height,
    mirrored: bool,
    last: Option<(Area, [f64; 2])>,
}

impl Speech {
    pub fn new(layout: &Node, order: CinematicSpeech, speaker: Speaker) -> Self {
        Self {
            speaker: order.speaker,
            view: SpeechView::new(layout, &order, speaker),
            order,
            waiting: None,
            timeline: Timeline::new(),
            height: Height::default(),
            mirrored: false,
            last: None,
        }
    }

    pub fn restart(&mut self, layout: &Node, order: CinematicSpeech, speaker: Speaker) {
        self.view = SpeechView::new(layout, &order, speaker);
        self.timeline = Timeline::new();
        self.order = order;
    }

    pub fn take_waiting(&mut self) -> Option<CinematicSpeech> {
        self.waiting.take()
    }

    pub fn replace(&mut self, order: CinematicSpeech) {
        self.waiting = Some(order);
        self.shut();
    }

    pub fn close(&mut self) {
        self.waiting = None;
        self.shut();
    }

    fn shut(&mut self) {
        self.timeline.close();
        self.view.set_next(false);
    }

    fn reply(&mut self, result: SpeechResult) -> Option<Reply> {
        let message_id = self.order.message_id;
        self.timeline.report(result).map(|result| Reply { message_id, result })
    }

    pub fn cancel(&mut self) -> impl Iterator<Item = Reply> + use<> {
        let shown = self.reply(SpeechResult::Cancel);
        let waiting = self.waiting.as_ref().map(|w| Reply { message_id: w.message_id, result: SpeechResult::Cancel });
        self.close();
        shown.into_iter().chain(waiting)
    }

    pub fn click(&mut self, state: &State, x: i32, y: i32) -> Option<Reply> {
        if !self.timeline.can_advance || !self.view.window.accepts(&state.ui, x, y) {
            return None;
        }
        let reply = self.reply(SpeechResult::Next);
        self.close();
        reply
    }

    pub fn advance(&mut self, moment: &mut Moment, sight: Option<Sight>, taken: &mut Vec<Area>) -> Progress {
        let letters = self.view.letters;
        let reply = match self.timeline.advance(moment.dt_ms, &self.order, letters) {
            Step::Gone => {
                self.view.hide();
                return Progress::Gone;
            }
            Step::TimedOut => {
                self.waiting = None;
                self.reply(SpeechResult::Timeout)
            }
            Step::Shown => None,
        };
        self.view.set_next(self.timeline.can_advance);
        let screen = moment.screen;
        self.view.measure(moment.ui, moment.text, (screen.w as i32, screen.h as i32));
        self.view.write(moment.ui, moment.text, self.timeline.revealed(&self.order, letters));
        let spot = match sight {
            None if self.timeline.is_closing() => self.last,
            Some(sight) if screen.touches(sight.body) => {
                let top = (sight.body.y - sight.location[1]) / sight.unit;
                if std::mem::replace(&mut self.mirrored, sight.mirrored) != sight.mirrored {
                    self.height = Height::default();
                }
                let held = self.height.settle(top, moment.now_ms, moment.dt_ms);
                let tip = [sight.location[0], screen.y.max(sight.location[1] + held * sight.unit)];
                Some((place(tip, self.view.size(), sight.body, screen, taken), tip))
            }
            _ => None,
        };
        match spot {
            Some((area, tip)) => {
                self.last = spot;
                self.view.show(area, tip, self.timeline.opacity);
                taken.push(area);
            }
            None => self.view.hide(),
        }
        Progress::Going(reply)
    }

    pub fn draw(&mut self, boot: &Boot, state: &mut State, out: &mut DrawList) {
        self.view.draw(boot, state, out);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    Going(Option<Reply>),
    Gone,
}
