use platform::update::Version;

use super::controls::{Access, Button, Choice, Control, Line};
use super::lines::{setting, strings};
use super::place::Section;
use super::texts::UpdateTexts;
use crate::content::dates;
use crate::content::localization::Params;
use crate::engine::options::{DownloadConsent, LookTime, Switch, Updates};
use crate::host::State;
use crate::modules::client_update::Status;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateState {
    pub status: Status,
    pub kept: Option<Version>,
}

impl UpdateState {
    pub fn of(state: &State) -> Self {
        Self { status: state.updates.status(), kept: state.updates.kept_version() }
    }
}

fn line(title: impl Into<String>, detail: impl Into<String>, control: Control, access: Access) -> Line {
    Line::Setting { title: title.into(), detail: detail.into(), control, access }
}

fn button(button: Button, label: &'static str) -> Control {
    Control::Button { button, label }
}

fn news(texts: &UpdateTexts, status: Status) -> Option<(String, Control)> {
    let about = |text: &str, version: Version| text.fill_param("version", &version.to_string());
    let see = button(Button::ShowUpdate, texts.see);
    Some(match status {
        Status::Unknown => return None,
        Status::Looking => (texts.looking.into(), Control::None),
        Status::UpToDate => (texts.up_to_date.into(), Control::None),
        Status::LookFailed => (texts.look_failed.into(), Control::None),
        Status::Installing => (texts.installing.into(), Control::None),
        Status::Available(version) => (about(texts.available, version), see),
        Status::Downloading(version, percent) => (about(texts.downloading, version).fill_param("percent", &percent.to_string()), see),
        Status::Ready(version) => (about(texts.ready, version), see),
        Status::OnClose(version) => (about(texts.on_close, version), see),
    })
}

pub fn lines(texts: &UpdateTexts, updates: &Updates, state: UpdateState) -> Vec<Line> {
    let mut lines = vec![line(texts.installed, env!("CARGO_PKG_VERSION"), Control::None, Access::Open)];
    if let Some((detail, control)) = news(texts, state.status) {
        lines.push(line(texts.news, detail, control, Access::Open));
    }
    let looked = updates.looked_ms.map_or_else(|| texts.never_looked.into(), |ms| texts.looked.fill_param("date", &dates::day(ms)));
    let can_look = updates.look != LookTime::Never && state.status != Status::Looking;
    lines.push(line(texts.look_now, looked, button(Button::LookForUpdates, texts.look_button), Access::open_if(can_look)));
    if let Some(version) = updates.skipped {
        lines.push(line(texts.skipped, version.to_string(), button(Button::OfferAgain, texts.offer_again), Access::Open));
    }
    let menu = |choice, items: &[&str], selected| Control::Menu { choice, items: strings(items), selected };
    let look = LookTime::CHOICES.iter().position(|&look| look == updates.look).unwrap_or_default();
    let download = usize::from(updates.download == DownloadConsent::Automatic);
    lines.extend([
        Line::Section(Section::Options, texts.options),
        setting(texts.look, menu(Choice::UpdateLook, &texts.look_choices, look)),
        setting(texts.download, menu(Choice::UpdateDownload, &texts.download_choices, download)),
        setting(texts.install, Control::None),
        Line::Section(Section::Previous, texts.previous),
        setting(texts.keep, Control::Switch { switch: Switch::KeepPrevious, on: updates.keep_previous }),
    ]);
    if let Some(version) = state.kept {
        let title = texts.go_back.fill_param("version", &version.to_string());
        lines.push(line(title, "", button(Button::GoBack, texts.go_back_button), Access::Open));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::super::texts;
    use super::*;

    const VERSION: Version = Version::new(9, 8, 7);

    fn controls(updates: Updates, state: UpdateState) -> Vec<(Control, Access)> {
        let lines = lines(texts::for_hotel(None).updates, &updates, state);
        let settings = lines.into_iter().filter_map(|line| match line {
            Line::Setting { control, access, .. } => Some((control, access)),
            Line::Section(..) => None,
        });
        settings.filter(|(control, _)| *control != Control::None).collect()
    }

    fn has(controls: &[(Control, Access)], wanted: Button, access: Access) -> bool {
        controls.iter().any(|(control, at)| matches!(control, Control::Button { button, .. } if *button == wanted) && *at == access)
    }

    #[test]
    fn every_decision_has_its_control() {
        let controls = controls(Updates::default(), UpdateState::default());
        assert!(matches!(controls[1], (Control::Menu { choice: Choice::UpdateLook, selected: 0, .. }, Access::Open)));
        assert!(matches!(controls[2], (Control::Menu { choice: Choice::UpdateDownload, selected: 0, .. }, Access::Open)));
        assert!(matches!(controls[3], (Control::Switch { switch: Switch::KeepPrevious, on: true }, Access::Open)));
    }

    #[test]
    fn with_updates_off_the_button_is_locked() {
        let off = Updates { look: LookTime::Never, ..Updates::default() };
        assert!(has(&controls(off, UpdateState::default()), Button::LookForUpdates, Access::Locked));
        assert!(has(&controls(Updates::default(), UpdateState::default()), Button::LookForUpdates, Access::Open));
    }

    #[test]
    fn what_is_waiting_can_be_seen_undone_and_offered_again() {
        let updates = Updates { skipped: Some(VERSION), ..Updates::default() };
        let controls = controls(updates, UpdateState { status: Status::OnClose(VERSION), kept: Some(VERSION) });
        for wanted in [Button::ShowUpdate, Button::GoBack, Button::OfferAgain] {
            assert!(has(&controls, wanted, Access::Open), "{wanted:?}");
        }
    }
}
