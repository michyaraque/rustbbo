use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use platform::http::{Call, Reply, RequestError, Stranger};
use plugins::api::{Again, Method};
use plugins::events::{Answer, WebPage, WebReply};
use plugins::hosts;
use plugins::limits::{LONGEST_ADDRESS, MOST_TIMERS, SHORTEST_WAIT};
use plugins::requests::{Network, is_readable_header};
use plugins::rhythm::Rhythm;

const MOST_AT_ONCE: usize = 4;
const LARGEST_ANSWER: u64 = 2 << 20;
const LARGEST_QUESTION: usize = 256 << 10;
const MOST_ANSWERS: usize = 64;

struct Timer {
    number: u32,
    at: f64,
    period: Option<f64>,
    rhythm: Rhythm,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Activity {
    hosts: Vec<(String, u32)>,
    last: Option<(String, f64)>,
    refused: u32,
}

impl Activity {
    fn left(&mut self, address: &str, now: f64) {
        let Ok(host) = hosts::host_of(address) else { return };
        match self.hosts.iter_mut().find(|(known, _)| known == host) {
            Some((_, count)) => *count = count.saturating_add(1),
            None => self.hosts.push((host.to_owned(), 1)),
        }
        match &mut self.last {
            Some((last, at)) if last == host => *at = now,
            _ => self.last = Some((host.to_owned(), now)),
        }
    }

    fn refuse(&mut self) {
        self.refused = self.refused.saturating_add(1);
    }

    pub fn count(&self) -> u32 {
        self.hosts.iter().map(|(_, count)| count).sum()
    }

    pub fn hosts(&self) -> &[(String, u32)] {
        &self.hosts
    }

    pub fn last(&self) -> Option<(&str, f64)> {
        self.last.as_ref().map(|(host, at)| (host.as_str(), *at))
    }

    pub fn refused(&self) -> u32 {
        self.refused
    }
}

pub struct Errands {
    timers: Vec<Timer>,
    on_their_way: usize,
    sender: Sender<WebPage>,
    answers: Receiver<WebPage>,
    reply_sender: Sender<WebReply>,
    replies: Receiver<WebReply>,
    activity: Activity,
}

impl Default for Errands {
    fn default() -> Self {
        let (sender, answers) = unbounded();
        let (reply_sender, replies) = unbounded();
        Self { timers: Vec::new(), on_their_way: 0, sender, answers, reply_sender, replies, activity: Activity::default() }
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

pub struct Sending {
    pub call: Call,
    pub told: WebReply,
}

pub fn replied(result: Result<Reply, RequestError>, told: WebReply) -> WebReply {
    match result {
        Ok(Reply { status, headers, body }) => {
            let headers = headers.into_iter().filter(|(name, _)| is_readable_header(name)).collect();
            WebReply { status, headers, body, ..told }
        }
        Err(RequestError::Status(status)) => WebReply { status, ..told },
        Err(RequestError::Transport(why)) => WebReply { failure: Some(why), ..told },
    }
}

impl Errands {
    pub fn wake(&mut self, now: f64, (number, rhythm): (u32, Rhythm), wait: Duration, again: Again) {
        self.forget(number);
        if self.timers.len() < MOST_TIMERS {
            let wait = wait.max(SHORTEST_WAIT).as_secs_f64();
            self.timers.push(Timer { number, at: now + wait, period: (again == Again::Always).then_some(wait), rhythm });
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

    fn is_crowded(&self) -> Option<String> {
        (self.on_their_way >= MOST_AT_ONCE).then(|| format!("{MOST_AT_ONCE} pages are already on their way: wait for one"))
    }

    pub fn pending_count(&self) -> usize {
        self.on_their_way + self.timers.iter().filter(|timer| timer.period.is_none()).count()
    }

    pub fn activity(&self) -> &Activity {
        &self.activity
    }

    pub fn ask(&mut self, address: &str, sent: Option<&str>, network: &Network, now: f64) -> Result<(), String> {
        let is_large = sent.is_some_and(|sent| sent.len() > LARGEST_QUESTION);
        let method = if sent.is_some() { Method::Post } else { Method::Get };
        let trouble = network
            .refusal(method, address)
            .or_else(|| self.is_crowded())
            .or_else(|| is_large.then(|| format!("it sends more than {} KB", LARGEST_QUESTION >> 10)));
        if let Some(why) = trouble {
            self.activity.refuse();
            if self.on_their_way >= MOST_ANSWERS {
                return Ok(());
            }
            self.answer(short(address), Answer::Failed(why.clone()));
            return Err(why);
        }
        self.activity.left(address, now);
        self.on_their_way += 1;
        let (sender, address, sent) = (self.sender.clone(), address.to_owned(), sent.map(str::to_owned));
        platform::task::spawn("plugin-page", async move || {
            let answer = answer(Stranger::default().ask(&address, sent.as_deref(), LARGEST_ANSWER).await);
            let _ = sender.send(WebPage { address, answer });
        });
        Ok(())
    }

    pub fn refuse(&mut self, mut told: WebReply, why: &str) -> Result<(), String> {
        self.activity.refuse();
        if self.on_their_way >= MOST_ANSWERS {
            return Ok(());
        }
        self.on_their_way += 1;
        told.address = short(&told.address).to_owned();
        told.tag = short(&told.tag).to_owned();
        let _ = self.reply_sender.send(WebReply { failure: Some(why.to_owned()), ..told });
        Err(why.to_owned())
    }

    pub fn send(&mut self, sending: Sending, now: f64) -> Result<(), String> {
        if let Some(why) = self.is_crowded() {
            return self.refuse(sending.told, &why);
        }
        self.activity.left(&sending.told.address, now);
        self.on_their_way += 1;
        let sender = self.reply_sender.clone();
        platform::task::spawn("plugin-request", async move || {
            let result = Stranger::default().request(&sending.call, LARGEST_ANSWER).await;
            let _ = sender.send(replied(result, sending.told));
        });
        Ok(())
    }

    pub fn due(&mut self, now: f64) -> Vec<(u32, Rhythm)> {
        let mut ready = Vec::new();
        self.timers.retain_mut(|timer| {
            if now < timer.at {
                return true;
            }
            ready.push((timer.number, timer.rhythm));
            timer.period.is_some_and(|period| {
                timer.at = now + period;
                true
            })
        });
        ready
    }

    pub fn pages(&mut self) -> Vec<WebPage> {
        let pages: Vec<WebPage> = self.answers.try_iter().collect();
        self.on_their_way = self.on_their_way.saturating_sub(pages.len());
        pages
    }

    pub fn replies(&mut self) -> Vec<WebReply> {
        let replies: Vec<WebReply> = self.replies.try_iter().collect();
        self.on_their_way = self.on_their_way.saturating_sub(replies.len());
        replies
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(methods: &[Method]) -> Network {
        Network::declared(vec!["example.com".to_owned()], methods.to_vec(), Vec::new())
    }

    #[test]
    fn only_the_declared_hosts_are_asked() {
        let network = reading(&[]);
        let refusal = |address: &str| network.refusal(Method::Get, address);
        for address in ["https://example.com", "https://example.com/a?b=c#d", "https://example.com?x"] {
            assert!(refusal(address).is_none(), "{address}");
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
            assert!(refusal(address).is_some(), "{address}");
        }
        assert!(Network::default().refusal(Method::Get, "https://example.com").is_some());
    }

    #[test]
    fn a_page_is_only_sent_something_when_the_web_lets_it_send() {
        let mut errands = Errands::default();
        let why = errands.ask("https://example.com", Some("{}"), &reading(&[Method::Get]), 0.0).expect_err("it only reads");
        assert_eq!(why, "write methods = [\"GET\", \"POST\"] in the web of Cargo.toml");
        let why = errands.ask("https://example.com", None, &reading(&[Method::Delete]), 0.0).expect_err("it only deletes");
        assert!(why.contains("[\"GET\", \"DELETE\"]"), "{why}");
        assert!(errands.pages().iter().all(|page| matches!(page.answer, Answer::Failed(_))), "the plugin hears why");
        assert_eq!(errands.refuse(WebReply::default(), "no"), Err("no".to_owned()));
        assert_eq!((errands.activity().count(), errands.activity().refused()), (0, 3));
    }

    #[test]
    fn the_requests_that_leave_are_counted_by_host() {
        let mut activity = Activity::default();
        for (address, now) in [("https://example.com/api/a", 1.0), ("https://api.example.com/b", 2.0), ("https://example.com/c", 3.0)] {
            activity.left(address, now);
        }
        activity.left("not an address", 4.0);
        let hosts = [("example.com".to_owned(), 2), ("api.example.com".to_owned(), 1)];
        assert_eq!((activity.count(), activity.hosts(), activity.last()), (3, hosts.as_slice(), Some(("example.com", 3.0))));
    }

    #[test]
    fn timers_run_once_or_go_on_until_they_are_forgotten() {
        let mut errands = Errands::default();
        let second = Duration::from_secs(1);
        errands.wake(0.0, (1, Rhythm::Once), second, Again::Once);
        errands.wake(0.0, (2, Rhythm::Automated), second, Again::Always);
        let (once, again) = ((1, Rhythm::Once), (2, Rhythm::Automated));
        assert_eq!((errands.due(0.9), errands.due(1.0), errands.due(2.0)), (vec![], vec![once, again], vec![again]));
        errands.forget(2);
        assert!(errands.due(9.0).is_empty());
        (0..200).for_each(|number| errands.wake(9.0, (number, Rhythm::Repeated), second, Again::Always));
        assert_eq!(errands.timers.len(), MOST_TIMERS);
    }

    #[test]
    fn a_page_that_cannot_be_asked_for_is_answered_too() {
        let mut errands = Errands::default();
        let why = errands.ask("https://example.com", None, &Network::default(), 0.0).expect_err("it declares no hosts");
        assert!(why.starts_with("write web = { hosts = [\"example.com\"] }"), "{why}");
        let pages = errands.pages();
        assert!(matches!(&pages[..], [WebPage { address, answer: Answer::Failed(_) }] if address == "https://example.com"));
        assert_eq!((errands.on_their_way, errands.pages().len()), (0, 0));
    }

    #[test]
    fn a_flood_of_wrong_addresses_does_not_fill_the_memory() {
        let mut errands = Errands::default();
        let long = "ñ".repeat(100_000);
        (0..1_000).for_each(|_| drop(errands.ask(&long, None, &Network::default(), 0.0)));
        let told = (0..1_000)
            .filter(|_| errands.refuse(WebReply { address: long.clone(), tag: long.clone(), ..WebReply::default() }, "no").is_err());
        assert_eq!(told.count(), 0, "past the answers that wait, a refusal is neither told nor written in the log");
        let kept: usize = errands.pages().iter().map(|page| page.address.len()).sum();
        let replied: usize = errands.replies().iter().map(|reply| reply.address.len() + reply.tag.len()).sum();
        assert!(kept + replied <= MOST_ANSWERS * LONGEST_ADDRESS * 2, "{kept} and {replied} bytes");
    }

    #[test]
    fn a_reply_shows_only_what_a_plugin_may_read() {
        let told = WebReply { address: "https://example.com/log".into(), tag: "t".into(), ..WebReply::default() };
        let headers = vec![("retry-after".into(), "2".into()), ("set-cookie".into(), "a=b".into())];
        let reply = replied(Ok(Reply { status: 429, headers, body: b"slow".to_vec() }), told.clone());
        assert_eq!((reply.status, reply.headers.len(), reply.header("Retry-After")), (429, 1, Some("2")));
        assert_eq!(
            (reply.address.as_str(), reply.tag.as_str(), reply.body.as_slice()),
            ("https://example.com/log", "t", b"slow".as_slice())
        );
        let failed = replied(Err(RequestError::Transport("no answer".into())), told);
        assert_eq!((failed.status, failed.failure.as_deref()), (0, Some("no answer")));
    }
}
