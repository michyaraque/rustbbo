use std::hash::BuildHasher;

use proto::messages::{PostQuizAnswers, Quiz};

const WAY_CODE: &str = "HabboWay1";

pub struct Round {
    pub code: String,
    questions: Vec<Question>,
    current: usize,
    wrong: Vec<i32>,
}

struct Question {
    id: i32,
    selected: Option<usize>,
    order: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mistake {
    pub question: i32,
    pub answer: usize,
}

impl Round {
    pub fn new(quiz: Quiz) -> Self {
        let questions = quiz.questions.into_iter().map(|id| Question { id, selected: None, order: Vec::new() }).collect();
        Self { code: quiz.code, questions, current: 0, wrong: Vec::new() }
    }

    pub fn is_way(&self) -> bool {
        self.code == WAY_CODE
    }

    pub fn key(&self, part: &str) -> String {
        if self.is_way() { format!("habbo.way.quiz.{part}") } else { format!("quiz.{}.{part}", self.code) }
    }

    pub fn count(&self) -> usize {
        self.questions.len()
    }

    pub fn position(&self) -> usize {
        self.current
    }

    pub fn question(&self) -> Option<i32> {
        self.questions.get(self.current).map(|question| question.id)
    }

    pub fn selected(&self) -> Option<usize> {
        self.questions.get(self.current).and_then(|question| question.selected)
    }

    pub fn select(&mut self, answer: usize) {
        if let Some(question) = self.questions.get_mut(self.current) {
            question.selected = Some(answer);
        }
    }

    pub fn back(&mut self) {
        self.current = self.current.saturating_sub(1);
    }

    pub fn advance(&mut self) -> Option<PostQuizAnswers> {
        if self.current + 1 < self.questions.len() {
            self.current += 1;
            return None;
        }
        let answers = self.questions.iter().map(|question| question.selected.unwrap_or(0) as i32).collect();
        Some(PostQuizAnswers { code: self.code.clone(), answers })
    }

    pub fn order(&mut self, answers: usize, random: &impl BuildHasher) -> &[usize] {
        let Some(question) = self.questions.get_mut(self.current) else { return &[] };
        if question.order.is_empty() {
            let mut left: Vec<usize> = (0..answers).collect();
            while !left.is_empty() {
                let at = random.hash_one(left.len()) as usize % left.len();
                question.order.push(left.remove(at));
            }
        }
        &question.order
    }

    pub fn finish(&mut self, wrong: Vec<i32>) {
        self.wrong = wrong;
    }

    pub fn correct(&self) -> usize {
        self.count().saturating_sub(self.wrong.len())
    }

    pub fn mistakes(&self) -> impl Iterator<Item = Mistake> {
        self.wrong.iter().map(|&id| {
            let selected = self.questions.iter().find(|question| question.id == id).and_then(|question| question.selected);
            Mistake { question: id, answer: selected.unwrap_or(0) }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round() -> Round {
        Round::new(Quiz { code: "Sample1".into(), questions: vec![4, 9] })
    }

    #[test]
    fn answers_are_sent_after_the_last_question() {
        let mut round = round();
        round.select(2);
        assert_eq!(round.advance(), None);
        assert_eq!((round.question(), round.selected()), (Some(9), None));
        round.back();
        assert_eq!(round.selected(), Some(2));
        assert_eq!(round.advance(), None);
        round.select(1);
        assert_eq!(round.advance(), Some(PostQuizAnswers { code: "Sample1".into(), answers: vec![2, 1] }));
        round.finish(vec![9]);
        assert_eq!(round.correct(), 1);
        assert_eq!(round.mistakes().collect::<Vec<_>>(), [Mistake { question: 9, answer: 1 }]);
    }

    #[test]
    fn the_order_of_the_answers_is_kept() {
        let mut round = round();
        let random = ahash::RandomState::new();
        let first = round.order(4, &random).to_vec();
        let mut sorted = first.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, [0, 1, 2, 3]);
        assert_eq!(round.order(4, &ahash::RandomState::new()), first);
    }

    #[test]
    fn only_the_way_quiz_has_its_own_texts() {
        assert_eq!(round().key("success.title"), "quiz.Sample1.success.title");
        assert_eq!(Round::new(Quiz { code: WAY_CODE.into(), questions: Vec::new() }).key("a"), "habbo.way.quiz.a");
    }
}
