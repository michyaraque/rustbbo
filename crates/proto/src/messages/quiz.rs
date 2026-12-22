use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quiz {
    pub code: String,
    pub questions: Vec<i32>,
}

impl Quiz {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let code = r.string()?;
        let count = r.int()?.max(0);
        let mut questions = Vec::with_capacity((count as usize).min(r.remaining() / 4));
        for _ in 0..count {
            questions.push(r.int()?);
        }
        Ok(Self { code, questions })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.code).int(self.questions.len() as i32);
        for &question in &self.questions {
            w.int(question);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetQuizQuestions(pub &'static str);

impl Outgoing for GetQuizQuestions {
    const NAME: &'static str = "GetQuizQuestions";
    fn write(&self, w: &mut Writer) {
        w.str(self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostQuizAnswers {
    pub code: String,
    pub answers: Vec<i32>,
}

impl PostQuizAnswers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Quiz::parse(r).map(|quiz| Self { code: quiz.code, answers: quiz.questions })
    }
}

impl Outgoing for PostQuizAnswers {
    const NAME: &'static str = "PostQuizAnswers";
    fn write(&self, w: &mut Writer) {
        w.str(&self.code).int(self.answers.len() as i32);
        for &answer in &self.answers {
            w.int(answer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quizzes_and_answers_survive_a_round_trip() {
        let body = |write: &dyn Fn(&mut Writer)| {
            let mut buf = Vec::new();
            let mut w = Writer::begin(&mut buf, 1);
            write(&mut w);
            w.finish();
            buf[6..].to_vec()
        };
        let quiz = Quiz { code: "Sample1".into(), questions: vec![3, 1, 2] };
        assert_eq!(Quiz::parse(&mut Reader::new(&body(&|w| quiz.write(w)))).unwrap(), quiz);
        let answers = PostQuizAnswers { code: "Sample1".into(), answers: vec![0, 2, 1] };
        assert_eq!(PostQuizAnswers::parse(&mut Reader::new(&body(&|w| answers.write(w)))).unwrap(), answers);
    }
}
