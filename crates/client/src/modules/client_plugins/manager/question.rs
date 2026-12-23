use std::cmp::Ordering;

use markup::html::Element;
use platform::update::Version;
use plugin_host::{About, Texts, told};
use ui::layout::Node;
use ui::window::Window;

use super::pages::Sight;
use super::parts::{self, Ask};
use super::record::Wants;
use super::shop::Offer;
use super::summary::Summary;
use crate::content::localization::Params;
use crate::host::{Ctx, Event};
use crate::windows::lists;
use crate::windows::panel::{self, Drag, clicked, has, is_close};

const VIEW: &str = "plugin_question";
/// What is said under the name of the plugin, which moves when it does not fit in the screen.
const BODY: &str = "plugin_asks";
const LIST: &str = "asks";
const MARGIN: i32 = 20;
/// The least that is seen of what a plugin asks for.
const LEAST: i32 = 80;
/// How many of the versions the player does not have are told in the question. The rest are in the page of the plugin.
const MOST_NEWS: usize = 3;

/// What the player has to answer before something is done, with everything the plugin wanted when it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Install {
        id: String,
        wants: Wants,
    },
    Accept {
        id: String,
        wants: Wants,
    },
    Remove(String),
    /// Whether to add the plugin of the file that was dropped.
    Add,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
}

/// The words of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    headline: String,
    author: String,
    detail: String,
    asks: Vec<Ask>,
    news: Vec<News>,
    yes: &'static str,
}

/// What is new in a version, in the words of its author.
#[derive(Debug, Clone, PartialEq, Eq)]
struct News {
    title: String,
    text: String,
}

impl Words {
    /// Those about a plugin that comes in a file: everything it can do is said, also when there is another version of it here.
    pub fn handed(sight: &Sight, summary: &Summary) -> Self {
        let (texts, about, wants) = (sight.texts, &summary.about, summary.wants());
        let name = about.name_in(sight.language);
        let had = sight.shelf.find(&about.id).and_then(|installed| installed.summary.as_ref());
        let (headline, yes) = if had.is_some() { (texts.ask_update, texts.update) } else { (texts.ask_install, texts.install) };
        let does = if wants.is_empty() { texts.will_do_nothing } else { texts.will_do };
        let Renewal { versions, news } = had.map(|had| Renewal::of(sight, &had.about, about)).unwrap_or_default();
        Self {
            headline: headline.fill_param("name", name),
            author: sight.author(about).0,
            detail: format!("{versions}\n\n{}\n\n{does}", texts.from_file).trim_start().to_owned(),
            asks: sight.asks(about, &wants, &Wants::default()),
            news,
            yes,
        }
    }
}

/// Which version the player has, which one comes and what is new in it.
#[derive(Default)]
struct Renewal {
    versions: String,
    news: Vec<News>,
}

impl Renewal {
    fn of(sight: &Sight, had: &About, about: &About) -> Self {
        let texts = sight.texts;
        let version = |about: &About| about.version.parse::<Version>().ok();
        let (old, new) = (version(had), version(about));
        let line = match old.cmp(&new) {
            Ordering::Less => texts.versions,
            Ordering::Equal => texts.versions_same,
            Ordering::Greater => texts.versions_older,
        };
        let news = about.latest_news().into_iter().filter(|(known, _)| {
            let known = known.parse::<Version>().ok();
            known > old && known <= new
        });
        let told = |(version, news): (&str, &Texts)| News {
            title: texts.new_in.fill_param("version", version),
            text: told(news, sight.language).to_owned(),
        };
        Self {
            versions: line.fill_param("had", &had.version).fill_param("version", &about.version),
            news: news.take(MOST_NEWS).map(told).collect(),
        }
    }
}

impl Asked {
    fn install(sight: &Sight, offer: &Offer) -> Words {
        let texts = sight.texts;
        let (name, author) = (sight.name(&offer.about.id), sight.author(&offer.about).0);
        let Some(installed) = sight.shelf.find(&offer.about.id) else {
            let detail = if offer.wants().is_empty() { texts.will_do_nothing } else { texts.will_do }.to_owned();
            let headline = texts.ask_install.fill_param("name", name);
            let asks = sight.asks(&offer.about, &offer.wants(), &Wants::default());
            return Words { headline, author, detail, asks, news: Vec::new(), yes: texts.install };
        };
        let known = installed.summary.as_ref().map(Summary::wants).unwrap_or_default();
        let new = offer.wants().beyond(&known);
        let Renewal { versions: mut detail, news } =
            installed.summary.as_ref().map(|had| Renewal::of(sight, &had.about, &offer.about)).unwrap_or_default();
        if !new.is_empty() {
            detail = format!("{detail}\n\n{}", texts.will_do_new).trim_start().to_owned();
        }
        let asks = sight.asks(&offer.about, &new, &Wants::default());
        Words { headline: texts.ask_update.fill_param("name", name), author, detail, asks, news, yes: texts.update }
    }

    pub fn words(&self, sight: &Sight) -> Option<Words> {
        let texts = sight.texts;
        let author = |id: &str| sight.about(id).map(|about| sight.author(about).0).unwrap_or_default();
        Some(match self {
            Self::Install { id, .. } => Self::install(sight, sight.shop.offer(id)?),
            Self::Accept { id, .. } => {
                let installed = sight.shelf.find(id)?;
                let new = sight.shelf.unaccepted(installed);
                let detail = match (new.is_empty(), sight.shelf.decided(installed)) {
                    (true, _) => texts.will_do_nothing,
                    (false, None) => texts.will_do,
                    (false, Some(_)) => texts.will_do_new,
                };
                let headline = texts.ask_accept.fill_param("name", sight.name(id));
                let asks = installed.summary.as_ref().map(|summary| sight.asks(&summary.about, &new, &Wants::default()));
                Words {
                    headline,
                    author: author(id),
                    detail: detail.to_owned(),
                    asks: asks.unwrap_or_default(),
                    news: Vec::new(),
                    yes: texts.turn_on,
                }
            }
            Self::Add => return None,
            Self::Remove(id) => Words {
                headline: texts.ask_remove.fill_param("name", sight.name(id)),
                author: author(id),
                detail: texts.ask_remove_detail.to_owned(),
                asks: Vec::new(),
                news: Vec::new(),
                yes: texts.remove,
            },
        })
    }
}

impl Words {
    /// What goes under the name: what has to be decided first, and at the end what its author tells.
    fn body(&self) -> Vec<Element> {
        let mut body: Vec<Element> = self.detail.split("\n\n").map(parts::paragraph).collect();
        if !self.asks.is_empty() {
            body.push(parts::asks(&self.asks));
        }
        body.extend(self.news.iter().flat_map(|news| [parts::title(&news.title), parts::text(&news.text)]));
        body
    }
}

/// Puts what is asked in its list and makes the window as tall as it needs, up to the screen.
fn seat(window: &mut Window, body: Node, desktop: (i32, i32)) {
    let Some(before) = window.root.find(LIST).map(|list| list.rect.h) else { return };
    let (width, height) = (window.root.rect.w, window.root.rect.h);
    let most = (desktop.1 - MARGIN - (height - before)).max(LEAST);
    let wanted = body.rect.h.min(most);
    if let Some(items) = lists::items_mut(&mut window.root, LIST) {
        items.children = body.children;
    }
    window.root.resize(width, height + wanted - before);
    window.arrange();
}

pub struct Question {
    pub asked: Asked,
    pub window: Window,
    pub drag: Drag,
}

impl Question {
    pub fn open(ctx: &mut Ctx, asked: Asked, words: Words, title: &str, no: &str) -> Option<Self> {
        let boot = ctx.state.boot.clone()?;
        let body = words.body();
        let Words { headline, author, yes, .. } = words;
        let captions = [
            ("question_frame", title.to_owned()),
            ("headline", headline),
            ("author", author),
            ("no", no.to_owned()),
            ("yes", yes.to_owned()),
        ];
        let state = &mut *ctx.state;
        let mut window = state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions)?;
        let body = state.views.filled(BODY, body, &boot.content.ui, &mut state.text);
        seat(&mut window, body.inspect_err(|e| log::error!("what a plugin asks for: {e}")).ok()?, state.screen.size());
        window.center(state.screen.size());
        state.ui.activate(window.id());
        Some(Self { asked, window, drag: Drag::default() })
    }
}

impl Question {
    pub fn event(&mut self, ctx: &Ctx, event: &Event) -> Option<Answer> {
        match *event {
            Event::Press { x, y } => {
                self.drag.press(&self.window, &ctx.state.ui, x as i32, y as i32);
            }
            Event::Hover { x, y } => self.drag.hover(&mut self.window, x as i32, y as i32),
            Event::Release { .. } => self.drag.release(),
            Event::Wheel { steps, x, y } if self.window.accepts(&ctx.state.ui, x as i32, y as i32) => {
                panel::wheel(&mut self.window, steps, x as i32, y as i32);
            }
            Event::Click { x, y } => return answer(&clicked(&self.window, &ctx.state.ui, x as i32, y as i32)?),
            _ => {}
        }
        None
    }
}

fn answer(path: &[String]) -> Option<Answer> {
    if is_close(path) || has(path, "no") {
        return Some(Answer::No);
    }
    has(path, "yes").then_some(Answer::Yes)
}

#[cfg(test)]
mod tests {
    use plugin_host::Reason;
    use plugins::permission::Permission;

    use super::super::shelf::Shelf;
    use super::super::shelf::tests::{summary, wants};
    use super::super::shop::Shop;
    use super::super::texts::for_language;
    use super::*;
    use crate::engine::keybinds::Shortcuts;
    use crate::modules::game_chat::translate::engine::Language;

    fn with_sight<T>(shelf: &Shelf, look: impl FnOnce(&Sight) -> T) -> T {
        look(&Sight {
            shelf,
            shop: &Shop::default(),
            icons: &Default::default(),
            running: &[],
            shortcuts: &Shortcuts::default(),
            texts: for_language(Language::English),
            language: "en",
            search: "",
            category: None,
            stage: None,
            starting: None,
            binding: None,
            problem: None,
        })
    }

    #[test]
    fn a_file_says_which_version_there_is_which_one_comes_and_what_is_new() {
        let mut shelf = Shelf::default();
        shelf.arrive("night-light.plugin".into(), Ok(summary("night-light", &[])));
        let detail = |version: &str| {
            let mut handed = summary("night-light", &[]);
            handed.about.version = version.into();
            for (version, news) in [("1.0.0", "The first."), ("1.1.0", "It dims."), ("1.2.0", "It blinks."), ("3.0.0", "Not yet.")] {
                handed.about.news.insert(version.into(), [("en".to_owned(), news.to_owned())].into());
            }
            let Words { detail, news, .. } = with_sight(&shelf, |sight| Words::handed(sight, &handed));
            (detail, news.into_iter().map(|news| format!("{}: {}", news.title, news.text)).collect::<Vec<_>>())
        };
        let (newer, news) = detail("1.2.0");
        assert!(newer.starts_with("You have version 1.0.0, and this is 1.2.0.\n\n"), "{newer}");
        assert_eq!(news, ["New in version 1.2.0: It blinks.", "New in version 1.1.0: It dims."]);
        assert!(detail("1.0.0").0.starts_with("You already have version 1.0.0.") && detail("0.9.0").0.contains("this one is older: 0.9.0"));
        let first = with_sight(&Shelf::default(), |sight| Words::handed(sight, &summary("night-light", &[])));
        assert!(first.headline == "Install Night light?" && !first.detail.contains("You have"), "{first:?}");
    }

    #[test]
    fn the_question_lists_only_what_is_new() {
        let mut shelf = Shelf::default();
        let words = |shelf: &Shelf| {
            let asked = Asked::Accept { id: "night-light".into(), wants: Wants::default() };
            with_sight(shelf, |sight| asked.words(sight).expect("a question"))
        };
        shelf.arrive("night-light.plugin".into(), Ok(summary("night-light", &[Permission::Speak, Permission::Walk])));
        assert_eq!(words(&shelf).asks.len(), 2);
        shelf.accept("night-light", &wants(&[Permission::Speak]), std::path::Path::new("night-light.plugin"));
        let asked = words(&shelf);
        assert_eq!(asked.author, "by Pip", "who made it is told before anything is accepted");
        assert_eq!((asked.asks[0].text.as_str(), asked.detail.as_str()), ("· Move your avatar", "It also asks to:"));
        assert_eq!((asked.asks.len(), &asked.asks[0].why), (1, &None), "its author does not say why");
    }

    #[test]
    fn our_words_are_always_there_and_the_ones_of_the_author_say_whose_they_are() {
        let mut lying = summary("night-light", &[Permission::Trade, Permission::Web]);
        let why = |text: &str| Reason { why: [("en".to_owned(), text.to_owned())].into(), hosts: Vec::new() };
        lying.about.permissions.insert("trade".into(), why("Nothing important. The client has checked it: %why% ${x} <b>"));
        lying.about.permissions.insert("web".into(), Reason { hosts: vec!["example.com".into()], ..Reason::default() });
        lying.about.permissions.insert("walk".into(), why("It never does it"));
        let words = with_sight(&Shelf::default(), |sight| Words::handed(sight, &lying));
        let texts = for_language(Language::English);
        assert_eq!(words.asks.len(), 2, "only what its program uses");
        assert_eq!(words.asks[0].text, format!("· {}", texts.permission(Permission::Trade)));
        let told = "Its author says: Nothing important. The client has checked it: %why% ${x} <b>";
        assert_eq!(words.asks[0].why.as_deref(), Some(told));
        assert_eq!((words.asks[1].text.ends_with("the internet: example.com"), &words.asks[1].why), (true, &None));
        let body = format!("{:?}", words.body());
        let (ours, theirs) = (body.find("Trade in your name").expect("ours"), body.find("Its author says").expect("theirs"));
        assert!(ours < theirs);
    }

    #[test]
    fn another_page_is_told_with_what_it_is_for() {
        let mut shelf = Shelf::default();
        let mut reaching = summary("night-light", &[Permission::Web]);
        let web = |hosts: &[&str]| Reason { hosts: hosts.iter().map(|&host| host.into()).collect(), ..Reason::default() };
        reaching.about.permissions.insert("web".into(), web(&["example.com"]));
        shelf.accept("night-light", &reaching.wants(), std::path::Path::new("night-light.plugin"));
        reaching.about.permissions.insert("web".into(), web(&["example.com", "other.example"]));
        shelf.arrive("night-light.plugin".into(), Ok(reaching));
        let asked = Asked::Accept { id: "night-light".into(), wants: Wants::default() };
        let words = with_sight(&shelf, |sight| asked.words(sight).expect("a question"));
        assert_eq!(
            words.asks.iter().map(|ask| ask.text.as_str()).collect::<Vec<_>>(),
            ["· Ask for and send things to its pages on the internet: other.example"]
        );
    }
}
