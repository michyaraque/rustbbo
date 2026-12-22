mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::GetQuizQuestions;
use proto::wire::Reader;

use super::panel::{Layer, Panel, has, is_close};
use super::track_event;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame};
use crate::session::notification::HelpRequest;
use crate::widgets::progress_indicator;

const PAGE_WIDGET: &str = "page_widget";
const PAGE_COUNT: &str = "help.habboway.page.count";
const DEFAULT_PAGE_COUNT: usize = 6;
const SAFETY_PAGE_COUNT: usize = 7;
const QUIZ_DISABLED: &str = "safety_quiz.disabled";
const TRACKING_CATEGORY: &str = "Quiz";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Booklet {
    Way,
    Safety,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    Next,
    Previous,
    Quiz,
    Finish,
}

fn classify(path: &[String]) -> Option<Click> {
    if is_close(path) {
        return Some(Click::Close);
    }
    let buttons = [
        ("next_button", Click::Next),
        ("back_button", Click::Previous),
        ("previous_button", Click::Previous),
        ("quiz_button", Click::Quiz),
        ("ok_button", Click::Finish),
    ];
    buttons.into_iter().find(|(name, _)| has(path, name)).map(|(_, click)| click)
}

impl Booklet {
    const fn view(self) -> &'static str {
        match self {
            Self::Way => "way",
            Self::Safety => "safety_booklet",
        }
    }

    const fn quiz(self) -> &'static str {
        match self {
            Self::Way => "HabboWay1",
            Self::Safety => "SafetyQuiz1",
        }
    }
}

struct Open {
    booklet: Booklet,
    panel: Panel,
    page: usize,
    last: usize,
    with_quiz: bool,
}

impl Open {
    fn turn(&mut self, page: usize) {
        self.page = page.min(self.last);
        let ending = self.page == self.last;
        let (panel, page) = (&mut self.panel, self.page);
        match self.booklet {
            Booklet::Way => {
                panel.image("dove_image", if ending { "help_habboway_dove_on" } else { "help_habboway_dove_off" });
                panel.show("final_page", ending);
            }
            Booklet::Safety => {
                let state = if ending { "on" } else { "off" };
                panel.image("safety_image", format!("${{image.library.url}}safetyquiz/safety_{state}.png"));
                panel.show("final_page", ending && self.with_quiz);
                panel.show("final_page_no_questions", ending && !self.with_quiz);
            }
        }
        panel.show("page_container", !ending);
        if let Some(widget) = panel.window.node_mut(PAGE_WIDGET) {
            progress_indicator::place(widget, if ending { 0 } else { page + 1 });
        }
        panel.show("previous_button", page > 0);
    }

    fn write(&mut self, text: impl Fn(&str) -> String) {
        if self.page == self.last {
            return;
        }
        let page = self.page;
        match self.booklet {
            Booklet::Way => {
                self.panel.image("illustration", format!("${{image.library.url}}habboway/page_{page}.png"));
                for side in ["correct", "wrong"] {
                    for part in ["title", "description"] {
                        self.panel.caption(&format!("{side}_{part}"), text(&format!("habbo.way.page.{page}.{side}.{part}")));
                    }
                }
            }
            Booklet::Safety => {
                self.panel.image("illustration", format!("${{image.library.url}}safetyquiz/page_{page}.png"));
                for part in ["title", "description"] {
                    self.panel.caption(part, text(&format!("safety.booklet.page.{page}.{part}")));
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Booklets {
    way: Option<Open>,
    safety: Option<Open>,
}

impl ModuleDef<Client> for Booklets {
    const MANIFEST: Manifest = Manifest::new("game_help_booklets")
        .views(views::VIEWS)
        .describe("Hotel way and safety booklets")
        .deps(&["game_help"])
        .autoload(40)
        .packets(&["QuizData"])
        .layer(211);
}

impl Booklets {
    fn slot(&mut self, booklet: Booklet) -> &mut Option<Open> {
        match booklet {
            Booklet::Way => &mut self.way,
            Booklet::Safety => &mut self.safety,
        }
    }

    fn open(&mut self, ctx: &mut Ctx, booklet: Booklet) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let variables = &boot.gamedata.variables;
        let last = match booklet {
            Booklet::Way => variables.get(PAGE_COUNT).and_then(|count| count.trim().parse().ok()).unwrap_or(DEFAULT_PAGE_COUNT),
            Booklet::Safety => SAFETY_PAGE_COUNT,
        };
        let Some(mut panel) = Panel::open(ctx, booklet.view(), Layer::Modal) else { return };
        let with_quiz = !variables.boolean(QUIZ_DISABLED);
        match booklet {
            Booklet::Way => {
                if let Some(widget) = panel.window.node_mut(PAGE_WIDGET) {
                    progress_indicator::resize(widget, last);
                }
            }
            Booklet::Safety => panel.show("safety.quiz.explanation", with_quiz),
        }
        *self.slot(booklet) = Some(Open { booklet, panel, page: 0, last, with_quiz });
        self.turn(ctx, booklet, 0);
        if booklet == Booklet::Safety {
            track_event(ctx, [TRACKING_CATEGORY, "", "talent.quiz.open", ""], 0);
        }
    }

    fn flip(&mut self, ctx: &mut Ctx, booklet: Booklet, page: usize) {
        self.turn(ctx, booklet, page);
        if let Some(open) = self.slot(booklet).as_ref().filter(|_| booklet == Booklet::Safety) {
            track_event(ctx, [TRACKING_CATEGORY, &open.page.to_string(), "talent.quiz.change_page", ""], 0);
        }
    }

    fn turn(&mut self, ctx: &Ctx, booklet: Booklet, page: usize) {
        let (Some(open), Some(boot)) = (self.slot(booklet).as_mut(), ctx.state.boot.as_ref()) else { return };
        open.turn(page);
        open.write(|key| boot.gamedata.texts.get(key).unwrap_or_default());
    }

    fn click(&mut self, ctx: &mut Ctx, booklet: Booklet, click: Click) {
        let page = self.slot(booklet).as_ref().map_or(0, |open| open.page);
        match click {
            Click::Close => *self.slot(booklet) = None,
            Click::Next => self.flip(ctx, booklet, page + 1),
            Click::Previous => self.flip(ctx, booklet, page.saturating_sub(1)),
            Click::Quiz => ctx.post(&GetQuizQuestions(booklet.quiz())),
            Click::Finish => {
                ctx.post(&GetQuizQuestions(booklet.quiz()));
                *self.slot(booklet) = None;
            }
        }
    }
}

impl Module<Client> for Booklets {
    fn packet(&mut self, _: &mut Ctx, _: &str, _: &mut Reader) {
        (self.way, self.safety) = (None, None);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Help(HelpRequest::Way) => self.open(ctx, Booklet::Way),
            Event::Help(HelpRequest::SafetyBooklet) => self.open(ctx, Booklet::Safety),
            Event::Confirmed(ConfirmAction::ModerationNoticeClosed) | Event::Dismissed(ConfirmAction::ModerationNoticeClosed) => {
                self.open(ctx, Booklet::Way);
            }
            _ => {
                for booklet in [Booklet::Safety, Booklet::Way] {
                    let Some(open) = self.slot(booklet).as_mut() else { continue };
                    if let Some(click) = open.panel.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) {
                        return self.click(ctx, booklet, click);
                    }
                }
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        for open in [&mut self.way, &mut self.safety].into_iter().flatten() {
            open.panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_turn_the_pages() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "page_container", "next_button"])), Some(Click::Next));
        assert_eq!(classify(&path(&["", "final_page", "back_button"])), Some(Click::Previous));
        assert_eq!(classify(&path(&["", "header_button_close"])), Some(Click::Close));
        assert_eq!(classify(&path(&["", "page_container"])), None);
    }
}
