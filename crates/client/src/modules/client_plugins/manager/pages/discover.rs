use std::cmp::Reverse;

use markup::html::Element;
use plugin_host::{Category, told};

use super::super::click::Click;
use super::super::parts::{self, Push};
use super::super::shop::{Fit, List, Offer, Problem};
use super::{Content, Sight, problem};
use crate::content::localization::Params;
use crate::search::fuzzy::{self, Query};

/// The categories that have some plugin, in their order. One alone is not a choice.
pub fn categories(offers: &[Offer]) -> Vec<Category> {
    let is_used = |category: &Category| offers.iter().any(|offer| offer.about.category == Some(*category));
    let used: Vec<Category> = Category::ALL.into_iter().filter(is_used).collect();
    if used.len() > 1 { used } else { Vec::new() }
}

impl Sight<'_> {
    pub(super) fn discover(&self) -> Content {
        let texts = self.texts;
        let again = || vec![parts::button(&Click::LookAgain, texts.try_again, Push::Main)];
        let empty =
            |title: &str, detail: &str, buttons| Content { elements: vec![parts::empty(title, detail, buttons)], ..Content::default() };
        let listing = match self.shop.list() {
            List::Closed => return empty(texts.closed, self.closed_detail(), self.folder_button()),
            List::Unknown | List::Looking => return empty(texts.looking, "", Vec::new()),
            List::Failed(Problem::NotOpen) => return empty(texts.closed, self.closed_detail(), [again(), self.folder_button()].concat()),
            List::Failed(why) => return empty(texts.not_loaded, problem(texts, *why), again()),
            List::Ready(listing) => listing,
        };
        if listing.offers.is_empty() {
            return empty(texts.empty_list, texts.closed_detail, again());
        }
        let categories = categories(&listing.offers);
        let mut names: Vec<&str> = categories.iter().map(|&category| texts.category(category)).collect();
        if !names.is_empty() {
            names.insert(0, texts.all_categories);
        }
        let chosen = self.category.and_then(|category| categories.iter().position(|other| *other == category));
        let category = chosen.map(|at| categories[at]);
        let mut elements = vec![parts::search(texts.search, &names)];
        let found = self.found(&listing.offers, category);
        if found.is_empty() {
            let detail = if category.is_some() { texts.nothing_here } else { texts.nothing_found_detail };
            elements.push(parts::empty(&texts.nothing_found.fill_param("words", self.search.trim()), detail, Vec::new()));
        }
        elements.extend(found.into_iter().map(|offer| self.offer(offer)));
        Content { elements, category: chosen.map_or(0, |at| at + 1), ..Content::default() }
    }

    fn closed_detail(&self) -> &'static str {
        if self.shelf.is_for_developers() { self.texts.closed_folder } else { self.texts.closed_detail }
    }

    /// What is looked for, the best answer first. Between equals, what this client can run and then what was published last.
    fn found<'o>(&self, offers: &'o [Offer], category: Option<Category>) -> Vec<&'o Offer> {
        let mut query = Query::new(self.search);
        let own = offers.iter().filter(|offer| category.is_none() || offer.about.category == category);
        let mut found: Vec<_> = own.filter_map(|offer| self.matching(&mut query, offer)).collect();
        fuzzy::keep_best(&mut found);
        found.sort_by_cached_key(|(rank, offer)| {
            let name = offer.about.name_in(self.language).to_lowercase();
            (*rank, offer.fit == Fit::NeedsAnotherClient, Reverse(offer.published), name)
        });
        found.into_iter().map(|(_, offer)| offer).collect()
    }

    fn matching<'o>(&self, query: &mut Query, offer: &'o Offer) -> Option<(fuzzy::Match, &'o Offer)> {
        let about = &offer.about;
        let (name, description) = (about.name_in(self.language), told(&about.description, self.language));
        let together = [name, &about.id, &about.authors.join(" "), description].join(" ");
        query.find_in([name, &about.id], [description, &together]).map(|rank| (rank, offer))
    }

    fn offer(&self, offer: &Offer) -> Element {
        let id = &offer.about.id;
        let (note, mood) = self.offer_note(offer);
        let words = self.introduction(&offer.about).note(note, mood);
        parts::card(&Click::Card(id.clone()), self.icons.of(id), words, self.install_control(offer).into_iter().collect())
    }
}
