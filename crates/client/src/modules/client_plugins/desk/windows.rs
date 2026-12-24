use plugins::api::WindowsHost;
use plugins::windows::Page;

use super::{Desk, Wish, short};
use crate::modules::client_plugins::pages;
use crate::modules::client_plugins::theme::ThemeChange;

const LONGEST_QUESTION: usize = 1_000;

impl WindowsHost for Desk<'_, '_> {
    fn open_page(&mut self, page: Page) {
        if self.is_page_open(page) {
            return;
        }
        let track = self.ctx.state.pending.reward_tracks().first().filter(|_| page == Page::RewardTrack);
        let event = track.map(|track| pages::reward_track(&track.track)).or_else(|| pages::opening(page));
        if let Some(event) = event {
            self.ctx.emit(event);
        }
    }

    fn close_page(&mut self, page: Page) {
        self.wishes.push(Wish::Close(page));
    }

    fn is_page_open(&mut self, page: Page) -> bool {
        pages::window_of(&self.ctx.state.ui.roll, page).is_some()
    }

    fn unlock_page(&mut self, page: Page) {
        self.wishes.push(Wish::Theme(ThemeChange::Unlock(page)));
    }

    fn lock_page(&mut self, page: Page) {
        self.wishes.push(Wish::Theme(ThemeChange::Lock(page)));
    }

    fn show(&mut self, window: &str, shown: bool) {
        self.wishes.push(Wish::Show { window: window.to_owned(), shown });
    }

    fn confirm(&mut self, question: &str) {
        self.wishes.push(Wish::Confirm { question: short(question, LONGEST_QUESTION) });
    }

    fn ask(&mut self, question: &str, first: &str) {
        self.wishes.push(Wish::Ask { question: short(question, LONGEST_QUESTION), first: short(first, LONGEST_QUESTION) });
    }
}
