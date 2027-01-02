use plugins::api::{PluginOffer, PluginSearch, PluginsHost};

use super::Desk;
use crate::search::fuzzy::{self, Query};

const MOST_OFFERS: usize = 20;

pub(super) fn search(offers: &[PluginOffer], words: &str) -> Vec<PluginOffer> {
    if words.trim().is_empty() {
        return offers.iter().take(MOST_OFFERS).cloned().collect();
    }
    let mut query = Query::new(words);
    let mut found: Vec<(fuzzy::Match, &PluginOffer)> = offers
        .iter()
        .filter_map(|offer| {
            let authors = offer.authors.join(" ");
            let rank = query.find_in([offer.name.as_str(), offer.id.as_str()], [offer.description.as_str(), &authors])?;
            Some((rank, offer))
        })
        .collect();
    fuzzy::keep_best(&mut found);
    found.sort_by_cached_key(|(rank, offer)| (*rank, offer.name.to_lowercase(), offer.id.clone()));
    found.into_iter().take(MOST_OFFERS).map(|(_, offer)| offer.clone()).collect()
}

impl PluginsHost for Desk<'_, '_> {
    fn search(&mut self, words: &str) -> PluginSearch {
        let shop = &self.ctx.state.plugin_shop;
        if !shop.ready {
            return PluginSearch::default();
        }
        PluginSearch { ready: true, offers: search(&shop.offers, words) }
    }

    fn installed(&mut self) -> Vec<PluginOffer> {
        let shop = &self.ctx.state.plugin_shop;
        if !shop.ready {
            return Vec::new();
        }
        let mut offers: Vec<PluginOffer> = shop.offers.iter().filter(|offer| offer.installed).cloned().collect();
        offers.sort_by_cached_key(|offer| (offer.name.to_lowercase(), offer.id.clone()));
        offers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(id: &str, name: &str, description: &str, authors: &[&str]) -> PluginOffer {
        PluginOffer {
            id: id.to_owned(),
            name: name.to_owned(),
            description: description.to_owned(),
            authors: authors.iter().map(|author| (*author).to_owned()).collect(),
            version: "1.0.0".to_owned(),
            category: None,
            installed: false,
        }
    }

    #[test]
    fn it_searches_names_descriptions_and_authors_and_keeps_the_best() {
        let offers = [
            offer("night-light", "Night light", "Turns the room dark when it is late", &["Pip"]),
            offer("wired-box", "Wired box", "Shows what the wired of the room does", &["Ada"]),
        ];
        let names = |words: &str| search(&offers, words).into_iter().map(|offer| offer.id).collect::<Vec<_>>();
        assert_eq!(names("dark"), ["night-light"]);
        assert_eq!(names("Pip"), ["night-light"]);
        assert_eq!(names("wired"), ["wired-box"]);
        assert_eq!(names("zzzz"), Vec::<String>::new());
        assert_eq!(names(""), ["night-light", "wired-box"]);
    }
}
