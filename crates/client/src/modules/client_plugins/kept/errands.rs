use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use platform::http::{RequestError, Stranger};
use plugins::api::Again;
use plugins::events::{Answer, WebPage};
use plugins::hosts::refusal;
use plugins::limits::{LONGEST_ADDRESS, MOST_TIMERS, SHORTEST_WAIT};

const MOST_AT_ONCE: usize = 4;
const LARGEST_ANSWER: u64 = 2 << 20;
const LARGEST_QUESTION: usize = 256 << 10;
/// How many answers wait to be told, those of the pages that are never asked too.
const MOST_ANSWERS: usize = 64;

struct Timer {
    number: u32,
    at: f64,
    period: Option<f64>,
}

/// What a plugin is waiting for: the time to pass or a page to answer.
pub struct Errands {
    timers: Vec<Timer>,
    on_their_way: usize,
    sender: Sender<WebPage>,
    answers: Receiver<WebPage>,
}

impl Default for Errands {
    fn default() -> Self {
        let (sender, answers) = unbounded();
        Self { timers: Vec::new(), on_their_way: 0, sender, answers }
    }
}

fn short(address: &str) -> &str {
    &address[..address.floor_char_boundary(LONGEST_ADDRESS)]
}

fn answer(result: Result<Vec<u8>, RequestError>) -> Answer {
    match result {
        Ok(bytes) => Answer::Fine(bytes),
        Err(RequestError::Status(status)) => Answer::Refused(status),
        Err(other) => Answer::Failed(other.to_string()),
    }
}

impl Errands {
    pub fn wake(&mut self, now: f64, number: u32, wait: Duration, again: Again) {
        self.forget(number);
        if self.timers.len() < MOST_TIMERS {
            let wait = wait.max(SHORTEST_WAIT).as_secs_f64();
            self.timers.push(Timer { number, at: now + wait, period: (again == Again::Always).then_some(wait) });
        } else {
            log::warn!("a plugin has too many timers: the new one does not run");
        }
    }

    pub fn forget(&mut self, number: u32) {
        self.timers.retain(|timer| timer.number != number);
    }

    fn answer(&mut self, address: &str, answer: Answer) {
        self.on_their_way += 1;
        let _ = self.sender.send(WebPage { address: address.to_owned(), answer });
    }

    /// Asks for a page. When it cannot be done the plugin is told in the same way as when the page does not answer.
    ///
    /// # Errors
    /// Why it cannot be asked, for whoever writes the plugin.
    pub fn ask(&mut self, address: &str, sent: Option<&str>, hosts: &[String]) -> Result<(), String> {
        let is_large = sent.is_some_and(|sent| sent.len() > LARGEST_QUESTION);
        let trouble = refusal(address, hosts)
            .or_else(|| (self.on_their_way >= MOST_AT_ONCE).then(|| format!("{MOST_AT_ONCE} pages are already on their way: wait for one")))
            .or_else(|| is_large.then(|| format!("it sends more than {} KB", LARGEST_QUESTION >> 10)));
        if let Some(why) = trouble {
            if self.on_their_way >= MOST_ANSWERS {
                return Ok(());
            }
            self.answer(short(address), Answer::Failed(why.clone()));
            return Err(why);
        }
        self.on_their_way += 1;
        let (sender, address, sent) = (self.sender.clone(), address.to_owned(), sent.map(str::to_owned));
        platform::task::spawn("plugin-page", async move || {
            let answer = answer(Stranger::default().ask(&address, sent.as_deref(), LARGEST_ANSWER).await);
            let _ = sender.send(WebPage { address, answer });
        });
        Ok(())
    }

    /// The timers whose time has come.
    pub fn due(&mut self, now: f64) -> Vec<u32> {
        let mut ready = Vec::new();
        self.timers.retain_mut(|timer| {
            if now < timer.at {
                return true;
            }
            ready.push(timer.number);
            timer.period.is_some_and(|period| {
                timer.at = now + period;
                true
            })
        });
        ready
    }

    /// The pages that have answered.
    pub fn pages(&mut self) -> Vec<WebPage> {
        let pages: Vec<WebPage> = self.answers.try_iter().collect();
        self.on_their_way = self.on_their_way.saturating_sub(pages.len());
        pages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_declared_hosts_are_asked() {
        let hosts = ["example.com".to_owned()];
        for address in ["https://example.com", "https://example.com/a?b=c#d", "https://example.com?x"] {
            assert!(refusal(address, &hosts).is_none(), "{address}");
        }
        for address in [
            "http://example.com",
            "https://example.com.evil.test",
            "https://evil.test/https://example.com",
            "https://example.com@evil.test",
            "https://example.com:8080/",
            "https://evil.test\\example.com",
            "https://sub.example.com",
            "file:///c/secret",
            "https://example.com/ a",
        ] {
            assert!(!refusal(address, &hosts).is_none(), "{address}");
        }
        assert!(refusal("https://example.com", &[]).is_some());
    }

    #[test]
    fn timers_run_once_or_go_on_until_they_are_forgotten() {
        let mut errands = Errands::default();
        let second = Duration::from_secs(1);
        errands.wake(0.0, 1, second, Again::Once);
        errands.wake(0.0, 2, second, Again::Always);
        assert_eq!((errands.due(0.9), errands.due(1.0), errands.due(2.0)), (vec![], vec![1, 2], vec![2]));
        errands.forget(2);
        assert!(errands.due(9.0).is_empty());
        (0..200).for_each(|number| errands.wake(9.0, number, second, Again::Always));
        assert_eq!(errands.timers.len(), MOST_TIMERS);
    }

    #[test]
    fn a_page_that_cannot_be_asked_for_is_answered_too() {
        let mut errands = Errands::default();
        let why = errands.ask("https://example.com", None, &[]).expect_err("it declares no hosts");
        assert!(why.starts_with("write web = { hosts = [\"example.com\"] }"), "{why}");
        let pages = errands.pages();
        assert!(matches!(&pages[..], [WebPage { address, answer: Answer::Failed(_) }] if address == "https://example.com"));
        assert_eq!((errands.on_their_way, errands.pages().len()), (0, 0));
    }

    #[test]
    fn a_flood_of_wrong_addresses_does_not_fill_the_memory() {
        let mut errands = Errands::default();
        let long = "ñ".repeat(100_000);
        (0..1_000).for_each(|_| drop(errands.ask(&long, None, &[])));
        let kept: usize = errands.pages().iter().map(|page| page.address.len()).sum();
        assert!(kept <= MOST_ANSWERS * LONGEST_ADDRESS, "{kept} bytes");
    }
}
