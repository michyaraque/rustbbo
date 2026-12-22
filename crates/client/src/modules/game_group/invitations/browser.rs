use proto::messages::{GroupSearchResult, GroupSection, GroupSummary, ListedGroup, ListedGroupDetail, ReceivedGroupInvitation};

use super::inbox::Inbox;
use super::pages::{GroupPages, PAGE_SIZE, Page, Received};
use super::window::{OverviewWindow, Paging, Scroll, Status, empty_text};
use super::{NAME, SEARCH};
use crate::host::{Ctx, Focus};
use crate::windows::dialog::Caret;

const SEARCH_DELAY: f64 = 0.3;
const MAX_SEARCH: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Overview,
    Invitations,
}

pub struct Browser {
    window: Option<OverviewWindow>,
    pages: GroupPages,
    section: GroupSection,
    page: i32,
    search: String,
    typed: String,
    total: i32,
    entries: Vec<ListedGroup>,
    status: Status,
    waiting: bool,
    loaded: bool,
    outdated: bool,
    search_at: Option<f64>,
}

impl Default for Browser {
    fn default() -> Self {
        Self {
            window: None,
            pages: GroupPages::default(),
            section: GroupSection::Trending,
            page: 0,
            search: String::new(),
            typed: String::new(),
            total: 0,
            entries: Vec::new(),
            status: Status::Ready,
            waiting: false,
            loaded: false,
            outdated: false,
            search_at: None,
        }
    }
}

fn accepted_search(typed: &str) -> String {
    typed.trim().chars().take(MAX_SEARCH).collect()
}

fn page_count(total: i32) -> i32 {
    ((total + PAGE_SIZE - 1) / PAGE_SIZE).max(1)
}

impl Browser {
    pub fn window(&self) -> Option<&OverviewWindow> {
        self.window.as_ref().filter(|window| window.is_shown())
    }

    pub fn window_mut(&mut self) -> Option<&mut OverviewWindow> {
        self.window.as_mut().filter(|window| window.is_shown())
    }

    pub fn entry(&self, row: usize) -> Option<&ListedGroup> {
        self.entries.get(row)
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    pub fn close(&mut self) {
        if let Some(window) = self.window.as_mut() {
            window.hide();
        }
    }

    pub fn open(&mut self, ctx: &mut Ctx, entry: Entry, inbox: &Inbox) {
        let count = ctx.state.pending.group_invitations();
        if self.window.is_none() {
            self.window = OverviewWindow::open(ctx);
            self.show_count(count, inbox);
        }
        self.search_at = None;
        if entry == Entry::Invitations || count > 0 {
            self.start_section(GroupSection::Invitations);
        }
        let Some(window) = self.window.as_mut() else { return };
        window.show(ctx);
        self.show_section(ctx, inbox);
        self.request(ctx, inbox);
    }

    pub fn choose(&mut self, ctx: &mut Ctx, section: GroupSection, inbox: &Inbox) {
        if section == self.section {
            return;
        }
        self.start_section(section);
        self.search_at = None;
        self.show_section(ctx, inbox);
        self.request(ctx, inbox);
    }

    fn start_section(&mut self, section: GroupSection) {
        self.section = section;
        self.page = 0;
        self.search.clear();
    }

    fn show_section(&mut self, ctx: &mut Ctx, inbox: &Inbox) {
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
        self.typed.clone_from(&self.search);
        let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.as_ref()) else { return };
        window.show_section(self.section, &boot.gamedata.texts);
        self.show_actions(ctx.state.pending.group_invitations(), inbox);
    }

    pub fn show_count(&mut self, count: i32, inbox: &Inbox) {
        if let Some(window) = self.window.as_mut() {
            window.show_count(count);
        }
        self.show_actions(count, inbox);
    }

    pub fn show_actions(&mut self, count: i32, inbox: &Inbox) {
        let Some(window) = self.window.as_mut() else { return };
        window.show_reject_all(count > 0 && !inbox.rejecting_all);
        let entries = &self.entries;
        window.show_actions(|row| entries.get(row).and_then(ListedGroup::invitation_id).is_some_and(|id| inbox.is_busy(id)));
    }

    fn paging(&self) -> Paging {
        Paging { index: self.page, count: page_count(self.total), total: self.total }
    }

    fn show_status(&mut self, ctx: &Ctx, status: Status) {
        self.status = status;
        let paging = self.paging();
        let empty = self.entries.is_empty().then(|| empty_text(self.section, &self.search));
        if let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.as_ref()) {
            window.show_status(status, empty.as_deref(), paging, &boot.gamedata.texts);
        }
    }

    fn show_entries(&mut self, ctx: &Ctx, scroll: Scroll, inbox: &Inbox) {
        let paging = self.paging();
        if let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.as_ref()) {
            window.set_rows(&self.entries, scroll, &boot.gamedata.texts);
            window.show_page(paging, &boot.gamedata.texts);
        }
        self.show_status(ctx, self.status);
        if self.status == Status::Ready {
            self.show_actions(ctx.state.pending.group_invitations(), inbox);
        }
    }

    fn send(&mut self, ctx: &mut Ctx) {
        for request in self.pages.take_requests() {
            ctx.post(&request);
        }
    }

    fn request(&mut self, ctx: &mut Ctx, inbox: &Inbox) {
        self.search_at = None;
        self.waiting = true;
        self.loaded = false;
        self.outdated = false;
        self.show_status(ctx, Status::Loading);
        let page = self.pages.request(self.section, &self.search, self.page, ctx.time());
        self.send(ctx);
        if let Some(page) = page {
            self.show_page(ctx, page, inbox);
        }
    }

    fn renew_if_outdated(&mut self, ctx: &mut Ctx, inbox: &Inbox) -> bool {
        self.waiting = false;
        if self.outdated {
            self.pages.invalidate();
            self.request(ctx, inbox);
            return true;
        }
        false
    }

    fn show_page(&mut self, ctx: &mut Ctx, page: Page, inbox: &Inbox) {
        if self.renew_if_outdated(ctx, inbox) {
            return;
        }
        (self.entries, self.page, self.total) = (page.entries, page.index, page.total);
        self.loaded = true;
        self.status = Status::Ready;
        self.show_entries(ctx, Scroll::Top, inbox);
    }

    pub fn on_result(&mut self, ctx: &mut Ctx, result: GroupSearchResult, inbox: &Inbox) {
        match self.pages.receive(result, ctx.time()) {
            Received::Ignored => {}
            Received::Failed(code) => {
                if self.renew_if_outdated(ctx, inbox) {
                    return;
                }
                self.entries.clear();
                self.status = Status::Failed(code);
                self.show_entries(ctx, Scroll::Top, inbox);
            }
            Received::Stored(page) => {
                if let Some(page) = page {
                    self.show_page(ctx, page, inbox);
                }
                self.pages.settle(ctx.time());
            }
        }
        self.send(ctx);
    }

    pub fn refresh(&mut self, ctx: &mut Ctx, inbox: &Inbox) {
        if self.window().is_none() || self.search_at.is_some() {
            self.pages.invalidate();
            self.waiting = false;
        } else if self.waiting {
            self.outdated = true;
        } else {
            self.pages.invalidate();
            self.request(ctx, inbox);
        }
    }

    pub fn on_memberships(&mut self, ctx: &mut Ctx, inbox: &Inbox) {
        if matches!(self.section, GroupSection::All | GroupSection::Owned | GroupSection::Administrated) {
            self.refresh(ctx, inbox);
        }
    }

    pub fn turn(&mut self, ctx: &mut Ctx, by: i32, inbox: &Inbox) {
        let page = (self.page + by).min(page_count(self.total) - 1).max(0);
        if !self.waiting && page != self.page {
            self.page = page;
            self.request(ctx, inbox);
        }
    }

    pub fn search_now(&mut self, ctx: &mut Ctx, inbox: &Inbox) {
        self.page = 0;
        self.request(ctx, inbox);
    }

    pub fn update(&mut self, ctx: &mut Ctx, inbox: &Inbox) {
        if self.window().is_none() {
            return;
        }
        let focus = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, SEARCH));
        let caret = Caret::of(focus);
        if let Some(typed) = focus.map(|focus: &Focus| &focus.text).filter(|typed| **typed != self.typed) {
            self.typed.clone_from(typed);
            self.search = accepted_search(&self.typed);
            self.pages.invalidate();
            (self.loaded, self.waiting) = (false, false);
            self.search_at = Some(ctx.time() + SEARCH_DELAY);
            self.show_status(ctx, Status::Loading);
        }
        if let Some(window) = self.window.as_mut() {
            window.show_search(&self.typed, caret);
        }
        if self.search_at.is_some_and(|at| ctx.time() >= at) {
            self.search_now(ctx, inbox);
        }
    }

    pub fn update_group(&mut self, ctx: &Ctx, group: &GroupSummary, inbox: &Inbox) {
        self.pages.update(group);
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.group.group_id == group.group_id) else { return };
        entry.group.clone_from(group);
        self.show_entries(ctx, Scroll::Kept, inbox);
    }

    pub fn receive(&mut self, ctx: &mut Ctx, invitation_id: i32, received: &ReceivedGroupInvitation, inbox: &Inbox) {
        if self.section != GroupSection::Invitations {
            return;
        }
        if self.window().is_none() {
            self.pages.invalidate();
            self.waiting = false;
            return;
        }
        if !received.group.name.to_lowercase().contains(&self.search.to_lowercase()) {
            return;
        }
        if !self.loaded || self.page != 0 {
            return self.refresh(ctx, inbox);
        }
        self.pages.invalidate();
        if self.entries.iter().any(|entry| entry.invitation_id() == Some(invitation_id)) {
            return;
        }
        let detail = ListedGroupDetail::Invitation { invitation_id, inviter: received.inviter.clone() };
        self.entries.insert(0, ListedGroup { group: received.group.clone(), detail });
        self.entries.truncate(PAGE_SIZE as usize);
        self.total += 1;
        self.show_entries(ctx, Scroll::Kept, inbox);
    }

    pub fn remove(&mut self, ctx: &mut Ctx, invitation_id: i32, inbox: &Inbox) {
        if self.section != GroupSection::Invitations {
            return;
        }
        if !self.loaded {
            return self.refresh(ctx, inbox);
        }
        self.pages.invalidate();
        if let Some(row) = self.entries.iter().position(|entry| entry.invitation_id() == Some(invitation_id)) {
            self.entries.remove(row);
            self.total = (self.total - 1).max(0);
            self.show_entries(ctx, Scroll::Kept, inbox);
            if self.page >= page_count(self.total) {
                self.page = page_count(self.total) - 1;
                self.refresh(ctx, inbox);
            } else if (self.page + 1) * PAGE_SIZE <= self.total {
                self.refresh(ctx, inbox);
            }
        } else if self.search.is_empty() && self.page == 0 {
            self.total = ctx.state.pending.group_invitations();
            self.show_entries(ctx, Scroll::Kept, inbox);
        } else {
            self.refresh(ctx, inbox);
        }
    }

    pub fn all_rejected(&mut self, ctx: &mut Ctx, inbox: &Inbox) {
        if self.section == GroupSection::Invitations {
            self.page = 0;
            self.refresh(ctx, inbox);
        }
    }

    pub fn reset(&mut self, ctx: &mut Ctx) {
        let (window, mut pages) = (self.window.take(), std::mem::take(&mut self.pages));
        pages.invalidate();
        *self = Self { window, pages, ..Self::default() };
        self.show_section(ctx, &Inbox::default());
        self.show_entries(ctx, Scroll::Top, &Inbox::default());
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_are_trimmed_and_short() {
        assert_eq!(accepted_search("  pixel "), "pixel");
        assert_eq!(accepted_search(&"a".repeat(40)).len(), MAX_SEARCH);
    }

    #[test]
    fn there_is_always_a_page() {
        assert_eq!((page_count(0), page_count(20), page_count(21)), (1, 1, 2));
    }
}
