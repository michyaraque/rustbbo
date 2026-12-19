pub const SERVER_CHUNK_SIZE: i32 = 50;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paging {
    entries_per_page: i32,
    client_page: i32,
    last_move: i32,
    total_known: bool,
    total_count: i32,
    subscribed: Vec<i32>,
}

impl Paging {
    pub fn new(entries_per_page: i32) -> Self {
        Self { entries_per_page, ..Self::default() }
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.entries_per_page);
    }

    pub fn move_to(&mut self, page: i32) -> bool {
        if !self.total_known || page < 0 || page >= self.page_count() || page == self.client_page {
            return false;
        }
        self.last_move = if page > self.client_page { 1 } else { -1 };
        self.client_page = page;
        true
    }

    pub fn apply_exact_total(&mut self, total: i32) -> bool {
        self.total_known = true;
        self.total_count = total.max(0);
        let last = self.page_count() - 1;
        if self.client_page <= last {
            return false;
        }
        self.client_page = last;
        self.last_move = -1;
        true
    }

    pub fn desired_chunks(&self) -> Vec<i32> {
        let current = self.current_chunk();
        let mut chunks = vec![current];
        if self.last_chunk() != current {
            chunks.push(self.last_chunk());
            return chunks;
        }
        if !self.total_known {
            return chunks;
        }
        let first = self.first_row();
        let mut neighbour = -1;
        if self.last_move > 0 && first + 3 * self.entries_per_page > (current + 1) * SERVER_CHUNK_SIZE && current < self.chunk_count() - 1 {
            neighbour = current + 1;
        } else if self.last_move < 0 && first - 2 * self.entries_per_page < current * SERVER_CHUNK_SIZE && current > 0 {
            neighbour = current - 1;
        }
        if neighbour < 0 {
            neighbour = self
                .subscribed
                .iter()
                .copied()
                .find(|&c| c != current && (c - current).abs() == 1 && c >= 0 && c < self.chunk_count())
                .unwrap_or(-1);
        }
        if neighbour >= 0 {
            chunks.push(neighbour);
            chunks.sort_unstable();
        }
        chunks
    }

    pub fn replace_subscribed(&mut self, mut chunks: Vec<i32>) {
        chunks.sort_unstable();
        self.subscribed = chunks;
    }

    pub fn subscribed(&self) -> &[i32] {
        &self.subscribed
    }

    pub fn entries_per_page(&self) -> i32 {
        self.entries_per_page
    }

    pub fn set_entries_per_page(&mut self, entries: i32) {
        if self.entries_per_page != entries {
            self.entries_per_page = entries;
            self.client_page = 0;
            self.last_move = 0;
        }
    }

    pub fn client_page(&self) -> i32 {
        self.client_page
    }

    pub fn first_row(&self) -> i32 {
        self.client_page * self.entries_per_page
    }

    pub fn current_chunk(&self) -> i32 {
        self.first_row().div_euclid(SERVER_CHUNK_SIZE)
    }

    pub fn last_chunk(&self) -> i32 {
        let end = (self.first_row() + self.entries_per_page).min(self.total_count);
        self.first_row().max(end - 1).div_euclid(SERVER_CHUNK_SIZE)
    }

    pub fn total_known(&self) -> bool {
        self.total_known
    }

    pub fn total_count(&self) -> i32 {
        self.total_count
    }

    pub fn page_count(&self) -> i32 {
        if self.total_known && self.total_count > 0 && self.entries_per_page > 0 {
            (self.total_count + self.entries_per_page - 1) / self.entries_per_page
        } else {
            1
        }
    }

    pub fn chunk_count(&self) -> i32 {
        if self.total_known && self.total_count > 0 { (self.total_count + SERVER_CHUNK_SIZE - 1) / SERVER_CHUNK_SIZE } else { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_page_asks_for_the_first_chunk_only() {
        let paging = Paging::new(10);
        assert_eq!(paging.desired_chunks(), vec![0]);
        assert_eq!(paging.page_count(), 1);
    }

    #[test]
    fn moving_forward_near_a_chunk_edge_prefetches_the_next_chunk() {
        let mut paging = Paging::new(10);
        assert!(!paging.move_to(1));
        paging.apply_exact_total(120);
        assert_eq!((paging.page_count(), paging.chunk_count()), (12, 3));
        assert!(paging.move_to(1) && paging.move_to(2) && paging.move_to(3));
        assert_eq!(paging.desired_chunks(), vec![0, 1]);
        paging.replace_subscribed(vec![1, 0]);
        assert_eq!(paging.subscribed(), &[0, 1]);
        assert!(paging.move_to(2));
        assert_eq!(paging.desired_chunks(), vec![0, 1]);
    }

    #[test]
    fn a_page_across_two_chunks_needs_both() {
        let mut paging = Paging::new(15);
        paging.apply_exact_total(100);
        assert!(paging.move_to(3));
        assert_eq!((paging.first_row(), paging.current_chunk(), paging.last_chunk()), (45, 0, 1));
        assert_eq!(paging.desired_chunks(), vec![0, 1]);
    }

    #[test]
    fn a_smaller_total_pulls_the_page_back() {
        let mut paging = Paging::new(10);
        paging.apply_exact_total(60);
        assert!(paging.move_to(5));
        assert!(paging.apply_exact_total(25));
        assert_eq!(paging.client_page(), 2);
        assert!(!paging.apply_exact_total(0) || paging.client_page() == 0);
        assert_eq!(paging.page_count(), 1);
    }
}
