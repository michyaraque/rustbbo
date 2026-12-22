use framework::Bus;
use proto::messages::games::{
    GetFriendsScores, GetTotalGroupScores, GetTotalScores, GetWeeklyFriendsScores, GetWeeklyGroupScores, GetWeeklyScores, GroupScoreList,
    SNOW_WAR_GAME_TYPE, ScoreEntry, ScoreList, ScoreWeek,
};

use super::post;
use crate::host::Client;

const DOWNWARDS: i32 = 0;
const UPWARDS: i32 = 1;
const FROM_OWN_RANK: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    Friends,
    Everyone,
    Groups,
    WeeklyFriends,
    WeeklyEveryone,
    WeeklyGroups,
}

impl Board {
    const ALL: [Self; 6] = [Self::Friends, Self::Everyone, Self::Groups, Self::WeeklyFriends, Self::WeeklyEveryone, Self::WeeklyGroups];

    fn pins_own_entry(self) -> bool {
        !matches!(self, Self::Friends | Self::WeeklyFriends)
    }

    fn starts_at_top(self) -> bool {
        matches!(self, Self::Everyone | Self::WeeklyEveryone)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Sizes {
    pub view: i32,
    pub window: i32,
}

#[derive(Debug, Clone)]
pub struct ScoreTable {
    board: Board,
    entries: Option<Vec<ScoreEntry>>,
    own_entry: Option<ScoreEntry>,
    own_user: i32,
    pub favourite_group: i32,
    index: i32,
    total: i32,
    sizes: Sizes,
    awaits_reply: bool,
    pub week: Option<ScoreWeek>,
    week_offset: i32,
    maximum_week_offset: i32,
}

impl ScoreTable {
    fn new(board: Board, own_user: i32, sizes: Sizes) -> Self {
        let view = sizes.view - i32::from(board.pins_own_entry());
        Self {
            board,
            entries: None,
            own_entry: None,
            own_user,
            favourite_group: -1,
            index: -1,
            total: -1,
            sizes: Sizes { view, ..sizes },
            awaits_reply: true,
            week: None,
            week_offset: 0,
            maximum_week_offset: 0,
        }
    }

    fn list(&self) -> &[ScoreEntry] {
        self.entries.as_deref().unwrap_or_default()
    }

    pub fn visible_entries(&self) -> impl Iterator<Item = &ScoreEntry> {
        let shown = (self.index..self.index + self.sizes.view).filter_map(|index| self.list().get(usize::try_from(index).ok()?));
        shown.chain(self.own_entry.as_ref())
    }

    pub fn can_scroll_up(&self) -> bool {
        !self.awaits_reply && self.list().first().is_some_and(|first| first.rank != 1 || self.index > 0)
    }

    pub fn can_scroll_down(&self) -> bool {
        let is_more_below = self.index + self.sizes.view < self.list().len() as i32;
        !self.awaits_reply && self.list().last().is_some_and(|last| last.rank < self.total || is_more_below)
    }

    pub fn has_newer_week(&self) -> bool {
        self.week_offset > 0
    }

    pub fn has_older_week(&self) -> bool {
        self.week_offset < self.maximum_week_offset
    }

    pub fn week_offset(&self) -> i32 {
        self.week_offset
    }

    fn own_index(&self) -> usize {
        let is_own = |entry: &ScoreEntry| entry.owner_id == if entry.is_group() { self.favourite_group } else { self.own_user };
        self.list().iter().position(is_own).unwrap_or(0)
    }

    fn receive(&mut self, scores: ScoreList) {
        self.total = scores.total;
        let is_first = self.entries.is_none();
        self.entries = Some(scores.entries);
        if is_first {
            let own = if self.board.starts_at_top() { 0 } else { self.own_index() as i32 };
            self.index = if own >= self.sizes.view { own - self.sizes.view / 2 } else { 0 };
        } else if self.index < 0 {
            self.index += self.sizes.window;
        } else {
            self.index -= self.sizes.window;
        }
        self.awaits_reply = false;
    }

    fn request(&mut self, bus: &mut Bus<Client>, start_rank: i32, direction: i32) {
        let (game_type, week_offset) = (SNOW_WAR_GAME_TYPE, self.week_offset);
        let Sizes { view: view_size, window: window_size } = self.sizes;
        match self.board {
            Board::Friends => post(bus, &GetFriendsScores { game_type, start_rank, direction, view_size, window_size }),
            Board::Everyone => post(bus, &GetTotalScores { game_type, start_rank, direction, view_size, window_size }),
            Board::Groups => post(bus, &GetTotalGroupScores { game_type, start_rank, direction, view_size, window_size }),
            Board::WeeklyFriends => {
                post(bus, &GetWeeklyFriendsScores { game_type, week_offset, start_rank, direction, view_size, window_size });
            }
            Board::WeeklyEveryone => {
                post(bus, &GetWeeklyScores { game_type, week_offset, start_rank, direction, view_size, window_size });
            }
            Board::WeeklyGroups => {
                post(bus, &GetWeeklyGroupScores { game_type, week_offset, start_rank, direction, view_size, window_size });
            }
        }
        self.awaits_reply = true;
    }

    fn reload(&mut self, bus: &mut Bus<Client>) {
        self.index = -1;
        self.entries = None;
        self.total = -1;
        self.request(bus, FROM_OWN_RANK, DOWNWARDS);
    }

    fn scroll_up(&mut self, bus: &mut Bus<Client>) -> bool {
        if self.awaits_reply {
            return false;
        }
        self.index -= self.sizes.view;
        if self.index < 0 {
            let first_rank = self.list().first().map_or(1, |entry| entry.rank);
            if first_rank > 1 {
                self.request(bus, (first_rank - self.sizes.window).max(1), UPWARDS);
                return false;
            }
            self.index = 0;
        }
        true
    }

    fn scroll_down(&mut self, bus: &mut Bus<Client>) -> bool {
        if self.awaits_reply {
            return false;
        }
        self.index += self.sizes.view;
        if self.index + self.sizes.view >= self.list().len() as i32 {
            let last_rank = self.list().last().map_or(0, |entry| entry.rank);
            if last_rank < self.total {
                self.request(bus, last_rank + 1, DOWNWARDS);
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone)]
pub struct Scores {
    pub board: Board,
    tables: [ScoreTable; 6],
}

impl Scores {
    pub(super) fn new(own_user: i32, sizes: Sizes) -> Self {
        Self { board: Board::Friends, tables: Board::ALL.map(|board| ScoreTable::new(board, own_user, sizes)) }
    }

    pub fn table(&self) -> &ScoreTable {
        &self.tables[self.board as usize]
    }

    fn table_mut(&mut self, board: Board) -> &mut ScoreTable {
        &mut self.tables[board as usize]
    }

    pub fn show(&mut self, board: Board, bus: &mut Bus<Client>) {
        self.board = board;
        self.show_week(0, bus);
    }

    pub fn show_week(&mut self, offset: i32, bus: &mut Bus<Client>) {
        let table = self.table_mut(self.board);
        if (0..=table.maximum_week_offset).contains(&offset) {
            table.week_offset = offset;
        }
        table.reload(bus);
    }

    pub fn scroll_up(&mut self, bus: &mut Bus<Client>) -> bool {
        self.table_mut(self.board).scroll_up(bus)
    }

    pub fn scroll_down(&mut self, bus: &mut Bus<Client>) -> bool {
        self.table_mut(self.board).scroll_down(bus)
    }

    pub(super) fn receive(&mut self, board: Board, week: Option<ScoreWeek>, mut scores: ScoreList) {
        let table = self.table_mut(board);
        if board.pins_own_entry() {
            table.own_entry = scores.entries.pop();
        }
        table.set_week(week);
        table.receive(scores);
    }

    pub(super) fn receive_groups(&mut self, board: Board, week: Option<ScoreWeek>, groups: GroupScoreList) {
        let GroupScoreList { mut scores, favourite_group } = groups;
        let table = self.table_mut(board);
        table.own_entry = if favourite_group > 0 { scores.entries.pop() } else { None };
        table.favourite_group = favourite_group;
        table.set_week(week);
        table.receive(scores);
    }
}

impl ScoreTable {
    fn set_week(&mut self, week: Option<ScoreWeek>) {
        if let Some(week) = week {
            self.maximum_week_offset = week.maximum_offset;
            self.week = Some(week);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(ranks: std::ops::RangeInclusive<i32>) -> Vec<ScoreEntry> {
        ranks.map(|rank| ScoreEntry { owner_id: rank, rank, score: 1000 - rank, ..Default::default() }).collect()
    }

    fn visible(scores: &Scores) -> Vec<i32> {
        scores.table().visible_entries().map(|entry| entry.rank).collect()
    }

    fn opened(board: Board, own_user: i32) -> (Scores, Bus<Client>) {
        let (mut scores, mut bus) = (Scores::new(own_user, Sizes { view: 4, window: 10 }), Bus::default());
        scores.show(board, &mut bus);
        (scores, bus)
    }

    #[test]
    fn the_friends_board_opens_around_the_own_entry() {
        let (mut scores, mut bus) = opened(Board::Friends, 7);
        assert!(!scores.scroll_down(&mut bus));
        scores.receive(Board::Friends, None, ScoreList { entries: entries(1..=10), total: 10, game_type: 0 });
        assert_eq!(visible(&scores), [5, 6, 7, 8]);
        assert!(scores.table().can_scroll_up() && scores.table().can_scroll_down());
        assert!(scores.scroll_up(&mut bus));
        assert_eq!(visible(&scores), [1, 2, 3, 4]);
        assert!(!scores.table().can_scroll_up());
    }

    #[test]
    fn the_total_board_pins_the_own_entry_last() {
        let (mut scores, mut bus) = opened(Board::Everyone, 90);
        let mut list = entries(1..=10);
        list.push(ScoreEntry { owner_id: 90, rank: 90, ..Default::default() });
        scores.receive(Board::Everyone, None, ScoreList { entries: list, total: 200, game_type: 0 });
        assert_eq!(visible(&scores), [1, 2, 3, 90]);
        assert!(scores.scroll_down(&mut bus) && scores.scroll_down(&mut bus));
        bus.outbox.drain(|_, _| {});
        assert!(!scores.scroll_down(&mut bus));
        let mut asked = Vec::new();
        bus.outbox.drain(|name, frame| asked.push((name, frame[10..14].to_vec())));
        assert_eq!(asked, [("Game2GetTotalLeaderboard", 11i32.to_be_bytes().to_vec())]);
    }

    #[test]
    fn weeks_move_only_inside_their_range() {
        let (mut scores, mut bus) = opened(Board::WeeklyFriends, 1);
        let week = ScoreWeek { maximum_offset: 1, ..Default::default() };
        scores.receive(Board::WeeklyFriends, Some(week), ScoreList::default());
        assert!(scores.table().has_older_week() && !scores.table().has_newer_week());
        scores.show_week(1, &mut bus);
        scores.show_week(2, &mut bus);
        assert_eq!(scores.table().week_offset(), 1);
    }
}
