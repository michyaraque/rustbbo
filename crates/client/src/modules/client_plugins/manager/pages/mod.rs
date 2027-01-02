mod discover;
mod guide;
mod installed;
mod plugin;
mod settings;

use markup::html::Element;
use plugin_host::{About, Category};
use plugins::api::Method;
use plugins::permission::Permission;
use plugins::requests::METHODS;

pub use self::discover::{Sort, categories};
use super::click::{Click, Tab};
use super::gallery::Stage;
use super::icons::Icons;
use super::parts::{self, Ask, Mood, Push};
use super::record::Wants;
use super::shelf::{Condition, Installed, Shelf, Trouble};
use super::shop::{Fit, Offer, Problem, Shop};
use super::showcase::Feature;
use super::summary::Summary;
use super::texts::Texts;
use crate::assistant::{Accounts, Scope, texts as assistant};
use crate::content::localization::Params;
use crate::engine::keybinds::Shortcuts;
use crate::modules::client_plugins::running::Running;

const KILOBYTE: usize = 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Installed,
    Discover,
    Settings,
    Plugin(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub elements: Vec<Element>,
    pub on: Vec<String>,
    pub sort: usize,
}

impl Content {
    pub fn turned_since(&self, before: &Self) -> Option<String> {
        let turned = |one: &Self, other: &Self| one.on.iter().find(|name| !other.on.contains(name)).cloned();
        match Click::of(&[turned(self, before).or_else(|| turned(before, self))?])? {
            Click::Switch(id) => Some(id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Helper<'a> {
    pub texts: &'static assistant::Texts,
    pub accounts: &'a Accounts,
}

impl Helper<'_> {
    pub fn general(&self) -> String {
        let pick = self.accounts.pick(&Scope::General);
        pick.map_or_else(|| self.texts.nobody.to_owned(), |pick| self.texts.uses.fill_param("model", &pick.model))
    }

    pub fn of(&self, plugin: &str, last: Option<&str>) -> String {
        let own = self.accounts.pick(&Scope::Plugin(plugin.to_owned())).map(|pick| pick.model.as_str());
        match (own.or(last), self.accounts.pick(&Scope::General)) {
            (Some(model), _) => self.texts.uses.fill_param("model", model),
            (None, Some(general)) => self.texts.follows.fill_param("model", &general.model),
            (None, None) => self.texts.nobody.to_owned(),
        }
    }
}

pub struct Sight<'a> {
    pub assistant: Helper<'a>,
    pub shelf: &'a Shelf,
    pub shop: &'a Shop,
    pub icons: &'a Icons,
    pub running: &'a [Running],
    pub shortcuts: &'a Shortcuts,
    pub texts: &'static Texts,
    pub language: &'static str,
    pub search: &'a str,
    pub category: Option<Category>,
    pub sort: Sort,
    pub tab: Option<Tab>,
    pub feature: Option<Feature>,
    pub stage: Option<Stage>,
    pub starting: Option<&'a str>,
    pub binding: Option<(&'a str, &'a str)>,
    pub problem: Option<(&'a str, Problem)>,
    pub now: f64,
    pub is_from_the_shop: bool,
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

    pub fn about(&self, id: &str) -> Option<&'a About> {
        let installed = self.shelf.find(id).and_then(|installed| installed.summary.as_ref()).map(|summary| &summary.about);
        installed.or_else(|| self.shop.offer(id).map(|offer| &offer.about))
    }

    pub fn content(&self, page: &Page) -> Content {
        match page {
            Page::Installed => self.installed(),
            Page::Discover => self.discover(),
            Page::Settings => self.settings(),
            Page::Plugin(id) => self.plugin(id),
        }
    }

    fn problem_of(&self, id: &str) -> Option<&'static str> {
        self.problem.filter(|(about, _)| *about == id).map(|(_, why)| self::problem(self.texts, why))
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

    pub(super) fn is_busy_with(&self, id: &str) -> bool {
        self.shop.is_busy_with(id) || self.starting == Some(id)
    }

    fn fetching(&self, id: &str) -> Element {
        let texts = self.texts;
        let Some((got, whole)) = self.shop.progress(id).filter(|(got, _)| *got > 0) else { return parts::fetching(texts.installing, 0.0) };
        let kilobytes = |bytes: usize| bytes.div_ceil(KILOBYTE).to_string();
        let words = texts.got.fill_param("got", &kilobytes(got)).fill_param("all", &kilobytes(whole));
        parts::fetching(&words, got as f32 / whole.max(1) as f32)
    }

    fn offer_control(&self, offer: &Offer) -> Option<Element> {
        let id = &offer.about.id;
        let is_new = self.shelf.find(id).is_none() && !self.is_busy_with(id) && offer.fit == Fit::Fits;
        if is_new { Some(parts::button(&Click::Install(id.clone()), self.texts.install, Push::Soft)) } else { self.install_control(offer) }
    }

    fn update_button(&self, installed: &Installed) -> Option<Element> {
        let id = &self.shop.news(installed)?.about.id;
        if self.is_busy_with(id) {
            return Some(self.fetching(id));
        }
        Some(parts::button(&Click::Install(id.clone()), self.texts.update, Push::Main))
    }

    fn install_control(&self, offer: &Offer) -> Option<Element> {
        let id = &offer.about.id;
        let texts = self.texts;
        if self.is_busy_with(id) {
            return Some(self.fetching(id));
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

    fn marked(&self, text: &str, is_new: bool) -> String {
        if is_new { format!("· {text} ({})", self.texts.can_do_new) } else { format!("· {text}") }
    }

    pub fn permission_asks(&self, about: &About, wants: &Wants, new: &Wants) -> Vec<Ask> {
        let ask = |permission: Permission| {
            let is_new = new.permissions.contains(&permission);
            let said = about.why(permission, self.language).map(|why| self.texts.why.fill_param("why", why));
            let mood = match permission {
                Permission::Automation | Permission::Floor | Permission::Ai | Permission::Plugins => Mood::Danger,
                _ if is_new => Mood::News,
                _ => Mood::Calm,
            };
            Ask { text: self.marked(self.texts.permission(permission), is_new), mood, lines: Vec::new(), said: said.into_iter().collect() }
        };
        let mut asks: Vec<Ask> = wants.permissions.iter().copied().filter(|&permission| permission != Permission::Web).map(ask).collect();
        asks.sort_by_key(|ask| !ask.is_danger());
        asks
    }

    pub fn web_ask(&self, about: &About, wants: &Wants, new: &Wants, only_new: bool) -> Option<Ask> {
        let (texts, network, fresh) = (self.texts, &wants.network, &new.network);
        if network.is_empty() && !wants.permissions.contains(&Permission::Web) {
            return None;
        }
        let hosts = if network.hosts.is_empty() { about.hosts() } else { &network.hosts };
        let named: Vec<String> = hosts
            .iter()
            .map(|host| if fresh.hosts.contains(host) { format!("{host} ({})", texts.can_do_new) } else { host.clone() })
            .collect();
        let head = if hosts.is_empty() {
            texts.permission(Permission::Web).to_owned()
        } else {
            texts.web_hosts.fill_param("hosts", &named.join(", "))
        };
        let is_new_host = !fresh.hosts.is_empty();
        let ways: [(&[Method], &str); 3] = [
            (&METHODS, texts.web_tells),
            (&[Method::Post, Method::Put, Method::Patch], texts.web_writes),
            (&[Method::Delete], texts.web_deletes),
        ];
        let line = |text: &str, is_new: bool, mood: Mood| {
            let shown = !only_new || is_new;
            let mood = if is_new && mood == Mood::Calm { Mood::News } else { mood };
            shown.then(|| (self.marked(text, is_new && !only_new), mood))
        };
        let mut lines: Vec<(String, Mood)> = ways
            .into_iter()
            .filter_map(|(methods, text)| {
                let used: Vec<&Method> = methods.iter().filter(|method| network.methods.contains(method)).collect();
                let is_new = !used.is_empty() && used.iter().all(|method| fresh.methods.contains(method));
                line(text, is_new, Mood::Calm).filter(|_| !used.is_empty())
            })
            .collect();
        if !network.headers.is_empty() {
            lines.extend(line(texts.web_signs_in, !fresh.headers.is_empty() || is_new_host, Mood::Danger));
        }
        let why = about.why(Permission::Web, self.language).map(|why| texts.why.fill_param("why", why));
        let does = about.does(self.language).map(|does| texts.web_does.fill_param("does", does));
        if why.is_none() || does.is_none() {
            lines.push((texts.web_unexplained.to_owned(), Mood::Worry));
        }
        let mood = if is_new_host { Mood::News } else { Mood::Calm };
        Some(Ask { text: format!("· {head}"), mood, lines, said: why.into_iter().chain(does).collect() })
    }

    pub fn asks(&self, about: &About, wants: &Wants, new: &Wants) -> Vec<Ask> {
        let mut asks = self.permission_asks(about, wants, new);
        asks.extend(self.web_ask(about, wants, new, false));
        asks.sort_by_key(|ask| !ask.is_danger());
        asks
    }

    pub fn new_asks(&self, about: &About, all: &Wants, new: &Wants) -> Vec<Ask> {
        let mut asks = self.permission_asks(about, new, &Wants::default());
        let has_new_hosts = !new.network.hosts.is_empty();
        let web = if new.network.is_empty() && !new.permissions.contains(&Permission::Web) {
            None
        } else {
            self.web_ask(about, all, new, !has_new_hosts)
        };
        asks.extend(web);
        asks.sort_by_key(|ask| !ask.is_danger());
        asks
    }
}

#[cfg(test)]
mod tests {
    use plugins::actions::{Action, Place};
    use plugins::keys::{Key, Shortcut};

    use plugin_host::Reason;
    use plugins::requests::Network;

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
            assistant: Helper { texts: assistant::for_language(Language::English), accounts: &Accounts::default() },
            shelf,
            shop,
            icons: &Icons::default(),
            running: &[],
            shortcuts: &Shortcuts::default(),
            texts: for_language(Language::English),
            language: "en",
            search,
            category: None,
            sort: Sort::default(),
            tab: None,
            feature: None,
            stage: None,
            starting: None,
            binding: None,
            problem: None,
            now: 0.0,
            is_from_the_shop: true,
        })
    }

    fn shown_at(sight: &Sight, id: &str, tab: Tab) -> String {
        let Sight { icons, stage, feature, .. } = sight;
        let sight = Sight { tab: Some(tab), stage: stage.clone(), feature: feature.clone(), icons, ..*sight };
        format!("{:?}", sight.content(&Page::Plugin(id.to_owned())).elements)
    }

    fn web(hosts: &[&str], methods: &[Method], headers: &[&str], (why, does): (&str, &str)) -> Reason {
        let texts = |text: &str| -> plugin_host::Texts {
            if text.is_empty() { plugin_host::Texts::new() } else { [("en".to_owned(), text.to_owned())].into() }
        };
        let names = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
        Reason { why: texts(why), hosts: names(hosts), does: texts(does), methods: methods.to_vec(), headers: names(headers) }
    }

    fn holding(summary: &Summary) -> Shelf {
        let mut shelf = Shelf::load(&RecordPlaces::default(), Trust::Given);
        shelf.arrive(format!("{}.plugin", summary.about.id).into(), Ok(summary.clone()));
        shelf
    }

    #[test]
    fn the_internet_is_told_in_one_block_with_what_it_does_there_and_signing_in_in_red() {
        let mut bot = summary("bot", &[Permission::Speak, Permission::Web]);
        let words = ("To keep a copy of your chats", "Posts each message in a channel");
        let reason = web(&["example.com"], &[Method::Get, Method::Post, Method::Delete], &["Authorization"], words);
        bot.about.permissions.insert("web".into(), reason);
        let shelf = holding(&bot);
        let ask = with_sight(&shelf, |sight| sight.web_ask(&bot.about, &bot.wants(), &Wants::default(), false)).expect("the web");
        assert_eq!(ask.text, "· Connect to the internet, only to: example.com");
        let lines: Vec<(&str, Mood)> = ask.lines.iter().map(|(text, mood)| (text.as_str(), *mood)).collect();
        assert_eq!(
            lines,
            [
                ("· Read pages of these sites and send them what it can see, such as what is said in the room", Mood::Calm),
                ("· Create and change things on these sites", Mood::Calm),
                ("· Delete things on these sites", Mood::Calm),
                ("· Sign in to these sites with a key, token or password you give it", Mood::Danger),
            ]
        );
        let reads = web(&["example.com"], &[Method::Get], &[], words);
        let reading = Summary { about: About { permissions: [("web".into(), reads)].into(), ..bot.about.clone() }, ..bot.clone() };
        let ask = with_sight(&shelf, |sight| sight.web_ask(&reading.about, &reading.wants(), &Wants::default(), false)).expect("the web");
        assert!(ask.lines[0].0.contains("send them what it can see"), "a plugin that only reads can send in the address: {:?}", ask.lines);
        let said =
            ["The author says: To keep a copy of your chats", "What it does there, in the author's words: Posts each message in a channel"];
        assert_eq!(ask.said, said);
        let asks = with_sight(&shelf, |sight| sight.asks(&bot.about, &bot.wants(), &Wants::default()));
        assert!(asks.len() == 2 && asks[0].is_danger() && asks[0].text.contains("example.com"), "signing in is read first: {asks:?}");
        let page = with_sight(&shelf, |sight| shown_at(sight, "bot", Tab::Permissions));
        let (internet, permissions) = (page.find("On the internet").expect("its own section"), page.find("Permissions").expect("the rest"));
        assert!(permissions < internet && page.find("Write in the chat").is_some_and(|speak| speak < internet), "{page}");
    }

    #[test]
    fn what_is_new_on_the_internet_says_so_and_a_web_that_says_nothing_is_a_worry() {
        let mut prices = summary("prices", &[Permission::Web]);
        prices.about.permissions.insert("web".into(), web(&["example.com"], &[], &[], ("", "")));
        let shelf = holding(&prices);
        let ask = with_sight(&shelf, |sight| sight.web_ask(&prices.about, &prices.wants(), &Wants::default(), false)).expect("the web");
        let worry = "The author does not say why it connects to the internet or what it does there".to_owned();
        assert_eq!((ask.lines.len(), &ask.lines[2], ask.said.len()), (3, &(worry, Mood::Worry), 0));
        let hosts = vec!["api.example.com".into(), "example.com".into()];
        let more =
            Wants { network: Network::declared(hosts, vec![Method::Get, Method::Post, Method::Delete], Vec::new()), ..prices.wants() };
        let new = more.beyond(&prices.wants());
        let ask = with_sight(&shelf, |sight| sight.web_ask(&prices.about, &more, &new, false)).expect("the web");
        assert_eq!((ask.text.as_str(), ask.mood), ("· Connect to the internet, only to: api.example.com (New), example.com", Mood::News));
        assert_eq!((&ask.lines[0].1, &ask.lines[2]), (&Mood::Calm, &("· Delete things on these sites (New)".to_owned(), Mood::News)));
        let page = with_sight(&shelf, |sight| shown_at(sight, "prices", Tab::Permissions));
        assert!(!page.contains("\"title\", \"Permissions\"") && page.contains("On the internet"), "nothing else to tell: {page}");
        assert!(with_sight(&shelf, |sight| sight.web_ask(&prices.about, &Wants::default(), &Wants::default(), false)).is_none());
    }

    #[test]
    fn a_key_is_of_who_chose_it_then_of_the_client_and_then_of_the_first_plugin() {
        let mut shelf =
            shelf([acting("night-light", Place::Key(Shortcut::new(Key::F6))), acting("bell", Place::Key(Shortcut::new(Key::F6)))]);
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
    fn the_player_puts_the_icon_of_a_plugin_in_the_bar_or_takes_it_away() {
        let icon = Place::Toolbar { icon: plugins::ui::Image::own("icon.png"), tip: "Glow".into() };
        let mut notes = acting("bell", Place::Command("notes".into()));
        notes.actions[0].places.to_mut().push(Place::Window { title: "Notes".into(), width: 200, height: 0, is_resizable: false });
        let mut shelf = shelf([acting("night-light", icon), notes]);
        let page = |shelf: &Shelf, id: &str| with_sight(shelf, |sight| sight.content(&Page::Plugin(id.to_owned())));
        let is_on = |shelf: &Shelf, id: &str| page(shelf, id).on.contains(&Click::Bar(id.to_owned()).name());
        let told = |shelf: &Shelf, id: &str| format!("{:?}", page(shelf, id).elements).contains("in the bar at the bottom\"");
        assert_eq!((is_on(&shelf, "night-light"), is_on(&shelf, "bell")), (true, false), "as their authors made them");
        assert!(told(&shelf, "bell"), "it can be put there");
        for id in ["night-light", "bell"] {
            shelf.move_to_bar(id);
        }
        assert_eq!((is_on(&shelf, "night-light"), is_on(&shelf, "bell")), (false, true));
        let is_running = |id: &str| shelf.condition(shelf.find(id).expect("it is there")) == Condition::On;
        assert!(is_running("night-light") && is_running("bell"), "moving its icon does not turn it off");
        let quiet = acting("night-light", Place::Command("glow".into()));
        assert!(!told(&holding(&quiet), "night-light"), "it has nothing to open");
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
            let pages = [Page::Installed, Page::Discover, Page::Settings, Page::Plugin("night-light".into())];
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
        fn gather(element: &Element, found: &mut Vec<String>) {
            if &*element.tag == "plugin-card" {
                found.extend(element.attr("id").map(str::to_owned));
            }
            for child in &element.children {
                if let markup::html::Content::Element(child) = child {
                    gather(child, found);
                }
            }
        }
        let mut found = Vec::new();
        content.elements.iter().for_each(|element| gather(element, &mut found));
        found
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
        let by_name = with_shop(&Shelf::default(), &shop, "", |sight| cards(&Sight { sort: Sort::Name, stage: None, feature: None, ..*sight }.discover()));
        assert_eq!(by_name, ["card:bell", "card:clock", "card:map", "card:lamp"]);
    }

    #[test]
    fn a_word_written_wrong_finds_it_and_one_of_nobody_has_a_way_out() {
        let shop = shop(&[("night-light", "")]);
        let found = |search: &str| with_shop(&Shelf::default(), &shop, search, |sight| sight.discover());
        assert_eq!(cards(&found("nigth")), ["card:night-light"]);
        assert!(format!("{:?}", found("zebra")).contains(&Click::ClearFilters.name()));
    }

    #[test]
    fn what_needs_the_player_goes_before_what_is_on_and_what_is_off() {
        let mut shelf = shelf(["bell", "night-light"].map(|id| summary(id, &[])));
        shelf.turn_off("bell");
        shelf.arrive("map.plugin".into(), Ok(summary("map", &[])));
        shelf.pause("map", Some(Trouble::Broken));
        let content = with_sight(&shelf, |sight| sight.installed());
        assert_eq!(cards(&content), ["card:map", "card:night-light", "card:bell"]);
        assert_eq!(content.on, [Click::Switch("night-light".into()).name()]);
        let found = with_shop(&shelf, &Shop::default(), "bell", |sight| cards(&sight.installed()));
        assert_eq!(found, ["card:bell"], "the search is for the installed ones too");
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
    fn the_plugin_that_was_turned_on_or_off_is_the_one_that_goes_over_the_others() {
        let with = |ids: &[&str]| Content { on: ids.iter().map(|id| Click::Switch((*id).into()).name()).collect(), ..Content::default() };
        assert_eq!(with(&["bell"]).turned_since(&with(&["bell", "lamp"])).as_deref(), Some("lamp"));
        assert_eq!(with(&["bell", "lamp"]).turned_since(&with(&["lamp"])).as_deref(), Some("bell"));
        assert_eq!(with(&["bell"]).turned_since(&with(&["bell"])), None);
    }

    #[test]
    fn categories_are_a_choice_when_there_are_two() {
        let of = |more: &[(&str, &str)]| categories(shop(more).offers());
        assert_eq!(of(&[("bell", r#""category":"sounds","#), ("clock", "")]), []);
        assert_eq!(of(&[("bell", r#""category":"sounds","#), ("map", r#""category":"rooms","#)]), [(Category::Rooms, 1), (Category::Sounds, 1)]);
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
        assert!(page("bell").contains(texts.no_author) && page("night-light").contains("by Pip"));
    }

    #[test]
    fn an_empty_window_says_what_to_do() {
        let shelf = Shelf::default();
        let [installed, discover] =
            with_sight(&shelf, |sight| [Page::Installed, Page::Discover].map(|page| format!("{:?}", sight.content(&page).elements)));
        assert!(installed.contains("\"empty\"") && installed.contains(&Click::Discover.name()));
        assert!(discover.contains(for_language(Language::English).looking) && discover.contains("bone"), "the list has not arrived");
    }
}
