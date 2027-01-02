use std::time::Duration;

use markup::html::Element;
use platform::update::Version;
use plugin_host::{About, told};
use plugins::actions::Place;
use plugins::hosts::SCHEME;
use plugins::permission::Permission;

use super::super::click::{Click, Tab};
use super::super::in_bar::InBar;
use super::super::parts::{self, Ask, Mood, Push, TabHead, Words};
use super::super::record::Wants;
use super::super::shelf::{Condition, Installed};
use super::super::shop::Offer;
use super::super::summary::Summary;
use super::super::texts::Texts;
use super::{Content, Sight};
use crate::content::dates;
use crate::content::localization::Params;
use crate::modules::client_plugins::kept::Talks;
use crate::modules::client_plugins::roster::running_named;
use crate::modules::client_plugins::running::Running;

const LITTLE: Duration = Duration::from_micros(150);
const MUCH: Duration = Duration::from_micros(1500);

enum Since<'a> {
    Only(&'a str),
    After(Version),
}

impl Sight<'_> {
    pub(super) fn plugin(&self, id: &str) -> Content {
        let offer = self.shop.offer(id);
        match (self.shelf.find(id).and_then(|installed| Some((installed, installed.summary.as_ref()?))), offer) {
            (Some((installed, summary)), _) => self.own(installed, summary, offer),
            (None, Some(offer)) => self.offered(offer),
            (None, None) => Content::default(),
        }
    }

    fn crumbs(&self, about: &About) -> Element {
        let texts = self.texts;
        let is_from_the_shop = self.is_from_the_shop;
        let category = about.category.filter(|_| is_from_the_shop).map(|category| texts.category(category));
        parts::crumbs(if is_from_the_shop { texts.discover } else { texts.installed }, category)
    }

    fn hero(&self, about: &About, note: (&str, Mood), controls: Vec<Element>) -> Element {
        let author = self.author(about);
        let visit = about.page.is_some().then(|| Click::Visit(about.id.clone()));
        parts::hero(&self.told(about, (&author.0, author.1)), visit.as_ref(), note, controls)
    }

    fn facts(&self, about: &About, offer: Option<&Offer>, permissions: usize) -> Element {
        let texts = self.texts;
        let mut facts = vec![(texts.version_name, about.version.clone())];
        if let Some(offer) = offer.filter(|offer| offer.about.version == about.version) {
            let day = offer.published.map(|day| dates::written((day.day().into(), day.month().into(), day.year().into())));
            facts.extend(day.map(|day| (texts.published, day)));
            facts.push((texts.size, format!("{} KB", offer.size.div_ceil(super::KILOBYTE))));
        }
        facts.push((texts.can_do, permissions.to_string()));
        parts::facts(&facts)
    }

    fn warning(&self, wants: &Wants) -> Option<Element> {
        let told = [Permission::Automation, Permission::Floor, Permission::Ai, Permission::Plugins].into_iter().find(|danger| wants.permissions.contains(danger))?;
        let see = parts::link(&Click::Tab(Tab::Permissions), self.texts.accept);
        Some(parts::warning(self.texts.permission(told), see))
    }

    fn tabs(&self, open: Tab, permissions: usize, first: Option<Tab>) -> Element {
        let texts = self.texts;
        let head = |tab| match tab {
            Tab::Settings => TabHead { tab, label: texts.settings, count: None },
            Tab::About => TabHead { tab, label: texts.details, count: None },
            Tab::Permissions => TabHead { tab, label: texts.can_do, count: Some(permissions) },
            Tab::News => TabHead { tab, label: texts.news_tab, count: None },
        };
        let heads: Vec<TabHead> = first.into_iter().chain([Tab::About, Tab::Permissions, Tab::News]).map(head).collect();
        parts::tabs(&heads, open)
    }

    fn news(&self, about: &About, since: &Since) -> Vec<Element> {
        let news = self.changes(about, since);
        if news.is_empty() { vec![parts::text(self.texts.no_news)] } else { news }
    }

    fn about_page(&self, about: &About) -> Vec<Element> {
        let details = told(&about.details, self.language);
        let details = if details.trim().is_empty() { self.texts.no_details } else { details };
        [parts::text(details)].into_iter().chain(self.page_of_author(about)).collect()
    }

    fn offered(&self, offer: &Offer) -> Content {
        let about = &offer.about;
        let wants = offer.wants();
        let count = wants.permissions.len();
        let open = self.tab.filter(|tab| *tab != Tab::Settings).unwrap_or_default();
        let mut elements = vec![
            self.crumbs(about),
            self.hero(about, self.offer_note(offer), self.install_control(offer).into_iter().collect()),
            self.facts(about, Some(offer), count),
        ];
        elements.extend(self.pictures());
        elements.push(self.tabs(open, count, None));
        elements.extend(self.warning(&wants).filter(|_| open != Tab::Permissions));
        elements.extend(match open {
            Tab::Settings | Tab::About => self.about_page(about),
            Tab::Permissions => self.permissions(about, &wants, &Wants::default()),
            Tab::News => self.news(about, &Since::Only(&about.version)),
        });
        Content { elements, ..Content::default() }
    }

    fn own(&self, installed: &Installed, summary: &Summary, offer: Option<&Offer>) -> Content {
        let about = &summary.about;
        let wants = summary.wants();
        let count = wants.permissions.len();
        let open = self.tab.unwrap_or(Tab::Settings);
        let mut content = Content::default();
        if self.shelf.condition(installed) == Condition::On {
            content.on.push(Click::Switch(about.id.clone()).name());
        }
        let (note, mood) = self.note(installed);
        content.elements.extend([
            self.crumbs(about),
            self.hero(about, (&note, mood), self.controls(installed, summary)),
            self.facts(about, offer, count),
            self.tabs(open, count, Some(Tab::Settings)),
        ]);
        let news = self.shop.news(installed).zip(installed.version());
        match open {
            Tab::Settings => self.settings_page(&mut content, installed, summary),
            Tab::About => {
                content.elements.extend(self.pictures());
                content.elements.extend(self.about_page(about));
            }
            Tab::Permissions => {
                let new = self.shelf.decided(installed).map(|_| self.shelf.unaccepted(installed)).unwrap_or_default();
                content.elements.extend(self.permissions(about, &wants, &new));
            }
            Tab::News => content.elements.extend(match news {
                Some((news, had)) => self.news(&news.about, &Since::After(had)),
                None => self.news(about, &Since::Only(&about.version)),
            }),
        }
        content
    }

    fn settings_page(&self, content: &mut Content, installed: &Installed, summary: &Summary) {
        let (texts, about) = (self.texts, &summary.about);
        let id = about.id.as_str();
        let condition = self.shelf.condition(installed);
        let running = running_named(self.running, id).filter(|plugin| plugin.is_well());
        let rows = &mut content.elements;
        if matches!(condition, Condition::On | Condition::Off) && InBar::of(&summary.actions).is_some() {
            let click = Click::Bar(id.into());
            if self.shelf.in_bar(id, &summary.actions).is_some() {
                content.on.push(click.name());
            }
            rows.push(parts::row(Words::titled(texts.in_bar), vec![parts::switch(&click)]));
        }
        rows.extend(running.and_then(own_settings));
        rows.extend(self.guide(id, installed, summary));
        if wants_the_assistant(summary) {
            rows.extend(self.assistant(id, running));
        }
        if let Some(running) = running.filter(|_| self.shelf.is_for_developers()) {
            rows.extend(load(texts, running.load()));
            rows.extend(self.activity(about, Some(running)));
        }
        if !matches!(condition, Condition::Paused(_)) {
            rows.push(parts::section(texts.remove));
            rows.push(self.removal(id, installed));
        }
    }

    fn removal(&self, id: &str, installed: &Installed) -> Element {
        let texts = self.texts;
        if installed.is_folder() {
            return parts::row(Words::default().detail(texts.needs_folder), self.folder_button());
        }
        let saved = texts.saved.fill_param("size", &installed.saved.div_ceil(super::KILOBYTE as u64).to_string());
        let words = Words::default().detail(texts.remove_detail).note(if installed.saved > 0 { &saved } else { "" }, Mood::Calm);
        parts::row(words, vec![parts::button(&Click::Remove(id.into()), texts.remove, Push::Other)])
    }

    fn pictures(&self) -> Option<Element> {
        self.stage.as_ref().map(|stage| parts::gallery(stage, self.texts.enlarge, self.texts.picture_lost))
    }

    fn changes(&self, about: &About, since: &Since) -> Vec<Element> {
        let is_told = |version: &str| match since {
            Since::Only(only) => version == *only,
            Since::After(had) => version.parse::<Version>().is_ok_and(|version| version > *had),
        };
        let news = about.latest_news().into_iter().filter(|(version, _)| is_told(version));
        news.flat_map(|(version, texts)| {
            [parts::section(&self.texts.new_in.fill_param("version", version)), parts::text(told(texts, self.language))]
        })
        .collect()
    }

    fn permissions(&self, about: &About, wants: &Wants, new: &Wants) -> Vec<Element> {
        let mut asks = self.permission_asks(about, wants, new);
        let web = self.web_ask(about, wants, new, false);
        if asks.is_empty() && web.is_none() {
            asks.push(Ask { text: self.texts.can_do_nothing.into(), mood: Mood::Calm, lines: Vec::new(), said: Vec::new() });
        }
        let mut elements = Vec::new();
        if !asks.is_empty() {
            elements.extend([parts::section(self.texts.can_do), parts::asks(&asks)]);
        }
        if let Some(web) = web {
            elements.extend([parts::section(self.texts.internet), parts::asks(&[web])]);
        }
        elements
    }

    fn assistant(&self, id: &str, running: Option<&Running>) -> [Element; 2] {
        let texts = self.assistant.texts;
        let talks = running.map(Running::talks);
        let is_busy = talks.is_some_and(Talks::is_busy);
        let used = self.assistant.of(id, talks.and_then(Talks::last_model));
        let title = if is_busy { texts.thinking } else { &used };
        let spent = talks.map(Talks::spent).unwrap_or_default();
        let words = Words::titled(title).detail(&texts.spent(spent));
        let stop = is_busy.then(|| parts::button(&Click::StopAssistant(id.into()), texts.stop, Push::Other));
        let has_memories = !is_busy && talks.is_some_and(Talks::has_memories);
        let forget = has_memories.then(|| parts::button(&Click::ForgetTalks(id.into()), texts.forget, Push::Other));
        let choose = parts::button(&Click::ChooseModel(id.into()), texts.choose, Push::Other);
        [parts::section(texts.title), parts::row(words, stop.into_iter().chain(forget).chain([choose]).collect())]
    }

    fn activity(&self, about: &About, running: Option<&Running>) -> Option<Element> {
        let texts = self.texts;
        let activity = running.filter(|_| !about.hosts().is_empty())?.activity();
        let mut words = Words::titled(&texts.requests.fill_param("count", &activity.count().to_string()));
        if let Some((host, at)) = activity.last() {
            let when = ago(texts, self.now - at);
            words = words.note(&texts.last_request.fill_param("host", host).fill_param("when", &when), Mood::Calm);
        }
        if activity.hosts().len() > 1 {
            let each: Vec<String> = activity.hosts().iter().map(|(host, count)| format!("{host}: {count}")).collect();
            words = words.detail(&each.join(" · "));
        }
        if activity.refused() > 0 {
            words = words.note(&texts.refused_requests.fill_param("count", &activity.refused().to_string()), Mood::Worry);
        }
        Some(parts::row(words, Vec::new()))
    }

    fn page_of_author(&self, about: &About) -> Vec<Element> {
        let Some(page) = &about.page else { return Vec::new() };
        let words = Words::titled(&about.authors.join(", ")).detail(page.strip_prefix(SCHEME).unwrap_or(page));
        let visit = parts::button(&Click::Visit(about.id.clone()), self.texts.visit, Push::Other);
        vec![parts::section(self.texts.made_by), parts::row(words, vec![visit])]
    }
}

fn wants_the_assistant(summary: &Summary) -> bool {
    !platform::RUNS_IN_A_PAGE && summary.wants().permissions.contains(&Permission::Ai)
}

fn ago(texts: &Texts, seconds: f64) -> String {
    let minutes = (seconds.max(0.0) / 60.0).floor();
    match minutes {
        minutes if minutes < 1.0 => texts.just_now.to_owned(),
        minutes if minutes < 60.0 => texts.minutes_ago.fill_param("minutes", &minutes.to_string()),
        minutes => texts.hours_ago.fill_param("hours", &(minutes / 60.0).floor().to_string()),
    }
}

fn own_settings(plugin: &Running) -> Option<Element> {
    plugin.actions().iter().any(|action| action.places.contains(&Place::Settings)).then(parts::own_settings)
}

fn load(texts: &Texts, load: Option<Duration>) -> Vec<Element> {
    let Some(load) = load else { return Vec::new() };
    let (words, mood) = match load {
        load if load < LITTLE => (texts.load_none, Mood::Calm),
        load if load < MUCH => (texts.load_some, Mood::Calm),
        _ => (texts.load_much, Mood::Worry),
    };
    let detail = texts.load_detail.fill_param("ms", &format!("{:.2}", load.as_secs_f64() * 1000.0));
    vec![parts::section(texts.load), parts::row(Words::titled(words).note(&detail, mood), Vec::new())]
}
