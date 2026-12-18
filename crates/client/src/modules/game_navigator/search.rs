use proto::messages::SearchResults;

const EXPIRATION: f64 = 4.0;

pub fn key(code: &str, filter: &str) -> String {
    format!("{code}/{filter}")
}

#[derive(Default)]
pub struct SearchCache {
    entries: Vec<(String, SearchResults, f64)>,
}

impl SearchCache {
    pub fn put(&mut self, key: String, results: SearchResults, now: f64) {
        self.entries.retain(|(_, _, expires)| now < *expires);
        self.entries.retain(|(k, _, _)| *k != key);
        self.entries.push((key, results, now + EXPIRATION));
    }

    pub fn get(&mut self, key: &str, now: f64) -> Option<SearchResults> {
        let index = self.entries.iter().position(|(k, _, _)| k == key)?;
        if now >= self.entries[index].2 {
            self.entries.swap_remove(index);
            return None;
        }
        Some(self.entries[index].1.clone())
    }

    pub fn remove(&mut self, key: &str) {
        self.entries.retain(|(k, _, _)| k != key);
    }
}

#[derive(Default)]
pub struct SearchHistory {
    entries: Vec<(String, String)>,
    offset: usize,
}

impl SearchHistory {
    pub fn push(&mut self, code: &str, filter: &str) {
        self.entries.truncate(if self.entries.is_empty() { 0 } else { self.offset + 1 });
        self.entries.push((code.to_string(), filter.to_string()));
        self.offset = self.entries.len() - 1;
    }

    pub fn back(&mut self) -> Option<(String, String)> {
        if self.offset == 0 || self.entries.is_empty() {
            return None;
        }
        self.offset -= 1;
        self.entries.get(self.offset).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn results(code: &str) -> SearchResults {
        SearchResults { code: code.into(), filter: String::new(), blocks: Vec::new() }
    }

    #[test]
    fn cached_results_expire_after_four_seconds() {
        let mut cache = SearchCache::default();
        cache.put(key("hotel_view", ""), results("hotel_view"), 10.0);
        assert!(cache.get("hotel_view/", 13.9).is_some());
        assert!(cache.get("hotel_view/", 14.0).is_none());
        assert!(cache.get("hotel_view/", 10.0).is_none());
        cache.put(key("a", ""), results("a"), 0.0);
        cache.remove("a/");
        assert!(cache.get("a/", 0.0).is_none());
    }

    #[test]
    fn history_goes_back_and_forgets_the_forward_branch() {
        let mut history = SearchHistory::default();
        assert_eq!(history.back(), None);
        history.push("official_view", "");
        history.push("hotel_view", "");
        history.push("myworld_view", "");
        assert_eq!(history.back(), Some(("hotel_view".into(), String::new())));
        history.push("roomads_view", "");
        assert_eq!(history.back(), Some(("hotel_view".into(), String::new())));
        assert_eq!(history.back(), Some(("official_view".into(), String::new())));
        assert_eq!(history.back(), None);
    }
}
