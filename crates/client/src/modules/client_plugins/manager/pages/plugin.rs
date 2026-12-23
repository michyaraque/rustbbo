use std::time::Duration;

use markup::html::Element;
use platform::update::Version;
use plugin_host::{About, told};
use plugins::actions::Place;
use plugins::hosts::SCHEME;

use super::super::click::Click;
use super::super::parts::{self, Ask, Mood, Push, Words};
use super::super::record::Wants;
use super::super::shelf::{Condition, Installed};
use super::super::shop::Offer;
use super::super::summary::Summary;
use super::super::texts::Texts;
use super::{Content, Sight};
use crate::content::localization::Params;
use crate::modules::client_plugins::roster::running_named;
use crate::modules::client_plugins::running::Running;

const LITTLE: Duration = Duration::from_micros(150);
const MUCH: Duration = Duration::from_micros(1500);
const KILOBYTE: u64 = 1024;

/// Which versions the player is told about.
enum Since<'a> {
    /// Only the one that is shown.
    Only(&'a str),
    /// Every one after the one the player has.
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

    fn offered(&self, offer: &Offer) -> Content {
        let about = &offer.about;
        let (note, mood) = self.offer_note(offer);
        let words = Words::titled(told(&about.description, self.language))
            .note(&self.version_line(&about.version, Some(offer)), Mood::Calm)
            .note(note, mood);
        let mut elements = vec![parts::row(words, self.install_control(offer).into_iter().collect())];
        elements.extend(self.pictures());
        elements.extend(self.details(about));
        elements.extend(self.changes(about, &Since::Only(&about.version)));
        elements.extend(self.permissions(about, &offer.wants(), &Wants::default()));
        elements.extend(self.page_of_author(about));
        Content { elements, ..Content::default() }
    }

    fn own(&self, installed: &Installed, summary: &Summary, offer: Option<&Offer>) -> Content {
        let texts = self.texts;
        let about = &summary.about;
        let id = about.id.as_str();
        let mut content = Content::default();
        if self.shelf.condition(installed) == Condition::On {
            content.on.push(Click::Switch(id.into()).name());
        }
        let (mut note, mut mood) = self.note(installed);
        if note.is_empty() {
            (note, mood) = (texts.is_installed.into(), Mood::News);
        }
        let words = Words::titled(told(&about.description, self.language))
            .note(&self.version_line(&about.version, offer), Mood::Calm)
            .note(&note, mood);
        let rows = &mut content.elements;
        rows.push(parts::row(words, self.controls(installed, summary)));
        if let Some((news, had)) = self.shop.news(installed).zip(installed.version()) {
            rows.extend(self.changes(&news.about, &Since::After(had)));
        }
        rows.extend(self.guide(id, installed, summary));
        let running = running_named(self.running, id).filter(|plugin| plugin.is_well());
        if let Some(running) = running {
            rows.extend(own_settings(running, texts));
        }
        rows.extend(self.details(about));
        rows.extend(self.pictures());
        if self.shop.news(installed).is_none() {
            rows.extend(self.changes(about, &Since::Only(&about.version)));
        }
        if let Some(running) = running.filter(|_| self.shelf.is_for_developers()) {
            rows.extend(load(texts, running.load()));
        }
        let new = self.shelf.decided(installed).map(|_| self.shelf.unaccepted(installed)).unwrap_or_default();
        rows.extend(self.permissions(about, &summary.wants(), &new));
        rows.extend(self.page_of_author(about));
        if !matches!(self.shelf.condition(installed), Condition::Paused(_)) {
            rows.push(parts::section(texts.remove));
            rows.push(self.removal(id, installed));
        }
        content
    }

    fn removal(&self, id: &str, installed: &Installed) -> Element {
        let texts = self.texts;
        if installed.is_folder() {
            return parts::row(Words::default().detail(texts.needs_folder), self.folder_button());
        }
        let saved = texts.saved.fill_param("size", &installed.saved.div_ceil(KILOBYTE).to_string());
        let words = Words::default().detail(texts.remove_detail).note(if installed.saved > 0 { &saved } else { "" }, Mood::Calm);
        parts::row(words, vec![parts::button(&Click::Remove(id.into()), texts.remove, Push::Other)])
    }

    fn pictures(&self) -> Option<Element> {
        self.stage.as_ref().map(|stage| parts::gallery(stage, self.texts.enlarge, self.texts.picture_lost))
    }

    fn details(&self, about: &About) -> Vec<Element> {
        let details = told(&about.details, self.language);
        if details.trim().is_empty() { Vec::new() } else { vec![parts::section(self.texts.details), parts::text(details)] }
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
        let mut asks = self.asks(about, wants, new);
        if asks.is_empty() {
            asks.push(Ask { text: self.texts.can_do_nothing.into(), mood: Mood::Calm, why: None });
        }
        vec![parts::section(self.texts.can_do), parts::asks(&asks)]
    }

    /// Where its author wants to take the player. The whole address is asked about before it is opened.
    fn page_of_author(&self, about: &About) -> Vec<Element> {
        let Some(page) = &about.page else { return Vec::new() };
        let words = Words::titled(&about.authors.join(", ")).detail(page.strip_prefix(SCHEME).unwrap_or(page));
        let visit = parts::button(&Click::Visit(about.id.clone()), self.texts.visit, Push::Other);
        vec![parts::section(self.texts.made_by), parts::row(words, vec![visit])]
    }
}

/// Leaves room for the settings of a plugin inside its page: it draws them itself.
fn own_settings(plugin: &Running, texts: &Texts) -> Vec<Element> {
    if !plugin.actions().iter().any(|action| action.places.contains(&Place::Settings)) {
        return Vec::new();
    }
    vec![parts::section(texts.settings), parts::own_settings()]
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
