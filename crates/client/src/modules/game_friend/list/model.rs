use ahash::AHashSet;
use crate::session::social::Asking;
use proto::messages::{AvatarSearchHit, AvatarSearchResults, Friend, FriendChange, FriendRequest};

pub const PAGE_SIZE: usize = 100;
pub const ONLINE: i32 = 0;
pub const OFFLINE: i32 = -1;
const STOP_SORTING: usize = 200;

#[derive(Debug, Clone)]
pub struct FriendEntry {
    pub friend: Friend,
    pub selected: bool,
}

impl FriendEntry {
    pub fn new(friend: Friend) -> Self {
        Self { friend, selected: false }
    }

    pub fn following_allowed(&self) -> bool {
        self.friend.following_allowed && self.friend.online
    }
}

#[derive(Debug, Clone)]
pub struct Category {
    pub id: i32,
    pub open: bool,
    pub page: usize,
    pub friends: Vec<FriendEntry>,
}

impl Category {
    fn new(id: i32) -> Self {
        Self { id, open: id != OFFLINE, page: 0, friends: Vec::new() }
    }

    fn sort(&mut self) {
        self.friends.sort_by_key(|f| f.friend.name.to_lowercase());
    }

    pub fn filtered<'a>(&'a self, filter: &'a str) -> impl Iterator<Item = &'a FriendEntry> + 'a {
        self.friends.iter().filter(move |f| filter.is_empty() || f.friend.name.to_lowercase().contains(filter))
    }

    pub fn filtered_count(&self, filter: &str) -> usize {
        self.filtered(filter).count()
    }

    pub fn page_count(&self, filter: &str) -> usize {
        self.filtered_count(filter).div_ceil(PAGE_SIZE)
    }

    pub fn page_range(&mut self, filter: &str) -> std::ops::Range<usize> {
        let count = self.filtered_count(filter);
        let pages = count.div_ceil(PAGE_SIZE);
        if self.page >= pages {
            self.page = pages.saturating_sub(1);
        }
        self.page * PAGE_SIZE..((self.page + 1) * PAGE_SIZE).min(count)
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        if !open {
            for f in &mut self.friends {
                f.selected = false;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateOutcome {
    pub status: Vec<(i32, bool)>,
    pub came_online: bool,
    pub returned: Vec<i32>,
}

#[derive(Debug, Clone)]
pub struct Friends {
    pub categories: [Category; 2],
    pub loaded: bool,
}

impl Default for Friends {
    fn default() -> Self {
        Self { categories: [Category::new(ONLINE), Category::new(OFFLINE)], loaded: false }
    }
}

impl Friends {
    pub fn add(&mut self, entry: FriendEntry) {
        let index = usize::from(!entry.friend.online);
        let category = &mut self.categories[index];
        category.friends.retain(|f| f.friend.id != entry.friend.id);
        category.friends.push(entry);
    }

    pub fn sort(&mut self, limited: bool) {
        for c in &mut self.categories {
            if !limited || c.friends.len() < STOP_SORTING {
                c.sort();
            }
        }
    }

    pub fn fragment(&mut self, index: i32, total: i32, friends: Vec<Friend>) {
        for f in friends {
            self.add(FriendEntry::new(f));
        }
        if index == total - 1 {
            self.sort(false);
            self.loaded = true;
            let none_online = self.count(true) == 0;
            self.categories[1].set_open(none_online);
        }
    }

    pub fn remove(&mut self, id: i32) -> Option<FriendEntry> {
        self.categories.iter_mut().find_map(|c| c.friends.iter().position(|f| f.friend.id == id).map(|i| c.friends.remove(i)))
    }

    pub fn find(&self, id: i32) -> Option<&FriendEntry> {
        self.all().find(|f| f.friend.id == id)
    }

    pub fn find_mut(&mut self, id: i32) -> Option<&mut FriendEntry> {
        self.categories.iter_mut().flat_map(|c| c.friends.iter_mut()).find(|f| f.friend.id == id)
    }

    pub fn all(&self) -> impl Iterator<Item = &FriendEntry> {
        self.categories.iter().flat_map(|c| c.friends.iter())
    }

    pub fn count(&self, online_only: bool) -> usize {
        self.all().filter(|f| !online_only || f.friend.online).count()
    }

    pub fn selected(&self) -> Vec<&FriendEntry> {
        self.all().filter(|f| f.selected).collect()
    }

    pub fn category_mut(&mut self, id: i32) -> Option<&mut Category> {
        self.categories.iter_mut().find(|c| c.id == id)
    }

    pub fn apply(&mut self, changes: Vec<FriendChange>) -> UpdateOutcome {
        let mut outcome = UpdateOutcome::default();
        let (mut removed, mut updated, mut added) = (Vec::new(), Vec::new(), Vec::new());
        for change in changes {
            match change {
                FriendChange::Removed(id) => removed.push(id),
                FriendChange::Updated(f) => updated.push(f),
                FriendChange::Added(f) => added.push(f),
            }
        }
        for id in removed {
            self.remove(id);
        }
        for friend in updated {
            let was_online = self.find(friend.id).is_some_and(|f| f.friend.online);
            if was_online != friend.online {
                outcome.status.push((friend.id, friend.online));
                outcome.came_online |= friend.online;
            }
            let previous = self.remove(friend.id);
            if friend.online && previous.as_ref().is_some_and(|p| !p.friend.online) {
                outcome.returned.push(friend.id);
            }
            self.add(FriendEntry { selected: previous.is_some_and(|p| p.selected), friend });
        }
        for friend in added {
            self.remove(friend.id);
            self.add(FriendEntry::new(friend));
        }
        self.sort(true);
        outcome
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestState {
    Open,
    Accepted,
    Declined,
    Failed,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub id: i32,
    pub name: String,
    pub state: RequestState,
}

#[derive(Debug, Clone, Default)]
pub struct Requests {
    pub list: Vec<Request>,
    pub limit: i32,
    pub club_limit: i32,
}

impl Requests {
    pub fn publish(&self, waiting: &mut Vec<Asking>) {
        let open = || self.list.iter().filter(|request| request.state == RequestState::Open);
        if !open().map(|request| (request.id, &request.name)).eq(waiting.iter().map(|asking| (asking.id, &asking.name))) {
            waiting.clear();
            waiting.extend(open().map(|request| Asking { id: request.id, name: request.name.clone() }));
        }
    }

    pub fn add(&mut self, request: FriendRequest) {
        self.list.push(Request { id: request.request_id, name: request.requester_name, state: RequestState::Open });
    }

    pub fn clear(&mut self, only_closed: bool) {
        self.list.retain(|r| only_closed && r.state == RequestState::Open);
    }

    pub fn open_count(&self) -> usize {
        self.list.iter().filter(|r| r.state == RequestState::Open).count()
    }

    pub fn get_mut(&mut self, id: i32) -> Option<&mut Request> {
        self.list.iter_mut().find(|r| r.id == id)
    }

    pub fn pending(&self) -> impl Iterator<Item = &Request> {
        self.list.iter().filter(|r| !matches!(r.state, RequestState::Accepted | RequestState::Declined))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Search {
    pub results: Option<AvatarSearchResults>,
    pub sent: AHashSet<i32>,
}

impl Search {
    pub fn count(&self) -> usize {
        self.results.as_ref().map_or(0, |r| r.friends.len() + r.others.len())
    }

    pub fn get(&self, id: i32) -> Option<&AvatarSearchHit> {
        let results = self.results.as_ref()?;
        results.friends.iter().chain(&results.others).find(|h| h.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabId {
    Friends = 1,
    Requests = 2,
    Search = 3,
}

impl TabId {
    pub const ALL: [TabId; 3] = [TabId::Friends, TabId::Requests, TabId::Search];

    pub fn from_index(index: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|t| *t as i32 == index)
    }

    pub fn header_picture(self) -> &'static str {
        match self {
            TabId::Friends => "hdr_friends",
            TabId::Requests => "hdr_friend_requests",
            TabId::Search => "hdr_search",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            TabId::Friends => "friendlist.friends",
            TabId::Requests => "friendlist.tab.friendrequests",
            TabId::Search => "generic.search",
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TabFlags {
    pub selected: bool,
    pub highlighted: bool,
}

pub const DEFAULT_CONTENT_HEIGHT: i32 = 200;
pub const DEFAULT_WINDOW_WIDTH: i32 = 230;
pub const DEFAULT_WINDOW_HEIGHT: i32 = 350;
const MIN_CONTENT_HEIGHT: i32 = 100;
const MIN_WINDOW_WIDTH: i32 = 147;

#[derive(Debug, Clone)]
pub struct Tabs {
    flags: [TabFlags; 3],
    last_selected: Option<TabId>,
    pub content_height: i32,
    saved_height: i32,
    pub window_width: i32,
}

impl Default for Tabs {
    fn default() -> Self {
        let mut tabs = Self {
            flags: [TabFlags::default(); 3],
            last_selected: None,
            content_height: DEFAULT_CONTENT_HEIGHT,
            saved_height: DEFAULT_CONTENT_HEIGHT,
            window_width: DEFAULT_WINDOW_WIDTH,
        };
        tabs.toggle(None);
        tabs
    }
}

impl Tabs {
    pub fn flags(&self, tab: TabId) -> TabFlags {
        self.flags[tab as usize - 1]
    }

    pub fn content_width(&self) -> i32 {
        self.window_width - 2
    }

    pub fn selected(&self) -> Option<TabId> {
        TabId::ALL.into_iter().find(|t| self.flags(*t).selected)
    }

    pub fn highlight(&mut self, tab: TabId) {
        let flags = &mut self.flags[tab as usize - 1];
        flags.highlighted = !flags.selected;
    }

    pub fn resize(&mut self, (width, height): (i32, i32)) {
        self.content_height = (self.content_height + height).max(MIN_CONTENT_HEIGHT);
        self.window_width = (self.window_width + width).max(MIN_WINDOW_WIDTH);
    }

    fn select(&mut self, tab: TabId) {
        for f in &mut self.flags {
            f.selected = false;
        }
        let flags = &mut self.flags[tab as usize - 1];
        flags.selected = true;
        flags.highlighted = false;
        self.last_selected = Some(tab);
    }

    pub fn toggle(&mut self, tab: Option<TabId>) {
        let target = tab.or(self.last_selected).unwrap_or(TabId::Friends);
        match self.selected() {
            None => {
                self.content_height = self.saved_height;
                self.select(target);
            }
            Some(current) if Some(current) == tab || tab.is_none() => {
                self.saved_height = self.content_height;
                self.content_height = 0;
                for f in &mut self.flags {
                    f.selected = false;
                }
            }
            Some(_) => self.select(target),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn friend(id: i32, name: &str, online: bool) -> Friend {
        Friend { id, name: name.into(), online, following_allowed: true, ..Friend::default() }
    }

    #[test]
    fn fragments_split_online_and_offline_and_sort_by_name() {
        let mut friends = Friends::default();
        friends.fragment(0, 1, vec![friend(1, "zed", true), friend(2, "Amy", true), friend(3, "Bo", false)]);
        let names: Vec<&str> = friends.categories[0].friends.iter().map(|f| f.friend.name.as_str()).collect();
        assert_eq!(names, ["Amy", "zed"]);
        assert_eq!(friends.categories[1].friends[0].friend.id, 3);
        assert!(friends.loaded && friends.categories[0].open && !friends.categories[1].open);
    }

    #[test]
    fn offline_opens_when_nobody_is_online() {
        let mut friends = Friends::default();
        friends.fragment(0, 1, vec![friend(3, "Bo", false)]);
        assert!(friends.categories[1].open);
    }

    #[test]
    fn updates_move_friends_and_report_status_changes() {
        let mut friends = Friends::default();
        friends.fragment(0, 1, vec![friend(1, "Amy", true), friend(3, "Bo", false)]);
        friends.find_mut(1).unwrap().selected = true;
        let outcome = friends.apply(vec![
            FriendChange::Updated(friend(1, "Amy", false)),
            FriendChange::Updated(friend(3, "Bo", true)),
            FriendChange::Removed(9),
            FriendChange::Added(friend(4, "Cy", true)),
        ]);
        assert_eq!(outcome, UpdateOutcome { status: vec![(1, false), (3, true)], came_online: true, returned: vec![3] });
        assert!(friends.categories[1].friends[0].selected);
        assert_eq!(friends.count(true), 2);
    }

    #[test]
    fn filter_and_pages_follow_the_reference() {
        let mut friends = Friends::default();
        friends.fragment(0, 1, (0..250).map(|i| friend(i, &format!("n{i:03}"), true)).collect());
        let online = &mut friends.categories[0];
        assert_eq!(online.page_count(""), 3);
        online.page = 9;
        assert_eq!(online.page_range(""), 200..250);
        assert_eq!(online.filtered_count("n24"), 10);
    }

    #[test]
    fn tabs_toggle_like_the_reference() {
        let mut tabs = Tabs::default();
        assert_eq!(tabs.selected(), Some(TabId::Friends));
        tabs.toggle(Some(TabId::Friends));
        assert_eq!((tabs.selected(), tabs.content_height), (None, 0));
        tabs.toggle(Some(TabId::Search));
        assert_eq!((tabs.selected(), tabs.content_height), (Some(TabId::Search), DEFAULT_CONTENT_HEIGHT));
        tabs.highlight(TabId::Requests);
        assert!(tabs.flags(TabId::Requests).highlighted);
        tabs.toggle(Some(TabId::Requests));
        assert!(!tabs.flags(TabId::Requests).highlighted);
    }

    #[test]
    fn closing_a_category_clears_its_selection() {
        let mut friends = Friends::default();
        friends.fragment(0, 1, vec![friend(1, "Amy", true)]);
        friends.find_mut(1).unwrap().selected = true;
        friends.category_mut(ONLINE).unwrap().set_open(false);
        assert!(friends.selected().is_empty());
    }
}
