use plugins::color::Color;
use plugins::windows::{Page, ScreenPart};
use ui::window::Look;

use crate::host::{HiddenParts, HudPart, LockedWindow, State, UnlockedWindows};

const FULL: u8 = 100;
const LEAST_WINDOW: u8 = 20;
const SLOWEST: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChange {
    WindowColor(Option<Color>),
    WindowOpacity(u8),
    HeaderColor(Option<Color>),
    BarColor(Option<Color>),
    BarOpacity(u8),
    LimitFps(Option<u32>),
    Hide(ScreenPart),
    Show(ScreenPart),
    Unlock(Page),
    Lock(Page),
}

fn part_of(part: ScreenPart) -> HudPart {
    match part {
        ScreenPart::RoomTools => HudPart::RoomTools,
        ScreenPart::Side => HudPart::Side,
        ScreenPart::Friends => HudPart::Friends,
        ScreenPart::Bar => HudPart::Bar,
        ScreenPart::IgnoredMark => HudPart::IgnoredMark,
        _ => HudPart::Info,
    }
}

fn locked(page: Page) -> Option<LockedWindow> {
    Some(match page {
        Page::UserList => LockedWindow::UserList,
        Page::FurniList => LockedWindow::FurniList,
        Page::FloorEditor => LockedWindow::FloorEditor,
        Page::Camera => LockedWindow::Camera,
        Page::WiredMenu => LockedWindow::WiredMenu,
        _ => return None,
    })
}

#[derive(Default)]
pub struct Themes(Vec<(String, Looks)>);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Looks {
    window: Look,
    header: Option<u32>,
    bar: Look,
    hidden: HiddenParts,
    unlocked: UnlockedWindows,
    most_fps: Option<u32>,
}

fn over(below: Look, above: Look) -> Look {
    Look { color: above.color.or(below.color), transparency: if above.transparency > 0 { above.transparency } else { below.transparency } }
}

impl Themes {
    pub fn add(&mut self, state: &mut State, plugin: &str, change: ThemeChange) {
        let at = self.0.iter().position(|(owner, _)| owner == plugin).unwrap_or_else(|| {
            self.0.push((plugin.to_owned(), Looks::default()));
            self.0.len() - 1
        });
        let looks = &mut self.0[at].1;
        match change {
            ThemeChange::WindowColor(color) => looks.window.color = color.map(Color::number),
            ThemeChange::WindowOpacity(percent) => looks.window.transparency = FULL - percent.clamp(LEAST_WINDOW, FULL),
            ThemeChange::HeaderColor(color) => looks.header = color.map(Color::number),
            ThemeChange::BarColor(color) => looks.bar.color = color.map(Color::number),
            ThemeChange::BarOpacity(percent) => looks.bar.transparency = FULL - percent.min(FULL),
            ThemeChange::LimitFps(fps) => looks.most_fps = fps.map(|fps| fps.max(SLOWEST)),
            ThemeChange::Hide(part) => looks.hidden.hide(part_of(part)),
            ThemeChange::Show(part) => looks.hidden.show(part_of(part)),
            ThemeChange::Unlock(page) => locked(page).into_iter().for_each(|window| looks.unlocked.unlock(window)),
            ThemeChange::Lock(page) => locked(page).into_iter().for_each(|window| looks.unlocked.lock(window)),
        }
        self.apply(state);
    }

    pub fn forget(&mut self, state: &mut State, plugin: &str) {
        let before = self.0.len();
        self.0.retain(|(owner, _)| owner != plugin);
        if self.0.len() != before {
            self.apply(state);
        }
    }

    fn apply(&self, state: &mut State) {
        let looks = self.looks();
        (state.ui.look, state.ui.header, state.additions.bar) = (looks.window, looks.header, looks.bar);
        state.screen.most_fps = looks.most_fps;
        state.unlocked_windows = looks.unlocked;
        state.hide_parts(looks.hidden);
    }

    fn looks(&self) -> Looks {
        self.0.iter().fold(Looks::default(), |below, (_, above)| Looks {
            window: over(below.window, above.window),
            header: above.header.or(below.header),
            bar: over(below.bar, above.bar),
            hidden: below.hidden.with(above.hidden),
            unlocked: below.unlocked.with(above.unlocked),
            most_fps: below.most_fps.into_iter().chain(above.most_fps).min(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_plugin_wins_and_the_others_come_back() {
        let look = |color, transparency| Looks { window: Look { color, transparency }, ..Looks::default() };
        let mut paints = Themes(vec![("a".into(), look(Some(1), 40)), ("b".into(), look(Some(2), 0))]);
        assert_eq!(paints.looks(), look(Some(2), 40));
        paints.0.pop();
        assert_eq!(paints.looks(), look(Some(1), 40));
    }

    #[test]
    fn the_header_is_given_back_when_the_plugin_goes() {
        let headed = |color| Looks { header: color, ..Looks::default() };
        let mut paints = Themes(vec![("a".into(), headed(Some(1))), ("b".into(), headed(Some(2))), ("c".into(), headed(None))]);
        assert_eq!(paints.looks().header, Some(2));
        paints.0.remove(1);
        assert_eq!(paints.looks().header, Some(1));
        paints.0.clear();
        assert_eq!(paints.looks().header, None);
    }

    #[test]
    fn the_slowest_pace_wins() {
        let paced = |fps| Looks { most_fps: fps, ..Looks::default() };
        let mut paints = Themes(vec![("a".into(), paced(Some(30))), ("b".into(), paced(Some(15))), ("c".into(), paced(None))]);
        assert_eq!(paints.looks().most_fps, Some(15));
        paints.0.remove(1);
        assert_eq!(paints.looks().most_fps, Some(30));
    }

    #[test]
    fn a_window_is_locked_again_when_its_plugin_goes() {
        let mut engine = crate::engine::Engine::new(Default::default(), |_| {});
        let (state, mut themes) = (&mut engine.state, Themes::default());
        themes.add(state, "a", ThemeChange::Unlock(Page::FurniList));
        themes.add(state, "a", ThemeChange::Unlock(Page::Inventory));
        assert!(state.unlocked_windows.contains(LockedWindow::FurniList) && !state.unlocked_windows.contains(LockedWindow::UserList));
        themes.forget(state, "a");
        assert!(!state.unlocked_windows.contains(LockedWindow::FurniList));
    }
}
