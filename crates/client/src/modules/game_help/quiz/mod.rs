mod round;
mod views;

use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::Quiz;
use proto::wire::Reader;
use ui::layout::Node;
use ui::skin::State as Look;

use self::round::Round;
use super::panel::{Layer, Panel, has, is_close};
use crate::content::localization::fill;
use crate::host::{Client, Ctx, Event, Frame};

const VIEW: &str = "way_quiz";
const ANSWER: &str = "answer_";
const ANSWERS: &str = "answer_list";
const RADIO_CAPTION: &str = "_CAPTION_TEXT";
const ANALYSIS: &str = "analysis_pane";
const ITEMLIST: &str = "_ITEMLIST";
const ANALYSIS_SPACING: &str = "4";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Question,
    Success,
    Failure,
    Analysis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    Previous,
    Next,
    Review,
    Answer(usize),
}

fn classify(path: &[String]) -> Option<Click> {
    if let Some(answer) = path.iter().find_map(|name| name.strip_prefix(ANSWER)?.parse().ok()) {
        return Some(Click::Answer(answer));
    }
    let buttons =
        [("exit_button", Click::Close), ("prev_button", Click::Previous), ("next_button", Click::Next), ("review_button", Click::Review)];
    if is_close(path) { Some(Click::Close) } else { buttons.into_iter().find(|(name, _)| has(path, name)).map(|(_, click)| click) }
}

struct Open {
    panel: Panel,
    round: Round,
    answer: Node,
    mistake: Node,
}

fn list<'a>(panel: &'a mut Panel, name: &str) -> Option<&'a mut Node> {
    let node = panel.window.node_mut(name)?;
    if node.find_tag(ITEMLIST).is_some() { node.find_tag_mut(ITEMLIST) } else { Some(node) }
}

fn take_template(panel: &mut Panel, name: &str) -> Node {
    list(panel, name).map(|node| std::mem::take(&mut node.children)).and_then(|children| children.into_iter().next()).unwrap_or_default()
}

impl Open {
    fn new(ctx: &mut Ctx, quiz: Quiz) -> Option<Self> {
        let mut panel = Panel::open(ctx, VIEW, Layer::Modal)?;
        let mut answer = take_template(&mut panel, ANSWERS);
        let width = answer.rect.w;
        if let Some(caption) = answer.find_mut(RADIO_CAPTION) {
            caption.rect.w = width;
        }
        let mut mistake = take_template(&mut panel, ANALYSIS);
        if let Some(answers) = panel.window.node_mut(ANSWERS) {
            answers.kind = "itemlist_vertical".into();
        }
        if let Some(analysis) = list(&mut panel, ANALYSIS) {
            analysis.vars.insert("spacing".into(), ANALYSIS_SPACING.into());
        }
        let round = Round::new(quiz);
        let library = |file: &str| format!("${{image.library.url}}{file}");
        let explanation = if round.is_way() {
            panel.image("question_illustration", library("habboway/quiz_question.png"));
            panel.image("indicator_image", "help_habboway_dove_on");
            panel.image("success_illustration", library("habboway/quiz_success.png"));
            "help_habboway_dove_quizz".to_owned()
        } else {
            panel.image("question_illustration", library("safetyquiz/question_illustration.png"));
            panel.image("indicator_image", library("safetyquiz/safety_on.png"));
            panel.image("failure_illustration", library("safetyquiz/result_failure.png"));
            panel.image("success_illustration", library("safetyquiz/result_success.png"));
            library("safetyquiz/safety_on.png")
        };
        if let Some(image) = mistake.find_mut("explanation_illustration") {
            image.vars.insert("asset_uri".into(), explanation.into());
        }
        Some(Self { panel, round, answer, mistake })
    }

    fn ask(&mut self, texts: &Variables) {
        let Some(question) = self.round.question() else { return };
        let code = self.round.code.clone();
        let captions: Vec<String> = (0..)
            .map_while(|answer: usize| texts.get(&format!("quiz.{code}.answer.{question}.{answer}")).filter(|text| !text.is_empty()))
            .collect();
        let selected = self.round.selected();
        let order = self.round.order(captions.len(), &ahash::RandomState::new());
        let answers = order
            .iter()
            .filter_map(|&answer| {
                let mut node = self.answer.clone();
                node.name = format!("{ANSWER}{answer}").into();
                node.set_caption(captions.get(answer)?);
                node.state = if selected == Some(answer) { Look::Selected } else { Look::Default };
                Some(node)
            })
            .collect();
        if let Some(list) = self.panel.window.node_mut(ANSWERS) {
            list.children = answers;
        }
        self.panel.caption("question", texts.get(&format!("quiz.{code}.question.{question}")).unwrap_or_default());
        self.panel.show("prev_dimmer", self.round.position() == 0);
        self.panel.show("next_dimmer", selected.is_none());
        self.show(texts, Page::Question);
    }

    fn show(&mut self, texts: &Variables, page: Page) {
        for (pane, shown) in [
            ("question_pane", page == Page::Question),
            ("prev_next_buttons", page == Page::Question),
            ("success_pane", page == Page::Success),
            ("failure_pane", page == Page::Failure),
            ("failure_buttons", page == Page::Failure),
            (ANALYSIS, page == Page::Analysis),
            ("exit_button_container", matches!(page, Page::Success | Page::Analysis)),
            ("indicator_image", matches!(page, Page::Question | Page::Analysis)),
            ("top_indicator", matches!(page, Page::Question | Page::Analysis)),
        ] {
            self.panel.show(pane, shown);
        }
        let text = |round: &Round, part: &str| texts.get(&round.key(part)).unwrap_or_default();
        let count = self.round.count().to_string();
        let title = match page {
            Page::Question => {
                let position = fill(&text(&self.round, "question.page"), "current_page", &(self.round.position() + 1).to_string());
                self.panel.caption("top_indicator", fill(&position, "page_count", &count));
                "question.title"
            }
            Page::Success => {
                self.panel.caption("success_results", fill(&text(&self.round, "success.results"), "question_count", &count));
                "success.title"
            }
            Page::Failure => {
                let results = fill(&text(&self.round, "failure.results"), "correct_count", &self.round.correct().to_string());
                self.panel.caption("failure_results", fill(&results, "total_count", &count));
                self.panel.caption("failure_advice", text(&self.round, "failure.advice"));
                "failure.title"
            }
            Page::Analysis => {
                self.panel.caption("top_indicator", text(&self.round, "analysis.top"));
                self.analyse(texts);
                "analysis.title"
            }
        };
        let title = text(&self.round, title);
        self.panel.title(&title);
    }

    fn analyse(&mut self, texts: &Variables) {
        let code = &self.round.code;
        let mut items: Vec<Node> = self
            .round
            .mistakes()
            .map(|mistake| {
                let mut item = self.mistake.clone();
                let answer = format!("{}.{}", mistake.question, mistake.answer);
                for (name, key) in [
                    ("question", format!("quiz.{code}.question.{}", mistake.question)),
                    ("answer", format!("quiz.{code}.answer.{answer}")),
                    ("explanation", format!("quiz.{code}.explanation.{answer}")),
                ] {
                    if let Some(node) = item.find_mut(name) {
                        node.caption = texts.get(&key).unwrap_or_default();
                    }
                }
                item
            })
            .collect();
        if let Some(last) = items.last_mut() {
            last.take("separator");
        }
        if let Some(list) = list(&mut self.panel, ANALYSIS) {
            list.children = items;
        }
    }
}

#[derive(Default)]
pub struct QuizWindow {
    open: Option<Open>,
}

impl ModuleDef<Client> for QuizWindow {
    const MANIFEST: Manifest = Manifest::new("game_help_quiz")
        .views(views::VIEWS)
        .describe("Quizzes about the hotel way and safety")
        .deps(&["game_help"])
        .autoload(40)
        .packets(&["QuizData", "QuizResults"])
        .layer(212);
}

impl Module<Client> for QuizWindow {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let (Ok(quiz), Some(boot)) = (Quiz::parse(r), ctx.state.boot.clone()) else { return };
        let texts = &boot.gamedata.texts;
        if name == "QuizData" {
            self.open = Open::new(ctx, quiz);
            if let Some(open) = self.open.as_mut() {
                open.ask(texts);
            }
        } else if let Some(open) = self.open.as_mut() {
            let page = if quiz.questions.is_empty() { Page::Success } else { Page::Failure };
            open.round.finish(quiz.questions);
            open.show(texts, page);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.open.as_mut() else { return };
        let Some(click) = open.panel.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = &boot.gamedata.texts;
        match click {
            Click::Close => self.open = None,
            Click::Previous => {
                open.round.back();
                open.ask(texts);
            }
            Click::Next => match open.round.advance() {
                Some(answers) => ctx.post(&answers),
                None => open.ask(texts),
            },
            Click::Review => open.show(texts, Page::Analysis),
            Click::Answer(answer) => {
                open.round.select(answer);
                open.ask(texts);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(open) = self.open.as_mut() {
            open.panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_buttons_resolve_to_clicks() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "question_pane", "answer_list", "answer_2"])), Some(Click::Answer(2)));
        assert_eq!(classify(&path(&["", "prev_next_buttons", "next_button"])), Some(Click::Next));
        assert_eq!(classify(&path(&["", "failure_buttons", "exit_button"])), Some(Click::Close));
        assert_eq!(classify(&path(&["", "question_pane", "answer_list"])), None);
    }
}
