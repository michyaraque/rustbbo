use plugins::color::Color;
use plugins::events::EventKind;
use plugins::ui::Ui;

use super::cues::{Source, source};
use super::diary::{Diary, Effort, Entry, Topic};
use crate::modules::client_demo::rehearsal::Cue;

const HEIGHT: u32 = 230;
const MOST_LINES: usize = 60;
const SLOW_MILLIS: f64 = 5.0;

/// A plugin, as the developer window shows it.
pub struct Report {
    pub id: String,
    pub version: String,
    pub heard: Vec<EventKind>,
    pub fault: Option<String>,
    pub memory: usize,
    pub effort: Effort,
}

/// What the author asked for in the developer window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Rehearse(String),
    Catalogue,
}

/// The developer window: it is drawn with the same tools as the windows of the plugins.
pub struct Panel {
    filter: String,
    shown: [bool; Topic::ALL.len()],
    words: String,
    /// Only the demo hotel can be asked to do things.
    pub is_in_demo: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Self { filter: String::new(), shown: [true; Topic::ALL.len()], words: String::new(), is_in_demo: false }
    }
}

fn millis(took: std::time::Duration) -> f64 {
    took.as_secs_f64() * 1_000.0
}

fn ink(topic: Topic) -> Color {
    match topic {
        Topic::Log => Color::GREEN,
        Topic::Event | Topic::Action => Color::BLUE,
        Topic::Call => Color::GREY,
        Topic::Trouble => Color::RED,
    }
}

fn line(entry: &Entry) -> String {
    let Entry { at, plugin, text, answer, took, times, .. } = entry;
    let times = if *times > 1 { format!("  x{times}") } else { String::new() };
    let answer = if answer.is_empty() { String::new() } else { format!("  >  {answer}") };
    let took = if took.is_zero() { String::new() } else { format!("  ({:.2} ms)", millis(*took)) };
    format!("{at:.1}  {plugin}  {text}{times}{answer}{took}")
}

impl Panel {
    fn passes(&self, entry: &Entry) -> bool {
        let is_wanted = Topic::ALL.iter().zip(self.shown).any(|(topic, is_shown)| *topic == entry.topic && is_shown);
        let wanted = self.filter.to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&wanted);
        is_wanted && (wanted.is_empty() || has(&entry.text) || has(&entry.plugin) || has(&entry.answer))
    }

    pub fn draw(&mut self, ui: &mut Ui, diary: &Diary, reports: &[Report]) -> Option<Request> {
        let mut request = None;
        ui.tab("What happens", |ui| self.happenings(ui, diary));
        if self.is_in_demo {
            ui.tab("Make it happen", |ui| request = self.cues(ui, reports));
        }
        ui.tab("Plugins", |ui| {
            for report in reports {
                ui.group(format!("{} {}", report.id, report.version), |ui| state(ui, report));
            }
            if ui.button("Everything a plugin can name").tip("The sounds, keys, bubbles and the rest, to look for their name").clicked() {
                request = Some(Request::Catalogue);
            }
        });
        request
    }

    fn happenings(&mut self, ui: &mut Ui, diary: &Diary) {
        ui.input("Filter", &mut self.filter).placeholder("part of a name or of a text");
        ui.row(|ui| {
            for (topic, is_shown) in Topic::ALL.iter().zip(&mut self.shown) {
                ui.toggle(topic.name(), is_shown);
            }
        });
        let entries = diary.latest(MOST_LINES, |entry| self.passes(entry));
        ui.list(HEIGHT, |ui| {
            for entry in &entries {
                ui.id(entry.number, |ui| _ = ui.text(line(entry)).small().color(ink(entry.topic)));
            }
            if entries.is_empty() {
                ui.text("Nothing yet: do something, or go to the next tab").small();
            }
        });
        if ui.button("Clear").clicked() {
            diary.clear();
        }
    }

    fn cues(&mut self, ui: &mut Ui, reports: &[Report]) -> Option<Request> {
        let mut heard: Vec<EventKind> = reports.iter().flat_map(|report| report.heard.iter().copied()).collect();
        heard.sort_by_key(|kind| *kind as u32);
        heard.dedup();
        let mut wanted = None;
        ui.group("What your plugins listen to", |ui| {
            for kind in heard {
                ui.id(kind.name(), |ui| match source(kind) {
                    Source::Player(how) => _ = ui.text(format!("{}: {how}", kind.name())).small(),
                    Source::Hotel(cue) => {
                        _ = ui.row(|ui| {
                            ui.text(kind.name()).small();
                            if ui.button(cue.name()).tip(cue.help()).clicked() {
                                wanted = Some(cue);
                            }
                        })
                    }
                });
            }
        });
        ui.input("With these words", &mut self.words).placeholder("Pip hello").tip("What goes after it, as in :try say Pip hello");
        ui.group("Everything the demo hotel can do", |ui| {
            ui.row(|ui| {
                for cue in Cue::ALL {
                    if ui.button(cue.name()).tip(format!("{}: :try {} {}", cue.help(), cue.name(), cue.words())).clicked() {
                        wanted = Some(*cue);
                    }
                }
            });
        });
        wanted.map(|cue| Request::Rehearse(format!("{} {}", cue.name(), self.words)))
    }
}

fn state(ui: &mut Ui, report: &Report) {
    let Report { fault, memory, effort, .. } = report;
    match fault {
        Some(why) => _ = ui.text(format!("Paused: {why}")).color(Color::RED),
        None => _ = ui.text(format!("Running, with {} KB", memory.div_ceil(1024))),
    }
    let (second, longest) = (millis(effort.last_second), millis(effort.longest));
    let text = ui.text(format!("{second:.2} ms in the last second, {longest:.2} ms the longest time")).small();
    if longest > SLOW_MILLIS {
        text.color(Color::RED);
    }
}

#[cfg(test)]
mod tests {
    use plugins::ui::{Kind, Memory, Widget};

    use super::*;

    fn texts(widgets: &[Widget]) -> Vec<String> {
        let own = widgets.iter().filter_map(|widget| if let Kind::Text { text, .. } = &widget.kind { Some(text.clone()) } else { None });
        own.chain(widgets.iter().flat_map(|widget| texts(widget.kind.inside()))).collect()
    }

    #[test]
    fn the_filter_keeps_what_has_its_words() {
        let diary = Diary::default();
        diary.keep();
        diary.log("statue", "walked to 4", 1.0);
        diary.log("clock", "rang", 2.0);
        let mut panel = Panel { filter: "WALK".into(), ..Panel::default() };
        let (mut memory, reports) = (Memory::default(), []);
        let mut drawn = |panel: &mut Panel| texts(&Ui::draw(&mut memory, None, |ui| _ = panel.draw(ui, &diary, &reports)));
        assert_eq!(drawn(&mut panel), ["1.0  statue  walked to 4"]);
        panel.filter.clear();
        assert_eq!(drawn(&mut panel).len(), 2);
        panel.shown[0] = false;
        assert_eq!(drawn(&mut panel).len(), 1);
    }
}
