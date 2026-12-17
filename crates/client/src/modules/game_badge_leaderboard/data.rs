use ahash::{AHashMap, AHashSet};
use proto::messages::{BadgeLeaderboardEntry as Entry, BadgeLeaderboardKind as Kind, BadgeLeaderboardResult, GetBadgeLeaderboard};

use super::rules::PAGE_SIZE;

const CHUNK_SIZE: i32 = 50;
const PAGES_PER_CHUNK: i32 = CHUNK_SIZE / PAGE_SIZE;
const REFRESH_INTERVAL: f64 = 60.0;
const PREFETCH_DISTANCE: i32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub kind: Kind,
    pub rarity: i32,
    pub page: i32,
    pub total_entries: i32,
    pub entries: Vec<Entry>,
    pub own: Option<Entry>,
}

struct Chunk {
    total_entries: i32,
    entries: Vec<Entry>,
    own: Option<Entry>,
    synced_at: f64,
}

struct Context {
    kind: Kind,
    rarity: i32,
    total_entries: i32,
    own: Option<Entry>,
    chunks: AHashMap<i32, Chunk>,
    in_flight: AHashSet<i32>,
}

impl Context {
    fn new(kind: Kind, rarity: i32) -> Self {
        Self { kind, rarity, total_entries: -1, own: None, chunks: AHashMap::new(), in_flight: AHashSet::new() }
    }

    fn can_exist(&self, chunk: i32) -> bool {
        chunk >= 0 && (self.total_entries < 0 || chunk * CHUNK_SIZE < self.total_entries)
    }

    fn sync(&mut self, chunk: i32, out: &mut Vec<GetBadgeLeaderboard>) {
        if !self.can_exist(chunk) || !self.in_flight.insert(chunk) {
            return;
        }
        out.push(GetBadgeLeaderboard { kind: self.kind, rarity: self.rarity, chunk, size: CHUNK_SIZE });
    }

    fn resolve(&self, page: i32, now: f64) -> Option<Resolved> {
        let index = chunk_of(page);
        let chunk = self.chunks.get(&index)?;
        let start = ((page % PAGES_PER_CHUNK) * PAGE_SIZE) as usize;
        let entries = chunk.entries.iter().skip(start).take(PAGE_SIZE as usize).cloned().collect();
        let own = chunk.own.clone().or_else(|| self.own.clone());
        Some(Resolved {
            data: Page { kind: self.kind, rarity: self.rarity, page, total_entries: chunk.total_entries, entries, own },
            chunk: index,
            synced_at: chunk.synced_at,
            stale: now - chunk.synced_at > REFRESH_INTERVAL,
        })
    }

    fn prefetch(&mut self, page: i32, now: f64, out: &mut Vec<GetBadgeLeaderboard>) {
        let index = chunk_of(page);
        if (index + 1) * PAGES_PER_CHUNK - 1 - page > PREFETCH_DISTANCE {
            return;
        }
        let next = index + 1;
        if !self.can_exist(next) {
            return;
        }
        if self.chunks.get(&next).is_none_or(|c| now - c.synced_at > REFRESH_INTERVAL) {
            self.sync(next, out);
        }
    }
}

struct Resolved {
    data: Page,
    chunk: i32,
    synced_at: f64,
    stale: bool,
}

fn chunk_of(page: i32) -> i32 {
    page / PAGES_PER_CHUNK
}

#[derive(Default)]
pub struct DataServer {
    contexts: AHashMap<(Kind, i32), Context>,
    active: Option<(Kind, i32)>,
    page: i32,
    request: u64,
    delivered: Option<(u64, f64)>,
}

impl DataServer {
    fn context(&mut self, kind: Kind, rarity: i32) -> &mut Context {
        self.contexts.entry((kind, rarity)).or_insert_with(|| Context::new(kind, rarity))
    }

    fn deliver(&mut self, resolved: Resolved) -> Option<Page> {
        let key = (resolved.data.kind, resolved.data.rarity);
        if resolved.data.page != self.page || self.active != Some(key) || self.delivered == Some((self.request, resolved.synced_at)) {
            return None;
        }
        self.delivered = Some((self.request, resolved.synced_at));
        Some(resolved.data)
    }

    pub fn request(&mut self, kind: Kind, rarity: i32, page: i32, now: f64, out: &mut Vec<GetBadgeLeaderboard>) -> Option<Page> {
        let page = page.max(0);
        self.active = Some((kind, rarity));
        self.page = page;
        self.request += 1;
        self.delivered = None;
        let context = self.context(kind, rarity);
        let delivery = match context.resolve(page, now) {
            Some(resolved) => {
                if resolved.stale {
                    context.sync(resolved.chunk, out);
                }
                Some(resolved)
            }
            None if context.can_exist(chunk_of(page)) => {
                context.sync(chunk_of(page), out);
                None
            }
            None => Some(Resolved {
                data: Page { kind, rarity, page, total_entries: context.total_entries, entries: Vec::new(), own: context.own.clone() },
                chunk: chunk_of(page),
                synced_at: -1.0,
                stale: false,
            }),
        };
        let page_data = delivery.and_then(|d| self.deliver(d));
        self.context(kind, rarity).prefetch(page, now, out);
        page_data
    }

    pub fn on_result(&mut self, result: BadgeLeaderboardResult, now: f64, out: &mut Vec<GetBadgeLeaderboard>) -> Option<Page> {
        if result.size != CHUNK_SIZE {
            return None;
        }
        let key = (result.kind, result.rarity);
        let context = self.context(result.kind, result.rarity);
        context.chunks.insert(
            result.page,
            Chunk { total_entries: result.total_entries, entries: result.entries, own: result.own_entry.clone(), synced_at: now },
        );
        context.in_flight.remove(&result.page);
        context.total_entries = result.total_entries;
        context.own = result.own_entry;
        if self.active != Some(key) {
            return None;
        }
        let page = self.page;
        let resolved = self.context(key.0, key.1).resolve(page, now);
        let delivered = resolved.and_then(|r| self.deliver(r));
        self.context(key.0, key.1).prefetch(page, now, out);
        delivered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(rank: i32) -> Entry {
        Entry { user_id: rank, user_name: format!("Duna{rank}"), figure: String::new(), rank, score: 500 - rank }
    }

    fn chunk(index: i32, total: i32) -> BadgeLeaderboardResult {
        let first = index * CHUNK_SIZE + 1;
        let last = (first + CHUNK_SIZE - 1).min(total);
        BadgeLeaderboardResult {
            kind: Kind::TotalBadges,
            rarity: -1,
            page: index,
            size: CHUNK_SIZE,
            total_entries: total,
            entries: (first..=last).map(entry).collect(),
            own_entry: Some(entry(77)),
        }
    }

    #[test]
    fn a_missing_chunk_is_requested_once_and_delivered_on_arrival() {
        let mut server = DataServer::default();
        let mut out = Vec::new();
        assert_eq!(server.request(Kind::TotalBadges, -1, 1, 0.0, &mut out), None);
        assert_eq!(out, vec![GetBadgeLeaderboard { kind: Kind::TotalBadges, rarity: -1, chunk: 0, size: 50 }]);
        out.clear();
        assert_eq!(server.request(Kind::TotalBadges, -1, 1, 0.5, &mut out), None);
        assert!(out.is_empty());
        let page = server.on_result(chunk(0, 120), 1.0, &mut out).unwrap();
        assert_eq!((page.page, page.total_entries, page.entries.len()), (1, 120, 10));
        assert_eq!(page.entries[0].rank, 11);
        assert_eq!(page.own.map(|o| o.rank), Some(77));
        assert!(out.is_empty());
    }

    #[test]
    fn the_last_pages_of_a_chunk_prefetch_the_next_one() {
        let mut server = DataServer::default();
        let mut out = Vec::new();
        server.request(Kind::TotalBadges, -1, 0, 0.0, &mut out);
        server.on_result(chunk(0, 120), 0.0, &mut out);
        out.clear();
        let page = server.request(Kind::TotalBadges, -1, 3, 1.0, &mut out).unwrap();
        assert_eq!(page.entries[0].rank, 31);
        assert_eq!(out.iter().map(|r| r.chunk).collect::<Vec<_>>(), vec![1]);
    }

    #[test]
    fn pages_past_the_total_deliver_empty_without_a_request() {
        let mut server = DataServer::default();
        let mut out = Vec::new();
        server.request(Kind::TotalBadges, -1, 0, 0.0, &mut out);
        server.on_result(chunk(0, 30), 0.0, &mut out);
        out.clear();
        let page = server.request(Kind::TotalBadges, -1, 6, 1.0, &mut out).unwrap();
        assert!(page.entries.is_empty() && out.is_empty());
        assert_eq!(page.total_entries, 30);
    }

    #[test]
    fn stale_chunks_are_shown_and_refreshed() {
        let mut server = DataServer::default();
        let mut out = Vec::new();
        server.request(Kind::TotalBadges, -1, 0, 0.0, &mut out);
        server.on_result(chunk(0, 30), 0.0, &mut out);
        out.clear();
        assert!(server.request(Kind::TotalBadges, -1, 0, 61.0, &mut out).is_some());
        assert_eq!(out.len(), 1);
        assert!(server.on_result(chunk(0, 30), 62.0, &mut out).is_some());
    }

    #[test]
    fn results_for_other_lists_or_sizes_are_not_delivered() {
        let mut server = DataServer::default();
        let mut out = Vec::new();
        server.request(Kind::AchievementLevel, -1, 0, 0.0, &mut out);
        assert_eq!(server.on_result(chunk(0, 30), 0.0, &mut out), None);
        let mut odd = chunk(0, 30);
        odd.kind = Kind::AchievementLevel;
        odd.size = 10;
        assert_eq!(server.on_result(odd, 0.0, &mut out), None);
    }
}
