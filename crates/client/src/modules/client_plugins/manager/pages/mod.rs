mod discover;
mod guide;
mod installed;
mod plugin;

use markup::html::Element;
use plugin_host::{About, Category, told};
use plugins::permission::Permission;

pub use self::discover::categories;
use super::click::Click;
use super::gallery::Stage;
use super::icons::Icons;
use super::parts::{self, Ask, Mood, Push, Words};
use super::record::Wants;
use super::shelf::{Condition, Installed, Shelf, Trouble};
use super::shop::{Fit, Offer, Problem, Shop};
use super::summary::Summary;
use super::texts::Texts;
use crate::content::dates;
use crate::content::localization::Params;
use crate::engine::keybinds::Shortcuts;
use crate::modules::client_plugins::running::Running;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Installed,
    Discover,
    Plugin(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub elements: Vec<Element>,
    pub on: Vec<String>,
    pub category: usize,
}

pub struct Sight<'a> {
    pub shelf: &'a Shelf,
    pub shop: &'a Shop,
    pub icons: &'a Icons,
    pub running: &'a [Running],
    pub shortcuts: &'a Shortcuts,
    pub texts: &'static Texts,
    pub language: &'static str,
    pub search: &'a str,
    pub category: Option<Category>,
    pub stage: Option<Stage>,
    pub starting: Option<&'a str>,
    pub binding: Option<(&'a str, &'a str)>,
    pub problem: Option<(&'a str, Problem)>,
}

pub fn trouble(texts: &Texts, trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Damaged => texts.bad_file,
        Trouble::OtherVersion => texts.other_version,
        Trouble::Undeclared => texts.undeclared,
        Trouble::Repeated => texts.repeated,
        Trouble::Broken => texts.broken,
        Trouble::TooSlow => texts.too_slow,
    }
}

pub fn problem(texts: &Texts, problem: Problem) -> &'static str {
    match problem {
        Problem::Network => texts.network,
        Problem::NotOpen => texts.closed,
        Problem::NotSigned => texts.not_signed,
        Problem::Older => texts.older,
        Problem::Damaged => texts.damaged,
        Problem::Files => texts.files,
    }
}

impl<'a> Sight<'a> {
    pub fn name(&self, id: &'a str) -> &'a str {
        self.about(id).map_or(id, |about| about.name_in(self.language))
    }

    pub fn author(&self, about: &About) -> (String, Mood) {
        if about.authors.is_empty() {
            return (self.texts.no_author.into(), Mood::Worry);
        }
        (self.texts.from.fill_param("author", &about.authors.join(", ")), Mood::Calm)
    }

    fn count(&self) -> String {
        let installed = self.shelf.installed();
        let on = installed.iter().filter(|installed| self.shelf.condition(installed) == Condition::On).count();
        let on = on + usize::from(!self.shelf.records.is_without_floor_editor);
        self.texts.installed_count.fill_param("on", &on.to_string()).fill_param("all", &(installed.len() + 1).to_string())
    }

    pub fn summary(&self, page: &Page) -> String {
        match page {
            Page::Installed => self.count(),
            Page::Discover => self.texts.discover_note.into(),
            Page::Plugin(id) => self.about(id).map(|about| self.author(about).0).unwrap_or_default(),
        }
    }

    pub fn about(&self, id: &str) -> Option<&'a About> {
        let installed = self.shelf.find(id).and_then(|installed| installed.summary.as_ref()).map(|summary| &summary.about);
        installed.or_else(|| self.shop.offer(id).map(|offer| &offer.about))
    }

    pub fn content(&self, page: &Page) -> Content {
        match page {
            Page::Installed => self.installed(),
            Page::Discover => self.discover(),
            Page::Plugin(id) => self.plugin(id),
        }
    }

    fn introduction(&self, about: &About) -> Words {
        let (author, mood) = self.author(about);
        Words::titled(about.name_in(self.language)).note(&author, mood).detail(told(&about.description, self.language))
    }

    fn version_line(&self, version: &str, offer: Option<&Offer>) -> String {
        let line = self.texts.version.fill_param("version", version);
        let day = offer.filter(|offer| offer.about.version == version).and_then(|offer| offer.published);
        let day = day.map(|day| dates::written((day.day().into(), day.month().into(), day.year().into())));
        day.map_or_else(|| line.clone(), |day| format!("{line}, {day}"))
    }

    fn problem_of(&self, id: &str) -> Option<&'static str> {
        self.problem.filter(|(about, _)| *about == id).map(|(_, why)| self::problem(self.texts, why))
    }

    fn note(&self, installed: &Installed) -> (String, Mood) {
        let texts = self.texts;
        if let Some(problem) = installed.id().and_then(|id| self.problem_of(id)) {
            return (problem.into(), Mood::Worry);
        }
        match (self.shelf.condition(installed), self.shop.news(installed)) {
            (Condition::Waiting, _) => (texts.waiting.into(), Mood::News),
            (Condition::Paused(why) | Condition::Unusable(why), _) => (trouble(texts, why).into(), Mood::Worry),
            (_, Some(offer)) => (texts.news.fill_param("version", &offer.about.version), Mood::News),
            (Condition::On | Condition::Off, None) => (String::new(), Mood::Calm),
        }
    }

    fn controls(&self, installed: &Installed, summary: &Summary) -> Vec<Element> {
        let id = &summary.about.id;
        let remove = || (!installed.is_folder()).then(|| parts::button(&Click::Remove(id.clone()), self.texts.remove, Push::Other));
        let state = match self.shelf.condition(installed) {
            Condition::On | Condition::Off => vec![parts::switch(&Click::Switch(id.clone()))],
            Condition::Waiting => vec![parts::button(&Click::Accept(id.clone()), self.texts.accept, Push::Main)],
            Condition::Paused(_) => {
                let again = parts::button(&Click::StartAgain(id.clone()), self.texts.start_again, Push::Main);
                [again].into_iter().chain(remove()).collect()
            }
            Condition::Unusable(_) => self.discard_button(installed),
        };
        self.update_button(installed).into_iter().chain(state).collect()
    }

    fn discard_button(&self, installed: &Installed) -> Vec<Element> {
        let file = installed.path.file_name().filter(|_| !installed.is_folder()).map(|file| file.to_string_lossy().into_owned());
        file.map(|file| parts::button(&Click::Discard(file), self.texts.remove, Push::Other)).into_iter().collect()
    }

    fn is_busy_with(&self, id: &str) -> bool {
        self.shop.is_busy_with(id) || self.starting == Some(id)
    }

    fn update_button(&self, installed: &Installed) -> Option<Element> {
        let id = &self.shop.news(installed)?.about.id;
        if self.is_busy_with(id) {
            return Some(parts::mark(self.texts.installing));
        }
        Some(parts::button(&Click::Install(id.clone()), self.texts.update, Push::Main))
    }

    fn install_control(&self, offer: &Offer) -> Option<Element> {
        let id = &offer.about.id;
        let texts = self.texts;
        if self.is_busy_with(id) {
            return Some(parts::mark(texts.installing));
        }
        match self.shelf.find(id) {
            Some(installed) => self.update_button(installed).or_else(|| Some(parts::mark(texts.is_installed))),
            None if offer.fit == Fit::NeedsAnotherClient => None,
            None => Some(parts::button(&Click::Install(id.clone()), texts.install, Push::Main)),
        }
    }

    fn offer_note(&self, offer: &Offer) -> (&'static str, Mood) {
        let id = &offer.about.id;
        let needs_client = offer.fit == Fit::NeedsAnotherClient;
        let note = self.problem_of(id).or_else(|| needs_client.then_some(self.texts.needs_client));
        (note.unwrap_or_default(), Mood::Worry)
    }

    fn folder_button(&self) -> Vec<Element> {
        if platform::RUNS_IN_A_PAGE {
            return vec![parts::button(&Click::AddFile, self.texts.add_file, Push::Other)];
        }
        let button = || parts::button(&Click::OpenFolder, self.texts.open_folder, Push::Other);
        self.shelf.is_for_developers().then(button).into_iter().collect()
    }

    pub fn asks(&self, about: &About, wants: &Wants, new: &Wants) -> Vec<Ask> {
        let web = (!wants.hosts.is_empty() && !wants.permissions.contains(&Permission::Web)).then_some(Permission::Web);
        let ask = |permission: Permission| {
            let is_web = permission == Permission::Web;
            let mut text = format!("· {}", self.texts.permission(permission));
            if is_web && !wants.hosts.is_empty() {
                text += &format!(": {}", wants.hosts.join(", "));
            }
            let is_new = new.permissions.contains(&permission) || (is_web && !new.hosts.is_empty());
            if is_new {
                text += &format!(" ({})", self.texts.can_do_new);
            }
            let why = about.why(permission, self.language).map(|why| self.texts.why.fill_param("why", why));
            let mood = match permission {
                Permission::Automation => Mood::Danger,
                _ if is_new => Mood::News,
                _ => Mood::Calm,
            };
            Ask { text, mood, why }
        };
        let mut asks: Vec<Ask> = wants.permissions.iter().copied().chain(web).map(ask).collect();
        asks.sort_by_key(|ask| ask.mood != Mood::Danger);
        asks
    }
}

#[cfg(test)]
mod tests {
    use plugins::actions::{Action, Place};
    use plugins::keys::{Key, Shortcut};

    use super::super::record::RecordPlaces;
    use super::super::shelf::Trust;
    use super::super::shelf::tests::summary;
    use super::super::shop::listing::{
        self,
        tests::{index, listed},
    };
    use super::super::texts::for_language;
    use super::*;
    use crate::modules::game_chat::translate::engine::Language;

    fn acting(id: &str, place: Place) -> Summary {
        let action = Action { owner: "Night".into(), name: "still".into(), places: vec![place].into(), ..Action::default() };
        Summary { actions: vec![action], ..summary(id, &[]) }
    }

    fn shelf(plugins: [Summary; 2]) -> Shelf {
        let mut shelf = Shelf::load(&RecordPlaces::default(), Trust::Given);
        for summary in plugins {
            shelf.arrive(format!("{}.plugin", summary.about.id).into(), Ok(summary));
        }
        shelf
    }

    fn with_sight<T>(shelf: &Shelf, look: impl FnOnce(&Sight) -> T) -> T {
        with_shop(shelf, &Shop::default(), "", look)
    }

    fn with_shop<T>(shelf: &Shelf, shop: &Shop, search: &str, look: impl FnOnce(&Sight) -> T) -> T {
        look(&Sight {
            shelf,
            shop,
            icons: &Icons::default(),
            running: &[],
            shortcuts: &Shortcuts::default(),
            texts: for_language(Language::English),
            language: "en",
            search,
            category: None,
            stage: None,
            starting: None,
            binding: None,
            problem: None,
        })
    }

    #[test]
    fn a_key_is_of_who_chose_it_then_of_the_client_and_then_of_the_first_plugin() {
        let mut shelf = shelf([acting("night-light", Place::Key(Shortcut::new(Key::F6))), acting("bell", Place::Key(Shortcut::new(Key::F6)))]);
        shelf.turn_on("night-light");
        shelf.turn_on("bell");
        let told = |shelf: &Shelf, id: &str| {
            let bound = shelf.find(id).expect("it is there").shortcuts(shelf.record(id)).remove(0);
            with_sight(shelf, |sight| sight.told_of_key(id, &bound))
        };
        let lost = |name: &str| Some(format!("{name} already uses this key. Choose another"));
        assert_eq!((told(&shelf, "bell"), told(&shelf, "night-light")), (lost("Night light"), None));
        shelf.rebind("bell", "Night::still", Some(Shortcut::new(Key::F6)));
        assert_eq!(told(&shelf, "bell"), lost("Night light"), "it is the usual key of both");
        shelf.rebind("night-light", "Night::still", Some(Shortcut::new(Key::F8)));
        assert_eq!((told(&shelf, "bell"), told(&shelf, "night-light")), (None, None));
        shelf.rebind("bell", "Night::still", Some(Shortcut::new(Key::F8)));
        assert_eq!(told(&shelf, "night-light"), None, "the last who chose a key takes it from the other");
        assert_eq!(told(&shelf, "bell"), None);
        shelf.rebind("bell", "Night::still", Some(Shortcut::new(Key::F11)));
        assert_eq!(told(&shelf, "bell"), Some("The client uses this key too".into()), "the player wanted it");
        shelf.rebind("bell", "Night::still", None);
        shelf.turn_off("night-light");
        assert_eq!(told(&shelf, "bell"), None);
    }

    #[test]
    fn what_a_plugin_repeats_by_itself_is_always_told_as_a_danger() {
        let summary = summary("bell", &[Permission::Speak, Permission::Automation]);
        let wants = summary.wants();
        let moods = |new: &Wants| -> Vec<Mood> {
            let told = with_sight(&Shelf::load(&RecordPlaces::default(), Trust::Given), |sight| sight.asks(&summary.about, &wants, new));
            told.into_iter().map(|ask| ask.mood).collect()
        };
        assert_eq!(moods(&Wants::default()), [Mood::Danger, Mood::Calm]);
        assert_eq!(moods(&wants), [Mood::Danger, Mood::News]);
    }

    #[test]
    fn a_command_of_the_client_or_of_another_plugin_is_told() {
        let command = |name: &'static str| Place::Command(name.into());
        let shelf = shelf([acting("night-light", command("glow")), acting("bell", command("glow"))]);
        let commander = |name| with_sight(&shelf, |sight| sight.other_commander("bell", name));
        assert_eq!((commander("glow").is_some(), commander("chooser").is_some(), commander("ring")), (true, true, None));
    }

    #[test]
    fn a_window_that_another_one_opens_is_only_for_those_who_write_plugins() {
        let window = |title: &'static str| Place::Window { title: title.into(), width: 200, height: 0, is_resizable: false };
        let mut notes = acting("night-light", window("Somebody"));
        notes.actions.push(Action {
            name: "all".into(),
            places: vec![window("Everybody"), Place::Command("notes".into())].into(),
            ..Action::default()
        });
        for (trust, is_shown) in [(Trust::OfThePlayer, false), (Trust::Given, true)] {
            let mut shelf = Shelf::load(&RecordPlaces::default(), trust);
            shelf.arrive("night-light.plugin".into(), Ok(notes.clone()));
            let page = with_sight(&shelf, |sight| format!("{:?}", sight.content(&Page::Plugin("night-light".into())).elements));
            assert_eq!((page.contains("Somebody"), page.contains("Everybody")), (is_shown, true));
        }
    }

    #[test]
    fn a_player_sees_nothing_of_those_who_write_plugins() {
        let has = |shelf: &Shelf, click: Click| {
            let pages = [Page::Installed, Page::Discover, Page::Plugin("night-light".into())];
            let content = with_sight(shelf, |sight| pages.map(|page| format!("{:?}", sight.content(&page).elements)).concat());
            content.contains(&format!("\"{}\"", click.name()))
        };
        for (trust, is_for_developers) in [(Trust::OfThePlayer, false), (Trust::Given, true)] {
            let mut shelf = Shelf::load(&RecordPlaces::default(), trust);
            assert_eq!(has(&shelf, Click::OpenFolder), is_for_developers);
            shelf.arrive("night-light.plugin".into(), Ok(summary("night-light", &[])));
            assert_eq!((has(&shelf, Click::Workbench), has(&shelf, Click::Develop)), (is_for_developers, true));
        }
    }

    fn shop(more: &[(&str, &str)]) -> Shop {
        let plugins: Vec<String> =
            more.iter().map(|(id, more)| listed(id, "", b"x").replace("\"permissions\"", &format!("{more}\"permissions\""))).collect();
        Shop::listing(listing::read(1, &index(&plugins)).expect("a list").offers)
    }

    fn cards(content: &Content) -> Vec<String> {
        let cards = content.elements.iter().filter(|element| &*element.tag == "plugin-card");
        cards.filter_map(|card| card.attrs.iter().find(|(name, _)| &**name == "id").map(|(_, id)| id.to_string())).collect()
    }

    #[test]
    fn the_list_begins_with_the_last_published_and_ends_with_what_cannot_be_installed() {
        let shop = shop(&[
            ("bell", r#""published":"2001-01-01","#),
            ("clock", ""),
            ("lamp", r#""published":"2003-01-01","additions":999,"#),
            ("map", r#""published":"2002-01-01","#),
        ]);
        let shown = |search: &str| with_shop(&Shelf::default(), &shop, search, |sight| cards(&sight.discover()));
        assert_eq!(shown(""), ["card:map", "card:bell", "card:clock", "card:lamp"]);
        assert_eq!(shown("bell"), ["card:bell"]);
        assert_eq!(shown("pip bell"), ["card:bell"], "the author and the name together");
        assert_eq!(shown("zebra"), [""; 0]);
    }

    #[test]
    fn a_file_of_no_use_is_taken_away_by_its_name_and_not_by_its_plugin() {
        let mut shelf = Shelf::load(&RecordPlaces::default(), Trust::OfThePlayer);
        shelf.arrive("a.plugin".into(), Ok(summary("bell", &[])));
        shelf.arrive("b.plugin".into(), Ok(summary("bell", &[])));
        shelf.arrive("c.plugin".into(), Err(Trouble::Damaged));
        let page = with_sight(&shelf, |sight| format!("{:?}", sight.installed()));
        let has = |click: Click| page.contains(&format!("\"{}\"", click.name()));
        assert!(has(Click::Discard("b.plugin".into())) && has(Click::Discard("c.plugin".into())));
        assert!(!has(Click::Discard("a.plugin".into())) && !has(Click::Remove("bell".into())));
    }

    #[test]
    fn categories_are_a_choice_when_there_are_two() {
        let of = |more: &[(&str, &str)]| categories(shop(more).offers());
        assert_eq!(of(&[("bell", r#""category":"sounds","#), ("clock", "")]), []);
        assert_eq!(of(&[("bell", r#""category":"sounds","#), ("map", r#""category":"rooms","#)]), [Category::Rooms, Category::Sounds]);
    }

    #[test]
    fn how_it_is_used_is_only_told_when_there_is_something_to_do() {
        let mut quiet = summary("bell", &[]);
        quiet.about.authors.clear();
        let shelf = shelf([quiet, acting("night-light", Place::Command("glow".into()))]);
        let page = |id: &str| with_sight(&shelf, |sight| format!("{:?}", sight.plugin(id)));
        let texts = for_language(Language::English);
        assert_eq!(["bell", "night-light"].map(|id| page(id).contains(texts.places)), [false, true]);
        assert!(page("night-light").contains("Write :glow in the chat"));
        let summaries = ["bell", "night-light"].map(|id| with_sight(&shelf, |sight| sight.summary(&Page::Plugin(id.into()))));
        assert_eq!(summaries, [texts.no_author, "by Pip"]);
    }

    #[test]
    fn the_floor_editor_is_listed_and_counted_as_one_more() {
        let mut shelf = shelf([summary("bell", &[]), summary("night-light", &[])]);
        let told = |shelf: &Shelf| {
            let look = |sight: &Sight| (sight.summary(&Page::Installed), sight.installed().on.contains(&Click::SwitchFloorEditor.name()));
            with_sight(shelf, look)
        };
        assert_eq!(told(&shelf), ("Turned on: 3 of 3".into(), true));
        assert_eq!(with_sight(&shelf, |sight| cards(&sight.installed()))[0], Click::FloorEditor.name());
        shelf.records.is_without_floor_editor = true;
        assert_eq!(told(&shelf), ("Turned on: 2 of 3".into(), false));
    }

    #[test]
    fn an_empty_window_says_what_to_do() {
        let shelf = Shelf::default();
        let pages = with_sight(&shelf, |sight| [Page::Installed, Page::Discover].map(|page| sight.content(&page).elements));
        for elements in pages {
            assert!(format!("{elements:?}").contains("\"empty\""));
        }
    }
}
