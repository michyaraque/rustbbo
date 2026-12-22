use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const WITH_CHOICES: [i32; 2] = [1, 2];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollOffer {
    pub id: i32,
    pub kind: String,
    pub headline: String,
    pub summary: String,
}

impl PollOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, kind: r.string()?, headline: r.string()?, summary: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.kind).str(&self.headline).str(&self.summary);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollQuestionKind {
    Radio,
    Checkbox,
    TextLine,
    TextArea,
    Other(i32),
}

impl PollQuestionKind {
    pub fn from_wire(v: i32) -> Self {
        match v {
            1 => Self::Radio,
            2 => Self::Checkbox,
            3 => Self::TextLine,
            4 => Self::TextArea,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::Radio => 1,
            Self::Checkbox => 2,
            Self::TextLine => 3,
            Self::TextArea => 4,
            Self::Other(v) => v,
        }
    }

    fn has_choices(self) -> bool {
        WITH_CHOICES.contains(&self.to_wire())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollChoice {
    pub value: String,
    pub text: String,
    pub category: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollQuestion {
    pub id: i32,
    pub sort_order: i32,
    pub kind: PollQuestionKind,
    pub text: String,
    pub category: i32,
    pub answer_type: i32,
    pub answer_count: i32,
    pub choices: Vec<PollChoice>,
    pub children: Vec<PollQuestion>,
}

impl PollQuestion {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut question = Self {
            id: r.int()?,
            sort_order: r.int()?,
            kind: PollQuestionKind::from_wire(r.int()?),
            text: r.string()?,
            category: r.int()?,
            answer_type: r.int()?,
            answer_count: r.int()?,
            choices: Vec::new(),
            children: Vec::new(),
        };
        if question.kind.has_choices() {
            for _ in 0..question.answer_count {
                question.choices.push(PollChoice { value: r.string()?, text: r.string()?, category: r.int()? });
            }
        }
        Ok(question)
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.sort_order).int(self.kind.to_wire()).str(&self.text);
        w.int(self.category).int(self.answer_type).int(self.answer_count);
        for choice in &self.choices {
            w.str(&choice.value).str(&choice.text).int(choice.category);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollContents {
    pub id: i32,
    pub start_message: String,
    pub end_message: String,
    pub questions: Vec<PollQuestion>,
    pub nps: bool,
}

impl PollContents {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, start_message, end_message) = (r.int()?, r.string()?, r.string()?);
        let mut questions = Vec::new();
        for _ in 0..r.int()? {
            let mut question = PollQuestion::parse(r)?;
            for _ in 0..r.int()? {
                question.children.push(PollQuestion::parse(r)?);
            }
            questions.push(question);
        }
        Ok(Self { id, start_message, end_message, questions, nps: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.start_message).str(&self.end_message).int(self.questions.len() as i32);
        for question in &self.questions {
            question.write(w);
            w.int(question.children.len() as i32);
            for child in &question.children {
                child.write(w);
            }
        }
        w.bool(self.nps);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollStart(pub i32);

impl Outgoing for PollStart {
    const NAME: &'static str = "PollStart";

    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollReject(pub i32);

impl Outgoing for PollReject {
    const NAME: &'static str = "PollReject";

    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollAnswer {
    pub poll_id: i32,
    pub question_id: i32,
    pub answers: Vec<String>,
}

impl PollAnswer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (poll_id, question_id) = (r.int()?, r.int()?);
        let answers = (0..r.int()?).map(|_| r.string()).collect::<WireResult<_>>()?;
        Ok(Self { poll_id, question_id, answers })
    }
}

impl Outgoing for PollAnswer {
    const NAME: &'static str = "PollAnswer";

    fn write(&self, w: &mut Writer) {
        w.int(self.poll_id).int(self.question_id).int(self.answers.len() as i32);
        for answer in &self.answers {
            w.str(answer);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuizQuestion {
    pub poll_type: String,
    pub poll_id: i32,
    pub question_id: i32,
    pub duration_ms: i32,
    pub id: i32,
    pub number: i32,
    pub kind: i32,
    pub content: String,
}

impl QuizQuestion {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            poll_type: r.string()?,
            poll_id: r.int()?,
            question_id: r.int()?,
            duration_ms: r.int()?,
            id: r.int()?,
            number: r.int()?,
            kind: r.int()?,
            content: r.string()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.poll_type).int(self.poll_id).int(self.question_id).int(self.duration_ms);
        w.int(self.id).int(self.number).int(self.kind).str(&self.content);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vote {
    Dislike,
    Like,
}

impl Vote {
    pub const LIKE: &'static str = "1";
    pub const DISLIKE: &'static str = "0";

    pub fn wire(self) -> &'static str {
        match self {
            Self::Dislike => Self::DISLIKE,
            Self::Like => Self::LIKE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoteCounts {
    pub dislikes: i32,
    pub likes: i32,
}

impl VoteCounts {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (mut dislikes, mut likes) = (None, None);
        for _ in 0..r.int()? {
            let (value, count) = (r.str()?, r.int()?);
            match &*value {
                Vote::DISLIKE => dislikes = dislikes.or(Some(count)),
                Vote::LIKE => likes = likes.or(Some(count)),
                _ => {}
            }
        }
        Ok(Self { dislikes: dislikes.unwrap_or(0), likes: likes.unwrap_or(0) })
    }

    fn write(self, w: &mut Writer) {
        w.int(2).str(Vote::DISLIKE).int(self.dislikes).str(Vote::LIKE).int(self.likes);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionAnswered {
    pub user_id: i32,
    pub value: String,
    pub counts: VoteCounts,
}

impl QuestionAnswered {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, value: r.string()?, counts: VoteCounts::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).str(&self.value);
        self.counts.write(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestionFinished {
    pub question_id: i32,
    pub counts: VoteCounts,
}

impl QuestionFinished {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { question_id: r.int()?, counts: VoteCounts::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.question_id);
        self.counts.write(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn question(id: i32, kind: PollQuestionKind, choices: Vec<PollChoice>) -> PollQuestion {
        let answer_count = choices.len() as i32;
        PollQuestion {
            id,
            sort_order: 1,
            kind,
            text: "Pick one".into(),
            category: 0,
            answer_type: 0,
            answer_count,
            choices,
            children: Vec::new(),
        }
    }

    #[test]
    fn poll_contents_keep_their_choices_and_follow_up_questions() {
        let choice = PollChoice { value: "a".into(), text: "Apples".into(), category: 3 };
        let mut parent = question(7, PollQuestionKind::Radio, vec![choice]);
        parent.children.push(question(8, PollQuestionKind::TextArea, Vec::new()));
        let contents = PollContents {
            id: 4,
            start_message: "Hello".into(),
            end_message: "Bye".into(),
            questions: vec![parent, question(9, PollQuestionKind::Other(5), Vec::new())],
            nps: true,
        };
        let bytes = body(|w| contents.write(w));
        assert_eq!(PollContents::parse(&mut Reader::new(&bytes)).unwrap(), contents);
        assert!(PollContents::parse(&mut Reader::new(&bytes[..bytes.len() / 2])).is_err());
    }

    #[test]
    fn answers_are_written_as_a_counted_list() {
        let answer = PollAnswer { poll_id: 4, question_id: 7, answers: vec!["a".into(), "b".into()] };
        let written = body(|w| answer.write(w));
        assert_eq!(
            written,
            body(|w| {
                w.int(4).int(7).int(2).str("a").str("b");
            })
        );
        assert_eq!(PollAnswer::parse(&mut Reader::new(&written)).unwrap(), answer);
    }

    #[test]
    fn a_quiz_question_ignores_its_selections() {
        let quiz = QuizQuestion {
            poll_type: "MATCHING_POLL".into(),
            poll_id: 1,
            question_id: 2,
            duration_ms: 9000,
            id: 2,
            number: 1,
            kind: 1,
            content: "Cats?".into(),
        };
        let bytes = body(|w| {
            quiz.write(w);
            w.int(1).int(1).str("1").str("Yes");
        });
        assert_eq!(QuizQuestion::parse(&mut Reader::new(&bytes)).unwrap(), quiz);
    }

    #[test]
    fn votes_are_counted_by_their_value() {
        let bytes = body(|w| {
            w.int(33).str("1").int(4).str("1").int(5).str("1").int(9).str("0").int(2).str("9").int(8);
        });
        let answered = QuestionAnswered::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(answered, QuestionAnswered { user_id: 33, value: "1".into(), counts: VoteCounts { dislikes: 2, likes: 5 } });
        let finished = QuestionFinished { question_id: 2, counts: answered.counts };
        assert_eq!(QuestionFinished::parse(&mut Reader::new(&body(|w| finished.write(w)))).unwrap(), finished);
    }
}
