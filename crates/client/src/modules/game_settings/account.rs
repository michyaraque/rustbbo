use proto::messages::{LinkedAccount, UnlinkAccount, UnlinkResult, WordFilterChange};

use super::texts::Texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Waiting {
    #[default]
    Nothing,
    Unlink,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    pub linked: Option<Vec<LinkedAccount>>,
    pub words: Vec<String>,
    pub draft: String,
    unlinking: Option<LinkedAccount>,
    waiting: Waiting,
    pub status: Option<&'static str>,
    pub phone_reset: bool,
}

impl Account {
    pub fn can_unlink(&self) -> bool {
        self.linked.is_some() && self.waiting == Waiting::Nothing && self.unlinking.is_none()
    }

    pub fn ask_unlink(&mut self, index: usize) -> Option<&LinkedAccount> {
        if !self.can_unlink() {
            return None;
        }
        self.unlinking = self.linked.as_ref()?.get(index).cloned();
        self.unlinking.as_ref()
    }

    pub fn confirm_unlink(&mut self) -> Option<UnlinkAccount> {
        let account = self.unlinking.take().filter(|account| self.linked.as_ref().is_some_and(|linked| linked.contains(account)))?;
        self.waiting = Waiting::Unlink;
        self.status = None;
        Some(UnlinkAccount { provider: account.provider, identifier: account.identifier })
    }

    pub fn dismiss_unlink(&mut self) {
        self.unlinking = None;
    }

    pub fn unlinked(&mut self, result: UnlinkResult, texts: &Texts) {
        if std::mem::take(&mut self.waiting) != Waiting::Unlink {
            return;
        }
        self.status = Some(match result {
            UnlinkResult::Success => texts.unlink_success,
            UnlinkResult::SafetyLocked => texts.unlink_locked,
            UnlinkResult::LastMethod => texts.unlink_last,
            UnlinkResult::Failed => texts.unlink_failed,
        });
    }

    pub fn known_words(&mut self, words: Vec<String>) {
        for word in words {
            if !self.words.contains(&word) {
                self.words.push(word);
            }
        }
    }

    pub fn changed(&mut self, change: WordFilterChange) {
        match change {
            WordFilterChange::Added(word) => self.known_words(vec![word]),
            WordFilterChange::Removed(word) => self.words.retain(|known| *known != word),
            WordFilterChange::Refused => {}
        }
    }

    pub fn take_new_word(&mut self) -> Option<String> {
        if self.draft.is_empty() || self.words.contains(&self.draft) {
            return None;
        }
        Some(std::mem::take(&mut self.draft))
    }
}

#[cfg(test)]
mod tests {
    use super::super::texts;
    use super::*;
    use proto::messages::AccountProvider;

    fn linked() -> Account {
        let account = LinkedAccount { provider: AccountProvider::Google, identifier: "a".into(), email: String::new() };
        Account { linked: Some(vec![account]), ..Account::default() }
    }

    #[test]
    fn unlinking_waits_for_the_confirmation_and_the_answer() {
        let texts = texts::for_hotel(None);
        let mut account = linked();
        assert!(account.ask_unlink(3).is_none());
        assert!(account.ask_unlink(0).is_some());
        assert!(!account.can_unlink());
        account.dismiss_unlink();
        assert!(account.can_unlink() && account.confirm_unlink().is_none());
        account.ask_unlink(0);
        assert_eq!(account.confirm_unlink(), Some(UnlinkAccount { provider: AccountProvider::Google, identifier: "a".into() }));
        assert!(!account.can_unlink());
        account.unlinked(UnlinkResult::LastMethod, texts);
        assert_eq!(account.status, Some(texts.unlink_last));
        account.unlinked(UnlinkResult::Success, texts);
        assert_eq!(account.status, Some(texts.unlink_last));
    }

    #[test]
    fn words_are_kept_once_and_follow_the_answers() {
        let mut account = Account::default();
        account.known_words(vec!["one".into(), "two".into(), "one".into()]);
        account.changed(WordFilterChange::Added("two".into()));
        account.changed(WordFilterChange::Removed("one".into()));
        account.changed(WordFilterChange::Refused);
        assert_eq!(account.words, ["two"]);
        account.draft = "two".into();
        assert_eq!(account.take_new_word(), None);
        account.draft = "three".into();
        assert_eq!(account.take_new_word().as_deref(), Some("three"));
        assert_eq!(account.take_new_word(), None);
    }
}
