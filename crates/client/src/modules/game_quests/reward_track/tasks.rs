use proto::messages::{RewardTrack, RewardTrackTask};
use ui::layout::Node;

use super::super::locale::Locale;
use super::super::nodes::{asset, caption, show, text_color};
use super::bar::{Motion, TaskBar};
use super::theme::Theme;
use crate::windows::lists;

const PREMIUM_OFFER: &str = "reward_info_not_premium";
const LIST: &str = "tasks";
const TABS: &str = "tab_selection";
const TAB_PREFIX: &str = "filter_";
const ROW_PREFIX: &str = "task_row_";
const BORDER: &str = "task_border";
const BAR: &str = "loading_bar";
const SELECTED: &str = "selected_view";
const UNSELECTED: &str = "notselected_shape";
const LABEL: &str = "button_text";
const CURSOR_DISABLED: &str = "interactive_cursor_disabled";
const STROKE: &str = "stroke_color";
const OPAQUE: u32 = 0xFF00_0000;
const SELECTED_TEXT: u32 = 0xFF_FF_FF;
const UNSELECTED_TEXT: u32 = 0x44_44_44;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    InProgress,
    Completed,
}

impl Filter {
    const TABS: [(Filter, &'static str); 3] = [
        (Filter::All, "reward_track.tasks.tab.all_tasks"),
        (Filter::InProgress, "reward_track.tasks.tab.in_progress"),
        (Filter::Completed, "reward_track.tasks.tab.completed"),
    ];

    fn accepts(self, task: &RewardTrackTask) -> bool {
        match self {
            Self::All => true,
            Self::InProgress => task.has_progress() && !task.is_complete(),
            Self::Completed => task.is_complete(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Tab(Filter),
    Row(usize),
}

pub fn target(path: &[String]) -> Option<Target> {
    path.iter().find_map(|name| {
        if let Some(index) = name.strip_prefix(TAB_PREFIX) {
            return Filter::TABS.get(index.parse::<usize>().ok()?).map(|(filter, _)| Target::Tab(*filter));
        }
        name.strip_prefix(ROW_PREFIX)?.parse().ok().map(Target::Row)
    })
}

pub fn clear_premium_button(root: &mut Node) -> bool {
    let Some(offer) = root.find_mut(PREMIUM_OFFER) else { return false };
    let Some(button) = offer.find("get_premium_btn").map(|button| button.rect.x) else { return false };
    let Some(tip) = offer.children.iter_mut().find(|child| &*child.kind == "text" && child.rect.x + child.rect.w > button) else { return false };
    tip.rect.w = button - tip.rect.x;
    true
}

pub fn progress_text(task: &RewardTrackTask, required: i32) -> String {
    format!("{} / {required}", task.progress)
}

struct Row {
    bar: TaskBar,
    level: Option<usize>,
}

pub struct TaskList {
    theme: Theme,
    filter: Filter,
    hovered: Option<Target>,
    selected: Option<usize>,
    rows: Vec<Row>,
    border: Option<u32>,
    tab_color: Option<u32>,
    tab_stroke: Option<Box<str>>,
}

fn row_ratio(task: &RewardTrackTask) -> f64 {
    task.active_level().map_or(1.0, |level| task.ratio(level))
}

impl TaskList {
    pub fn new(
        root: &mut Node,
        track: &RewardTrack,
        theme: Theme,
        locale: &Locale,
        icon: impl Fn(&RewardTrackTask) -> String,
        now: f64,
    ) -> Option<Self> {
        let tabs = root.find_mut(TABS)?;
        for (index, (tab, (_, key))) in tabs.children.iter_mut().zip(Filter::TABS).enumerate() {
            tab.name = format!("{TAB_PREFIX}{index}").into();
            caption(tab, LABEL, &locale.get(key, ""));
            if let Some(button) = tab.find_mut(SELECTED) {
                button.vars.insert(CURSOR_DISABLED.into(), "true".into());
                button.tags.push(ui::window::KEEP_STATE.into());
            }
        }
        let shape = tabs.find(UNSELECTED)?;
        let (tab_color, tab_stroke) = (shape.color, shape.vars.get(STROKE).cloned());
        let items = lists::items_mut(root, LIST)?;
        let template = (!items.children.is_empty()).then(|| items.children.remove(0))?;
        let border = template.find(BORDER)?.color;
        let mut rows = Vec::with_capacity(track.tasks.len());
        items.children.clear();
        for (index, task) in track.tasks.iter().enumerate() {
            let mut node = template.clone();
            node.name = format!("{ROW_PREFIX}{index}").into();
            let key = |part: &str| locale.key(&format!("reward_track.{}.task.{}.{part}", track.id, task.id));
            caption(&mut node, "task_name", &key("name"));
            caption(&mut node, "task_description", &key("desc"));
            asset(&mut node, "task_image", &icon(task));
            rows.push(Row { bar: TaskBar::new(node.find(BAR)?, row_ratio(task), now), level: task.active_level_index() });
            items.children.push(node);
        }
        let mut list = Self { theme, filter: Filter::default(), hovered: None, selected: None, rows, border, tab_color, tab_stroke };
        for (index, task) in track.tasks.iter().enumerate() {
            list.show_progress(root, index, task);
        }
        list.show_completion(root, track, locale);
        list.show_premium(root, track);
        list.show_tabs(root);
        list.apply_filter(root, track);
        Some(list)
    }

    fn row(root: &mut Node, index: usize) -> Option<&mut Node> {
        lists::items_mut(root, LIST)?.children.get_mut(index)
    }

    fn show_progress(&self, root: &mut Node, index: usize, task: &RewardTrackTask) {
        let (Some(row), Some(node)) = (self.rows.get(index), Self::row(root, index)) else { return };
        if let Some(level) = task.active_level() {
            caption(node, "task_progress_txt", &progress_text(task, level.required));
            caption(node, "track_reward_txt", &level.points.to_string());
        }
        if let Some(container) = node.find_mut(BAR) {
            row.bar.render(container);
        }
    }

    fn show_completion(&self, root: &mut Node, track: &RewardTrack, locale: &Locale) {
        let (done, total) = (track.completed_tasks().to_string(), track.tasks.len().to_string());
        caption(root, "tasks_completion_txt", &locale.with("reward_track.tasks.progress", "", &[("progress", &done), ("total", &total)]));
    }

    pub fn show_premium(&self, root: &mut Node, track: &RewardTrack) {
        let offered = track.premium_offer.is_some() && !track.premium;
        show(root, "reward_info", !offered);
        show(root, PREMIUM_OFFER, offered);
    }

    fn show_tabs(&self, root: &mut Node) {
        let Some(tabs) = root.find_mut(TABS) else { return };
        for (tab, (filter, _)) in tabs.children.iter_mut().zip(Filter::TABS) {
            let active = filter == self.filter;
            let hovered = !active && self.hovered == Some(Target::Tab(filter));
            tab.vars.insert(CURSOR_DISABLED.into(), if active { "true" } else { "false" }.into());
            show(tab, SELECTED, active);
            if let Some(shape) = tab.find_mut(UNSELECTED) {
                shape.visible = !active;
                shape.color = if hovered { Some(self.theme.light) } else { self.tab_color };
                let stroke = if hovered { Some(format!("{:#x}", OPAQUE | self.theme.dark).into()) } else { self.tab_stroke.clone() };
                if let Some(stroke) = stroke {
                    shape.vars.insert(STROKE.into(), stroke);
                }
            }
            text_color(tab, LABEL, if active { SELECTED_TEXT } else { UNSELECTED_TEXT });
        }
    }

    fn show_border(&self, root: &mut Node, index: usize) {
        let color = if self.selected == Some(index) {
            Some(self.theme.active)
        } else if self.hovered == Some(Target::Row(index)) {
            Some(self.theme.light)
        } else {
            self.border
        };
        if let Some(border) = Self::row(root, index).and_then(|row| row.find_mut(BORDER)) {
            border.color = color;
        }
    }

    pub fn hover(&mut self, root: &mut Node, target: Option<Target>) {
        if target == self.hovered {
            return;
        }
        let before = std::mem::replace(&mut self.hovered, target);
        for changed in [before, target].into_iter().flatten() {
            match changed {
                Target::Row(index) => self.show_border(root, index),
                Target::Tab(_) => self.show_tabs(root),
            }
        }
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn select(&mut self, root: &mut Node, index: Option<usize>) {
        let before = std::mem::replace(&mut self.selected, index);
        for changed in [before, index].into_iter().flatten() {
            self.show_border(root, changed);
        }
    }

    pub fn set_filter(&mut self, root: &mut Node, track: &RewardTrack, filter: Filter) {
        if self.filter != filter {
            self.filter = filter;
            self.show_tabs(root);
            self.apply_filter(root, track);
        }
    }

    fn apply_filter(&mut self, root: &mut Node, track: &RewardTrack) {
        if let Some(items) = lists::items_mut(root, LIST) {
            items.scroll = 0;
            for (row, task) in items.children.iter_mut().zip(&track.tasks) {
                row.visible = self.filter.accepts(task);
            }
        }
        let kept = self.selected.and_then(|index| track.tasks.get(index)).is_some_and(|task| self.filter.accepts(task));
        if !kept {
            let first = track.tasks.iter().position(|task| self.filter.accepts(task));
            self.select(root, first);
        }
    }

    pub fn progressed(&mut self, root: &mut Node, track: &RewardTrack, index: usize, locale: &Locale, motion: Motion, now: f64) {
        let (Some(task), Some(row)) = (track.tasks.get(index), self.rows.get_mut(index)) else { return };
        let level = task.active_level_index();
        let advanced = std::mem::replace(&mut row.level, level) != level;
        let ratio = row_ratio(task);
        if advanced && motion == Motion::Animated {
            row.bar.finish_then(ratio, now);
        } else {
            row.bar.refresh(ratio, motion, now);
        }
        self.show_progress(root, index, task);
        self.show_completion(root, track, locale);
        let shown = Self::row(root, index).is_some_and(|row| row.visible);
        if shown != self.filter.accepts(task) {
            self.apply_filter(root, track);
        }
    }

    pub fn advance(&mut self, root: &mut Node, now: f64) -> bool {
        let Some(items) = lists::items_mut(root, LIST) else { return false };
        let mut moved = false;
        for (row, node) in self.rows.iter_mut().zip(&mut items.children) {
            if row.bar.advance(now)
                && let Some(container) = node.find_mut(BAR)
            {
                row.bar.render(container);
                moved = true;
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::RewardTrackLevel;

    #[test]
    fn filters_follow_the_progress_of_a_task() {
        let level = |required| RewardTrackLevel { required, points: 10, premium: false };
        let task = |progress| RewardTrackTask { progress, levels: vec![level(1), level(5)], ..RewardTrackTask::default() };
        let accepted = |progress| Filter::TABS.map(|(filter, _)| filter.accepts(&task(progress)));
        assert_eq!(accepted(0), [true, false, false]);
        assert_eq!(accepted(3), [true, true, false]);
        assert_eq!(accepted(5), [true, false, true]);
        assert_eq!((row_ratio(&task(0)), row_ratio(&task(3)), row_ratio(&task(9))), (0.0, 0.6, 1.0));
    }

    #[test]
    fn clicks_find_their_tab_or_row() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(target(&path(&["task_list", "filter_2", "selected_view"])), Some(Target::Tab(Filter::Completed)));
        assert_eq!(target(&path(&["tasks", "task_row_4"])), Some(Target::Row(4)));
        assert_eq!(target(&path(&["filter_9"])), None);
    }
}
