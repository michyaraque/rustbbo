use std::path::Path;

use platform::update::{Record, Version};

use super::machine::{Choice, Problem, Prompt};
use super::release::{Obstacle, Release};
use super::texts::Texts;
use super::workshop::Workshop;
use crate::content::localization::Params;

const NOTICE: &str = "update_notice";
const DETAILS: &str = "update_details";
const PROGRESS: &str = "update_progress";
const QUESTION: &str = "update_question";
const INSTALL: &str = "update_install";
const WORKING: &str = "update_working";
const MEGABYTE: usize = 1_000_000;

pub const BAR: &str = "bar";
pub const BAR_FILL: &str = "bar_fill";

type Captions = Vec<(&'static str, String)>;

pub struct Dialog {
    pub view: &'static str,
    pub captions: Captions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Top,
    Middle,
}

impl Dialog {
    pub fn place(&self) -> Place {
        if matches!(self.view, NOTICE | PROGRESS) { Place::Top } else { Place::Middle }
    }
}

pub fn choice(path: &[String]) -> Option<Choice> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "no" | "header_button_close" => Some(Choice::No),
        "other" => Some(Choice::Other),
        "yes" => Some(Choice::Yes),
        _ => None,
    })
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn megabytes(bytes: usize) -> String {
    bytes.div_ceil(MEGABYTE).to_string()
}

pub struct Writer<'a> {
    pub texts: &'static Texts,
    pub shop: &'a Workshop,
    pub keep_previous: bool,
}

impl Writer<'_> {
    fn named(&self, text: &str, new: Version) -> String {
        text.fill_param("new", &new.to_string()).fill_param("current", &self.shop.running.to_string())
    }

    fn files(&self) -> (String, String) {
        self.shop.files().map(|(executable, previous)| (file_name(executable), file_name(previous))).unwrap_or_default()
    }

    fn dialog(&self, view: &'static str, headline: String, detail: String, buttons: &[(&'static str, &'static str)]) -> Dialog {
        let mut captions = vec![("update_frame", self.texts.title.to_string()), ("headline", headline), ("detail", detail)];
        captions.extend(buttons.iter().map(|(name, label)| (*name, label.to_string())));
        Dialog { view, captions }
    }

    pub fn write(&self, prompt: &Prompt) -> Dialog {
        let texts = self.texts;
        match prompt {
            Prompt::Available(release) => {
                let detail = self.named(texts.available_detail, release.version);
                self.dialog(NOTICE, texts.available.into(), detail, &[("no", texts.later), ("yes", texts.see)])
            }
            Prompt::Details(release) => self.details(release),
            Prompt::Progress(version) => {
                let detail = texts.source.fill_param("host", self.shop.source.host());
                self.dialog(PROGRESS, self.named(texts.downloading, *version), detail, &[("no", texts.cancel)])
            }
            Prompt::Ready(version) => {
                let buttons = [("no", texts.later), ("yes", texts.choose_install)];
                self.dialog(NOTICE, self.named(texts.ready, *version), texts.ready_detail.into(), &buttons)
            }
            Prompt::Install(version) => self.install(*version),
            Prompt::Working => self.dialog(WORKING, texts.working.into(), texts.working_detail.into(), &[]),
            Prompt::Problem(problem) => {
                self.dialog(QUESTION, texts.problem.into(), self.problem(problem), &[("no", texts.close), ("yes", texts.web_page)])
            }
            Prompt::GoBack(record) => self.back(record, texts.back, texts.back_detail),
            Prompt::BadStart(record) => self.back(record, texts.bad_start, texts.bad_start_detail),
        }
    }

    fn details(&self, release: &Release) -> Dialog {
        let texts = self.texts;
        let detail = match &release.archive {
            Ok(archive) => {
                let size = texts.size.fill_param("size", &megabytes(archive.size));
                format!("{size} · {}", texts.source.fill_param("host", self.shop.source.host()))
            }
            Err(Obstacle::NotSigned) => texts.unsigned.into(),
            Err(Obstacle::NoPackage) => texts.no_package.into(),
        };
        let yes = if release.archive.is_ok() { texts.download } else { texts.web_page };
        let buttons = [("no", texts.not_now), ("other", texts.skip), ("yes", yes)];
        let mut dialog = self.dialog(DETAILS, self.named(texts.details, release.version), detail, &buttons);
        let notes = if release.notes.is_empty() { texts.no_notes.into() } else { release.notes.clone() };
        let versions = self.named(texts.versions, release.version);
        dialog.captions.extend([("versions", versions), ("notes_title", texts.notes.into()), ("notes", notes)]);
        dialog
    }

    fn install(&self, version: Version) -> Dialog {
        let texts = self.texts;
        let (file, previous) = self.files();
        let what = self.named(texts.install_what, version).fill_param("file", &file);
        let kept = if self.keep_previous { texts.install_kept } else { texts.install_trial };
        let buttons = [("no", texts.not_now), ("other", texts.on_close), ("yes", texts.install_now)];
        let mut dialog = self.dialog(INSTALL, self.named(texts.install, version), what, &buttons);
        dialog.captions.push(("kept", kept.fill_param("previous", &previous)));
        dialog
    }

    fn back(&self, record: &Record, headline: &str, detail: &str) -> Dialog {
        let (file, _) = self.files();
        let fill = |text: &str| {
            text.fill_param("old", &record.previous.to_string()).fill_param("new", &record.version.to_string()).fill_param("file", &file)
        };
        self.dialog(QUESTION, fill(headline), fill(detail), &[("no", self.texts.stay), ("yes", self.texts.go_back)])
    }

    fn problem(&self, problem: &Problem) -> String {
        let texts = self.texts;
        match problem {
            Problem::Network => texts.network,
            Problem::Damaged => texts.damaged,
            Problem::NotSigned => texts.not_signed,
            Problem::ReadOnly => texts.read_only,
            Problem::Busy => texts.busy,
            Problem::AlreadyReplaced => texts.replaced,
            Problem::Unusable => texts.unusable,
            Problem::Files => texts.files,
            Problem::NotRestored { left_in } => return texts.not_restored.fill_param("file", left_in),
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use platform::update::Trial;

    use super::super::release::Archive;
    use super::super::{source, texts};
    use super::*;

    const NEW: Version = Version::new(99, 3, 0);

    fn text(prompt: &Prompt, keep_previous: bool) -> (Dialog, String) {
        let shop = Workshop::open(&[], None).expect("the running version");
        let dialog = Writer { texts: texts::for_hotel(None), shop: &shop, keep_previous }.write(prompt);
        let text = dialog.captions.iter().map(|(_, caption)| caption.as_str()).collect::<Vec<_>>().join("\n");
        (dialog, text)
    }

    fn release(archive: Result<Archive, Obstacle>) -> Release {
        Release { version: NEW, notes: "One thing".into(), archive }
    }

    #[test]
    fn before_downloading_it_says_what_and_from_where() {
        let archive = Archive { name: "a.zip".into(), size: 13_257_877, sha256: String::new() };
        let (_, text) = text(&Prompt::Details(release(Ok(archive))), true);
        for part in ["99.3.0", source::CURRENT_VERSION, "14 MB", "github.com", "One thing", "Not now", "Download"] {
            assert!(text.contains(part), "{part} is missing: {text}");
        }
    }

    #[test]
    fn a_release_that_cannot_be_checked_has_no_download_button() {
        for obstacle in [Obstacle::NotSigned, Obstacle::NoPackage] {
            let (dialog, _) = text(&Prompt::Details(release(Err(obstacle))), true);
            let yes = dialog.captions.iter().find(|(name, _)| *name == "yes").map(|(_, label)| label.as_str());
            assert_eq!(yes, Some("Open the web page"));
        }
    }

    #[test]
    fn before_installing_it_names_the_files_and_the_restart() {
        let shop = Workshop::open(&[], None).expect("the running version");
        let (executable, previous) = shop.files().map(|(a, b)| (file_name(a), file_name(b))).expect("the running file");
        for keep_previous in [true, false] {
            let (_, text) = text(&Prompt::Install(NEW), keep_previous);
            for part in [executable.as_str(), &previous, "closes and opens again", "Not now"] {
                assert!(text.contains(part), "{part} is missing: {text}");
            }
        }
    }

    #[test]
    fn every_question_can_be_refused() {
        let record = Record { version: NEW, previous: Version::new(1, 0, 0), trial: Trial::Started };
        let release = || release(Err(Obstacle::NotSigned));
        let prompts = [
            Prompt::Available(release()),
            Prompt::Details(release()),
            Prompt::Progress(NEW),
            Prompt::Ready(NEW),
            Prompt::Install(NEW),
            Prompt::Problem(Problem::Busy),
            Prompt::GoBack(record),
            Prompt::BadStart(record),
        ];
        for prompt in prompts {
            assert!(text(&prompt, true).0.captions.iter().any(|(name, label)| *name == "no" && !label.is_empty()), "{prompt:?}");
        }
    }

    #[test]
    fn closing_a_window_means_no() {
        let path = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(choice(&path(&["update_frame", "header_button_close"])), Some(Choice::No));
        assert_eq!(choice(&path(&["update_frame", "footer", "no"])), Some(Choice::No));
        assert_eq!(choice(&path(&["update_frame", "footer", "other"])), Some(Choice::Other));
        assert_eq!(choice(&path(&["update_frame", "footer", "yes"])), Some(Choice::Yes));
        assert_eq!(choice(&path(&["update_frame", "detail"])), None);
    }
}
