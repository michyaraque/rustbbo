use proto::messages::AccountProvider;
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 5] = ["GetLinkedAccounts", "UnlinkAccount", "GetCustomFilter", "AddToCustomFilter", "RemoveFromCustomFilter"];
const REFUSED: i32 = 0;
const ADDED: i32 = 1;
const REMOVED: i32 = 3;
const UNLINKED: i8 = 0;
const LAST_METHOD: i8 = 3;

struct Linked {
    provider: AccountProvider,
    identifier: &'static str,
    email: &'static str,
}

pub struct DemoAccount {
    linked: Vec<Linked>,
    words: Vec<String>,
}

impl Default for DemoAccount {
    fn default() -> Self {
        let linked = vec![
            Linked { provider: AccountProvider::Google, identifier: "demo-1", email: "player@mail.test" },
            Linked { provider: AccountProvider::Facebook, identifier: "demo-2", email: "" },
        ];
        Self { linked, words: vec!["spoiler".into(), "broccoli".into()] }
    }
}

impl DemoAccount {
    fn send_linked(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("LinkedAccounts", |w| {
            w.int(self.linked.len() as i32);
            for account in &self.linked {
                w.byte(account.provider as i8).str(account.identifier).str(account.email);
            }
        })
    }

    fn unlink(&mut self, out: &mut impl Sink, identifier: &str) -> Result<(), String> {
        let last = self.linked.len() == 1;
        if !last {
            self.linked.retain(|account| account.identifier != identifier);
        }
        out.send("UnlinkAccountResult", |w| {
            w.byte(if last { LAST_METHOD } else { UNLINKED });
        })?;
        self.send_linked(out)
    }

    fn change(&mut self, name: &str, word: &str) -> i32 {
        let known = self.words.iter().position(|other| other == word);
        match (name, known) {
            ("AddToCustomFilter", None) => {
                self.words.push(word.to_string());
                ADDED
            }
            ("RemoveFromCustomFilter", Some(index)) => {
                self.words.remove(index);
                REMOVED
            }
            _ => REFUSED,
        }
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetLinkedAccounts" => self.send_linked(out),
            "UnlinkAccount" => {
                let _ = r.byte();
                let identifier = r.string().unwrap_or_default();
                self.unlink(out, &identifier)
            }
            "GetCustomFilter" => out.send("GetCustomFilterResult", |w| {
                w.int(self.words.len() as i32);
                for word in &self.words {
                    w.str(word);
                }
            }),
            _ => {
                let word = r.string().unwrap_or_default();
                let result = self.change(name, &word);
                out.send("ModifyCustomFilterResult", |w| {
                    w.int(result).str(&word);
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_added_once_and_removed_once() {
        let mut account = DemoAccount::default();
        assert_eq!(account.change("AddToCustomFilter", "tomato"), ADDED);
        assert_eq!(account.change("AddToCustomFilter", "tomato"), REFUSED);
        assert_eq!(account.change("RemoveFromCustomFilter", "tomato"), REMOVED);
        assert_eq!(account.change("RemoveFromCustomFilter", "tomato"), REFUSED);
    }
}
