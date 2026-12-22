use std::collections::VecDeque;
use std::path::PathBuf;

use crossbeam_channel::{Receiver, Sender, unbounded};
use platform::task;

use super::language::Pair;
use super::models::Models;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(pub u32);

pub enum Job {
    Load(Pair),
    Translate { ticket: Ticket, pair: Pair, text: String, urgent: bool },
}

impl Job {
    fn urgent(&self) -> bool {
        matches!(self, Job::Translate { urgent: true, .. })
    }
}

fn next(queue: &mut VecDeque<Job>) -> Option<Job> {
    match queue.iter().position(Job::urgent) {
        Some(at) => queue.remove(at),
        None => queue.pop_front(),
    }
}

pub enum Done {
    Loaded(Pair),
    Failed { pair: Pair, ticket: Option<Ticket>, error: String },
    Translated { ticket: Ticket, pair: Pair, source: String, text: String },
}

pub struct Worker {
    jobs: async_channel::Sender<Job>,
    done: Receiver<Done>,
}

impl Worker {
    pub fn spawn(models: PathBuf) -> Worker {
        let (jobs, inbox) = async_channel::unbounded();
        let (outbox, done) = unbounded();
        task::spawn("translation", async move || run(Models::new(models), &inbox, &outbox).await);
        Worker { jobs, done }
    }

    pub fn send(&self, job: Job) {
        let _ = self.jobs.try_send(job);
    }

    pub fn poll(&self) -> Option<Done> {
        self.done.try_recv().ok()
    }
}

async fn run(mut models: Models, inbox: &async_channel::Receiver<Job>, outbox: &Sender<Done>) {
    let mut queue = VecDeque::new();
    loop {
        if queue.is_empty() {
            match inbox.recv().await {
                Ok(job) => queue.push_back(job),
                Err(_) => return,
            }
        }
        queue.extend(std::iter::from_fn(|| inbox.try_recv().ok()));
        let Some(job) = next(&mut queue) else { continue };
        let done = match job {
            Job::Load(pair) => match models.load(pair) {
                Ok(()) => Done::Loaded(pair),
                Err(error) => Done::Failed { pair, ticket: None, error },
            },
            Job::Translate { ticket, pair, text, .. } => match models.translate(pair, &text) {
                Ok(translated) => Done::Translated { ticket, pair, source: text, text: translated },
                Err(error) => Done::Failed { pair, ticket: Some(ticket), error },
            },
        };
        if outbox.send(done).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game_chat::translate::engine::Language;

    #[test]
    fn what_the_user_sends_jumps_the_queue() {
        let pair = Pair::new(Language::Spanish, Language::French).unwrap();
        let job = |n, urgent| Job::Translate { ticket: Ticket(n), pair, text: String::new(), urgent };
        let mut queue = VecDeque::from([Job::Load(pair), job(1, false), job(2, false), job(3, true)]);
        let order: Vec<_> = std::iter::from_fn(|| next(&mut queue))
            .map(|j| match j {
                Job::Load(_) => 0,
                Job::Translate { ticket, .. } => ticket.0,
            })
            .collect();
        assert_eq!(order, vec![3, 0, 1, 2]);
    }
}
