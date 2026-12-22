use proto::messages::{PollAnswer, PollContents, PollQuestion, PollQuestionKind};

const NO_CATEGORY: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    question: usize,
    follow_up: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Chosen(Vec<usize>),
    Written(String),
}

pub struct Questionnaire {
    contents: PollContents,
    next: usize,
    parent: Option<usize>,
    category: i32,
    current: Option<Place>,
}

impl Questionnaire {
    pub fn new(contents: PollContents) -> Self {
        Self { contents, next: 0, parent: None, category: NO_CATEGORY, current: None }
    }

    pub fn title(&self) -> &str {
        &self.contents.start_message
    }

    pub fn number(&self) -> usize {
        self.next
    }

    pub fn total(&self) -> usize {
        let questions = &self.contents.questions;
        questions.len() + questions.iter().filter(|question| !question.children.is_empty()).count()
    }

    pub fn current(&self) -> Option<&PollQuestion> {
        let place = self.current?;
        let question = self.contents.questions.get(place.question)?;
        place.follow_up.map_or(Some(question), |child| question.children.get(child))
    }

    fn follow_up(&mut self) -> Option<Place> {
        if !self.contents.nps || self.category == NO_CATEGORY {
            return None;
        }
        let question = self.parent?;
        let children = &self.contents.questions.get(question)?.children;
        let child = children.iter().position(|child| child.category == self.category)?;
        self.parent = None;
        Some(Place { question, follow_up: Some(child) })
    }

    fn following(&mut self) -> Option<Place> {
        if let Some(place) = self.follow_up() {
            return Some(place);
        }
        let question = self.next;
        if question >= self.contents.questions.len() {
            return None;
        }
        self.next += 1;
        self.parent = Some(question);
        Some(Place { question, follow_up: None })
    }

    pub fn advance(&mut self) -> Option<&PollQuestion> {
        loop {
            self.current = self.following();
            match self.current()?.kind {
                PollQuestionKind::Other(_) => {}
                _ => return self.current(),
            }
        }
    }

    pub fn answer(&mut self, answer: Answer) -> Option<PollAnswer> {
        let question = self.current()?;
        let choice = |index: &usize| question.choices.get(*index);
        let chosen = match &answer {
            Answer::Chosen(chosen) => chosen.as_slice(),
            Answer::Written(_) => &[],
        };
        let category = match (question.kind, chosen.first().and_then(choice)) {
            (PollQuestionKind::Radio, Some(picked)) if self.contents.nps => picked.category,
            _ => NO_CATEGORY,
        };
        let answers = match answer {
            Answer::Written(text) => vec![text],
            Answer::Chosen(_) if question.choices.is_empty() => vec![String::new()],
            Answer::Chosen(ref chosen) => chosen.iter().filter_map(choice).map(|picked| picked.value.clone()).collect(),
        };
        let reply = PollAnswer { poll_id: self.contents.id, question_id: question.id, answers };
        self.category = category;
        Some(reply)
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::PollChoice;

    use super::*;

    fn question(id: i32, kind: PollQuestionKind, category: i32) -> PollQuestion {
        PollQuestion {
            id,
            sort_order: 0,
            kind,
            text: String::new(),
            category,
            answer_type: 0,
            answer_count: 0,
            choices: Vec::new(),
            children: Vec::new(),
        }
    }

    fn rated(id: i32) -> PollQuestion {
        let choice = |value: &str, category| PollChoice { value: value.into(), text: value.into(), category };
        PollQuestion {
            choices: vec![choice("bad", 1), choice("good", 3)],
            children: vec![question(20, PollQuestionKind::TextLine, 1), question(21, PollQuestionKind::TextArea, 3)],
            ..question(id, PollQuestionKind::Radio, 0)
        }
    }

    fn poll(questions: Vec<PollQuestion>, nps: bool) -> Questionnaire {
        Questionnaire::new(PollContents { id: 5, start_message: "Hi".into(), end_message: "Bye".into(), questions, nps })
    }

    #[test]
    fn a_rating_poll_asks_the_follow_up_of_the_chosen_answer() {
        let mut poll = poll(vec![rated(10), question(11, PollQuestionKind::TextLine, 0)], true);
        assert_eq!((poll.advance().map(|q| q.id), poll.number(), poll.total()), (Some(10), 1, 3));
        let reply = poll.answer(Answer::Chosen(vec![1])).unwrap();
        assert_eq!((reply.question_id, reply.answers), (10, vec!["good".to_string()]));
        assert_eq!((poll.advance().map(|q| q.id), poll.number()), (Some(21), 1));
        assert_eq!(poll.answer(Answer::Written("Fun".into())).map(|reply| reply.question_id), Some(21));
        assert_eq!((poll.advance().map(|q| q.id), poll.number()), (Some(11), 2));
        assert!(poll.answer(Answer::Written(String::new())).is_some());
        assert_eq!(poll.advance(), None);
    }

    #[test]
    fn a_plain_poll_skips_follow_ups_and_unknown_questions() {
        let mut poll = poll(vec![rated(10), question(11, PollQuestionKind::Other(6), 0)], false);
        poll.advance();
        poll.answer(Answer::Chosen(vec![0]));
        assert_eq!(poll.advance(), None);
    }

    #[test]
    fn nothing_chosen_sends_an_empty_list() {
        let mut poll = poll(vec![rated(10), question(11, PollQuestionKind::Checkbox, 0)], false);
        poll.advance();
        assert_eq!(poll.answer(Answer::Chosen(Vec::new())).unwrap().answers, Vec::<String>::new());
        poll.advance();
        assert_eq!(poll.answer(Answer::Chosen(Vec::new())).unwrap().answers, [""]);
    }
}
