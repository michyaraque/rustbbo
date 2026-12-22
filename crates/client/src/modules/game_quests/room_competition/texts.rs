use assets::gamedata::Variables;

use crate::content::localization::Params;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Vote,
    Submit,
}

impl Mode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Vote => "vote",
            Self::Submit => "submit",
        }
    }
}

pub struct Texts<'a> {
    pub texts: &'a Variables,
    pub mode: Mode,
    pub result: i32,
    pub goal: &'a str,
    pub votes: i32,
}

impl Texts<'_> {
    fn written(&self, key: &str) -> Option<String> {
        self.texts.get(key).filter(|text| !text.is_empty())
    }

    pub fn part(&self, part: &str) -> Option<String> {
        let general = format!("roomcompetition.{part}.{}", self.mode.code());
        let text = self.written(&format!("{general}.{}", self.result)).or_else(|| self.written(&general))?;
        let name = format!("roomcompetition.{}.name", self.goal);
        let name = self.texts.get(&name).unwrap_or(name);
        Some(text.fill_param("competition_name", &name).fill_param("votes", &self.votes.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_result_has_its_own_text_or_the_general_one() {
        let texts = Variables::parse(
            "roomcompetition.caption.submit=Join %competition_name%\nroomcompetition.caption.submit.2=Sure?\nroomcompetition.garden.name=Gardens\nroomcompetition.buttoninfo.vote=%votes% left\nroomcompetition.info.vote=",
        );
        let of = |mode, result| Texts { texts: &texts, mode, result, goal: "garden", votes: 3 };
        assert_eq!(of(Mode::Submit, 1).part("caption").as_deref(), Some("Join Gardens"));
        assert_eq!(of(Mode::Submit, 2).part("caption").as_deref(), Some("Sure?"));
        assert_eq!(of(Mode::Vote, 0).part("buttoninfo").as_deref(), Some("3 left"));
        assert_eq!(of(Mode::Vote, 0).part("info"), None);
    }
}
