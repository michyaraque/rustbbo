use proto::messages::{
    FriendRequest, PollAnswer, PollChoice, PollContents, PollOffer, PollQuestion, PollQuestionKind, QuestionAnswered, QuestionFinished,
    QueueTarget, QuizQuestion, RoomQueue, RoomQueueSet, RoomQueueStatus, VoteCounts,
};
use proto::wire::Reader;

use super::room::Sink;

pub const SPECTATOR: &str = "demo.spectator";
pub const LIKES: i32 = 12;
pub const HANDLED: [&str; 5] = ["RateFlat", "PollStart", "PollReject", "PollAnswer", "NewUserExperienceScriptProceed"];

const ROOM: i32 = 1;
const POLL: i32 = 70;
const RATING_POLL: i32 = 71;
const QUIZ: i32 = 72;
const QUIZ_QUESTION: i32 = 5;
const QUIZ_MS: i32 = 30_000;
const ME: i32 = 1;
const DETRACTOR: i32 = 1;
const PROMOTER: i32 = 3;

#[derive(Default)]
pub struct DemoRoomWidgets {
    counts: VoteCounts,
}

fn choice(value: &str, text: &str, category: i32) -> PollChoice {
    PollChoice { value: value.into(), text: text.into(), category }
}

fn question(id: i32, kind: PollQuestionKind, text: &str, choices: Vec<PollChoice>) -> PollQuestion {
    PollQuestion {
        id,
        sort_order: id,
        kind,
        text: text.into(),
        category: 0,
        answer_type: 0,
        answer_count: choices.len() as i32,
        choices,
        children: Vec::new(),
    }
}

fn contents(id: i32) -> PollContents {
    let rooms = vec![
        choice("a", "A quiet garden", 0),
        choice("b", "A loud disco", 0),
        choice("c", "A maze that never seems to end, with a prize behind its very last door", 0),
    ];
    let ratings = vec![choice("0", "Not at all", DETRACTOR), choice("10", "Very much", PROMOTER)];
    let nps = id == RATING_POLL;
    let questions = if nps {
        let mut rating = question(1, PollQuestionKind::Radio, "Would you show the demo hotel to a friend?", ratings);
        for (id, category, text) in [(2, DETRACTOR, "What went wrong?"), (3, PROMOTER, "What did you like most?")] {
            rating.children.push(PollQuestion { category, ..question(id, PollQuestionKind::TextArea, text, Vec::new()) });
        }
        vec![rating]
    } else {
        vec![
            question(1, PollQuestionKind::Radio, "Which room do you like best?", rooms.clone()),
            question(2, PollQuestionKind::Checkbox, "Which of these rooms did you visit?", rooms),
            question(3, PollQuestionKind::TextLine, "Anything else you want to tell the builders?", Vec::new()),
        ]
    };
    PollContents { id, start_message: "Demo poll".into(), end_message: "Your answers reached the demo hotel.".into(), questions, nps }
}

fn offer(out: &mut impl Sink, id: i32) -> Result<(), String> {
    let offer = PollOffer {
        id,
        kind: "CLIENT_NPS".into(),
        headline: "Tell us about the rooms".into(),
        summary: "This invented poll takes a minute. Pick the rooms you like and leave a few words for the people who built them.".into(),
    };
    out.send("PollOffer", |w| offer.write(w))
}

fn queue(out: &mut impl Sink) -> Result<(), String> {
    let set = |name: &str, target, sizes: [i32; 2]| {
        let queues = ["d", "c"].into_iter().zip(sizes).map(|(kind, size)| RoomQueue { kind: kind.into(), size }).collect();
        RoomQueueSet { name: name.into(), target, queues }
    };
    let sets = vec![set("visitors", QueueTarget::Visitor, [11, 3]), set("spectators", QueueTarget::Spectator, [2, 0])];
    out.send("RoomQueueStatus", |w| RoomQueueStatus { flat_id: ROOM, sets }.write(w))
}

impl DemoRoomWidgets {
    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "RateFlat" => rate(out, LIKES + 1, false),
            "PollStart" => {
                let id = r.int().map_err(|e| e.to_string())?;
                out.send("PollContents", |w| contents(id).write(w))
            }
            "PollAnswer" => {
                let answer = PollAnswer::parse(r).map_err(|e| e.to_string())?;
                log::info!("demo hotel: poll {} question {} answered with {:?}", answer.poll_id, answer.question_id, answer.answers);
                match answer.answers.first().filter(|_| answer.poll_id == QUIZ) {
                    Some(value) => self.vote(out, ME, value),
                    None => Ok(()),
                }
            }
            other => {
                log::info!("demo hotel: {other}");
                Ok(())
            }
        }
    }

    fn vote(&mut self, out: &mut impl Sink, user_id: i32, value: &str) -> Result<(), String> {
        match value {
            "1" => self.counts.likes += 1,
            _ => self.counts.dislikes += 1,
        }
        let vote = QuestionAnswered { user_id, value: value.into(), counts: self.counts };
        out.send("QuestionAnswered", |w| vote.write(w))
    }

    fn quiz(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.counts = VoteCounts::default();
        let question = QuizQuestion {
            poll_type: "MATCHING_POLL".into(),
            poll_id: QUIZ,
            question_id: QUIZ_QUESTION,
            duration_ms: QUIZ_MS,
            id: QUIZ_QUESTION,
            number: 1,
            kind: 3,
            content: "Is the pool better than the garden?".into(),
        };
        out.send("Question", |w| question.write(w))
    }

    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        let mut words = text.split_whitespace();
        let command = words.next().unwrap_or_default();
        let user = words.next().and_then(|word| word.parse().ok()).unwrap_or(ME);
        match command {
            ":poll" => offer(out, POLL)?,
            ":rating" => offer(out, RATING_POLL)?,
            ":pollerror" => out.send("PollError", |_| {})?,
            ":quiz" => self.quiz(out)?,
            ":like" => self.vote(out, user, "1")?,
            ":dislike" => self.vote(out, user, "0")?,
            ":quizend" => {
                let result = QuestionFinished { question_id: QUIZ_QUESTION, counts: self.counts };
                out.send("QuestionFinished", |w| result.write(w))?;
            }
            ":queue" => queue(out)?,
            ":spectate" => spectate(out)?,
            ":unspectate" => out.send("YouAreNotSpectator", |w| {
                w.int(ROOM);
            })?,
            ":befriend" => {
                let request = FriendRequest { request_id: user, requester_name: "Alma".into(), figure: String::new() };
                out.send("NewFriendRequest", |w| request.write(w))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// The likes of the room and whether the player may still give theirs.
pub fn rate(out: &mut impl Sink, likes: i32, can_rate: bool) -> Result<(), String> {
    out.send("RoomRating", |w| {
        w.int(likes).bool(can_rate);
    })
}

pub fn spectate(out: &mut impl Sink) -> Result<(), String> {
    out.send("YouAreSpectator", |w| {
        w.int(ROOM);
    })
}
