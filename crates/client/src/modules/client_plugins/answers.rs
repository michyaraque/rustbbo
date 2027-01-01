use plugins::events::EventKind;

pub const PATIENCE: f64 = 30.0;
const PATIENCE_IN_LINE: f64 = 300.0;

#[derive(Debug, Clone, PartialEq)]
struct Waiting {
    plugin: String,
    kind: EventKind,
    about: i32,
    until: f64,
}

#[derive(Debug, Default)]
pub struct Answers(Vec<Waiting>);

impl Answers {
    pub fn wait(&mut self, plugin: &str, kind: EventKind, about: i32, now: f64) {
        let patience = if kind == EventKind::WiredBox { PATIENCE_IN_LINE } else { PATIENCE };
        self.wait_until(plugin, kind, about, now, now + patience);
    }

    pub fn wait_for_user(&mut self, plugin: &str, kind: EventKind, about: i32, now: f64) {
        self.wait_until(plugin, kind, about, now, f64::INFINITY);
    }

    fn wait_until(&mut self, plugin: &str, kind: EventKind, about: i32, now: f64, until: f64) {
        self.0.retain(|waiting| waiting.until > now && !(waiting.plugin == plugin && (waiting.kind, waiting.about) == (kind, about)));
        self.0.push(Waiting { plugin: plugin.to_owned(), kind, about, until });
    }

    pub fn is_waited(&self, kind: EventKind) -> bool {
        self.0.iter().any(|waiting| waiting.kind == kind)
    }

    pub fn waited(&self, kind: EventKind) -> Vec<i32> {
        self.0.iter().filter(|waiting| waiting.kind == kind).map(|waiting| waiting.about).collect()
    }

    pub fn is_any_waited(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn arrived(&mut self, kind: EventKind, about: i32, now: f64) -> Vec<String> {
        let fits = |waiting: &mut Waiting| (waiting.kind, waiting.about) == (kind, about);
        self.0.extract_if(.., fits).filter(|waiting| waiting.until > now).map(|waiting| waiting.plugin).collect()
    }

    pub fn count(&self, plugin: &str) -> usize {
        self.0.iter().filter(|waiting| waiting.plugin == plugin).count()
    }

    pub fn forget(&mut self, plugin: &str) {
        self.0.retain(|waiting| waiting.plugin != plugin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_goes_once_to_each_one_who_asked_for_it() {
        let mut answers = Answers::default();
        for plugin in ["birds", "birds", "clocks", "late"] {
            answers.wait(plugin, EventKind::Chat, 7, if plugin == "late" { 10.0 } else { 20.0 });
        }
        answers.wait("birds", EventKind::Chat, 8, 20.0);
        assert!(answers.is_waited(EventKind::Chat) && !answers.is_waited(EventKind::Walk));
        assert_eq!(answers.arrived(EventKind::Chat, 7, 45.0), ["birds", "clocks"]);
        assert!(answers.arrived(EventKind::Chat, 7, 45.0).is_empty());
        answers.forget("birds");
        assert!(!answers.is_waited(EventKind::Chat));
    }
}
