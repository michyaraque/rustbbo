use ahash::AHashMap;
use proto::messages::{GroupSearchResult, GroupSection, GroupSummary, ListedGroup, SearchGroups};

pub const PAGE_SIZE: i32 = 20;
const CHUNK_SIZE: i32 = 100;
const PAGES_PER_CHUNK: i32 = CHUNK_SIZE / PAGE_SIZE;
const CHUNK_LIFETIME: f64 = 60.0;
const KEPT_CHUNKS: usize = 3;
const PREFETCH_DISTANCE: i32 = 1;
const UNKNOWN_TOTAL: i32 = -1;

#[derive(Debug)]
struct Chunk {
    entries: Vec<ListedGroup>,
    loaded_at: f64,
}

impl Chunk {
    fn is_stale(&self, now: f64) -> bool {
        now - self.loaded_at > CHUNK_LIFETIME
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub entries: Vec<ListedGroup>,
    pub index: i32,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    Ignored,
    Failed(i32),
    Stored(Option<Page>),
}

#[derive(Debug)]
pub struct GroupPages {
    search: Option<(GroupSection, String)>,
    page: i32,
    total: i32,
    last_request: i32,
    chunks: AHashMap<i32, Chunk>,
    requests: AHashMap<i32, i32>,
    outbox: Vec<SearchGroups>,
}

impl Default for GroupPages {
    fn default() -> Self {
        Self {
            search: None,
            page: 0,
            total: UNKNOWN_TOTAL,
            last_request: 0,
            chunks: AHashMap::new(),
            requests: AHashMap::new(),
            outbox: Vec::new(),
        }
    }
}

fn first_entry(page: i32) -> usize {
    usize::try_from((page % PAGES_PER_CHUNK) * PAGE_SIZE).unwrap_or(0)
}

impl GroupPages {
    pub fn take_requests(&mut self) -> Vec<SearchGroups> {
        std::mem::take(&mut self.outbox)
    }

    pub fn invalidate(&mut self) {
        self.chunks.clear();
        self.requests.clear();
        self.total = UNKNOWN_TOTAL;
    }

    pub fn request(&mut self, section: GroupSection, query: &str, page: i32, now: f64) -> Option<Page> {
        if self.search.as_ref().is_none_or(|(known, text)| *known != section || text != query) {
            self.invalidate();
            self.search = Some((section, query.to_owned()));
        }
        self.page = page.max(0);
        let chunk = self.current_chunk();
        let shown = self.shown();
        if self.needs(chunk, now) {
            self.fetch(chunk);
        }
        self.prefetch(now);
        shown
    }

    pub fn receive(&mut self, result: GroupSearchResult, now: f64) -> Received {
        let Some(chunk) = self.requests.remove(&result.request_id) else { return Received::Ignored };
        let answers = |(section, query): &(GroupSection, String)| {
            section.to_wire() == result.section && query.to_lowercase() == result.query.to_lowercase()
        };
        if !self.search.as_ref().is_some_and(answers) {
            return Received::Ignored;
        }
        if result.result_code != 0 {
            return if chunk == self.current_chunk() { Received::Failed(result.result_code) } else { Received::Ignored };
        }
        if result.page_size != CHUNK_SIZE {
            return Received::Ignored;
        }
        if self.total != result.total {
            self.chunks.clear();
        }
        self.total = result.total;
        self.chunks.insert(result.page_index, Chunk { entries: result.entries, loaded_at: now });
        self.page = self.page.min(((self.total + PAGE_SIZE - 1) / PAGE_SIZE - 1).max(0));
        let current = self.current_chunk();
        if result.page_index == current {
            return Received::Stored(self.shown());
        }
        if !self.chunks.contains_key(&current) {
            self.fetch(current);
        }
        Received::Stored(None)
    }

    pub fn settle(&mut self, now: f64) {
        self.evict();
        self.prefetch(now);
    }

    pub fn update(&mut self, group: &GroupSummary) {
        let start = first_entry(self.page);
        let Some(chunk) = self.chunks.get_mut(&self.current_chunk()) else { return };
        let shown = chunk.entries.iter_mut().skip(start).take(PAGE_SIZE as usize);
        if let Some(entry) = shown.into_iter().find(|entry| entry.group.group_id == group.group_id) {
            entry.group.clone_from(group);
        }
    }

    fn current_chunk(&self) -> i32 {
        self.page / PAGES_PER_CHUNK
    }

    fn needs(&self, chunk: i32, now: f64) -> bool {
        self.chunks.get(&chunk).is_none_or(|chunk| chunk.is_stale(now))
    }

    fn shown(&self) -> Option<Page> {
        let chunk = self.chunks.get(&self.current_chunk())?;
        let entries = chunk.entries.iter().skip(first_entry(self.page)).take(PAGE_SIZE as usize).cloned().collect();
        Some(Page { entries, index: self.page, total: self.total })
    }

    fn fetch(&mut self, chunk: i32) {
        let requested = self.requests.values().any(|&known| known == chunk);
        let past_the_end = self.total >= 0 && chunk > 0 && chunk * CHUNK_SIZE >= self.total;
        let Some((section, query)) = self.search.as_ref().filter(|_| !requested && !past_the_end) else { return };
        self.last_request += 1;
        self.requests.insert(self.last_request, chunk);
        self.outbox.push(SearchGroups {
            request_id: self.last_request,
            section: *section,
            page_index: chunk,
            page_size: CHUNK_SIZE,
            query: query.clone(),
        });
    }

    fn prefetch(&mut self, now: f64) {
        let next = self.current_chunk() + 1;
        let far = next * PAGES_PER_CHUNK - 1 - self.page > PREFETCH_DISTANCE;
        if !far && self.total >= 0 && next * CHUNK_SIZE < self.total && self.needs(next, now) {
            self.fetch(next);
        }
    }

    fn evict(&mut self) {
        if self.chunks.len() <= KEPT_CHUNKS {
            return;
        }
        let current = self.current_chunk();
        if let Some(farthest) = self.chunks.keys().copied().max_by_key(|chunk| (chunk - current).abs()) {
            self.chunks.remove(&farthest);
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::ListedGroupDetail;

    use super::*;

    fn groups(range: std::ops::Range<i32>) -> Vec<ListedGroup> {
        range
            .map(|id| ListedGroup { group: GroupSummary { group_id: id, ..GroupSummary::default() }, detail: ListedGroupDetail::Plain })
            .collect()
    }

    fn result(request: &SearchGroups, total: i32) -> GroupSearchResult {
        let start = request.page_index * CHUNK_SIZE;
        GroupSearchResult {
            request_id: request.request_id,
            result_code: 0,
            section: request.section.to_wire(),
            page_index: request.page_index,
            page_size: CHUNK_SIZE,
            query: request.query.clone(),
            total,
            entries: groups(start..total.min(start + CHUNK_SIZE)),
        }
    }

    fn only(pages: &mut GroupPages) -> SearchGroups {
        let mut requests = pages.take_requests();
        assert_eq!(requests.len(), 1, "{requests:?}");
        requests.remove(0)
    }

    fn first(page: &Page) -> i32 {
        page.entries[0].group.group_id
    }

    #[test]
    fn five_pages_are_served_from_one_chunk() {
        let mut pages = GroupPages::default();
        assert_eq!(pages.request(GroupSection::Trending, "", 0, 0.0), None);
        let request = only(&mut pages);
        assert_eq!((request.page_index, request.page_size), (0, CHUNK_SIZE));
        let Received::Stored(Some(page)) = pages.receive(result(&request, 250), 0.0) else { panic!("no page") };
        assert_eq!((page.entries.len(), first(&page), page.total), (20, 0, 250));
        pages.settle(0.0);
        assert!(pages.take_requests().is_empty());
        let page = pages.request(GroupSection::Trending, "", 2, 1.0).expect("cached page");
        assert_eq!((first(&page), page.index), (40, 2));
        assert!(pages.take_requests().is_empty());
        assert!(pages.request(GroupSection::Trending, "", 3, 1.0).is_some());
        assert_eq!(only(&mut pages).page_index, 1);
    }

    #[test]
    fn old_chunks_are_shown_while_they_are_renewed() {
        let mut pages = GroupPages::default();
        pages.request(GroupSection::New, "a", 0, 0.0);
        let request = only(&mut pages);
        pages.receive(result(&request, 30), 0.0);
        assert!(pages.request(GroupSection::New, "a", 1, CHUNK_LIFETIME + 1.0).is_some());
        assert_eq!(only(&mut pages).page_index, 0);
    }

    #[test]
    fn answers_to_abandoned_searches_are_ignored() {
        let mut pages = GroupPages::default();
        pages.request(GroupSection::New, "a", 0, 0.0);
        let old = only(&mut pages);
        assert_eq!(pages.request(GroupSection::New, "b", 0, 0.0), None);
        let new = only(&mut pages);
        assert_eq!(pages.receive(result(&old, 30), 0.0), Received::Ignored);
        let failed = GroupSearchResult { result_code: 8, ..result(&new, 0) };
        assert_eq!(pages.receive(failed, 0.0), Received::Failed(8));
    }

    #[test]
    fn a_shorter_list_moves_back_to_its_last_page() {
        let mut pages = GroupPages::default();
        pages.request(GroupSection::All, "", 4, 0.0);
        let request = only(&mut pages);
        let Received::Stored(Some(page)) = pages.receive(result(&request, 25), 0.0) else { panic!("no page") };
        assert_eq!((page.index, page.entries.len()), (1, 5));
    }

    #[test]
    fn changed_groups_keep_their_new_data_in_the_cache() {
        let mut pages = GroupPages::default();
        pages.request(GroupSection::All, "", 0, 0.0);
        let request = only(&mut pages);
        pages.receive(result(&request, 25), 0.0);
        pages.update(&GroupSummary { group_id: 3, members: 9, ..GroupSummary::default() });
        let page = pages.request(GroupSection::All, "", 0, 1.0).expect("cached page");
        assert_eq!(page.entries[3].group.members, 9);
    }
}
