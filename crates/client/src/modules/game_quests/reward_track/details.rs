use proto::messages::{RewardTrack, RewardTrackTask};
use ui::layout::Node;

use super::super::locale::Locale;
use super::super::nodes::{asset, caption, show};
use super::bar::{Motion, TaskBar};
use super::tasks::progress_text;
use super::theme::Theme;
use crate::windows::lists;

const PANEL: &str = "task_info";
const LIST: &str = "levels";
const BORDER: &str = "level_border";
const BAR: &str = "loading_bar";
const HINT_BUTTON: &str = "hint_redirect_btn";

pub struct Details {
    theme: Theme,
    template: Node,
    border: Option<u32>,
    bars: Vec<TaskBar>,
    hint: Option<String>,
    active: Option<usize>,
    reveal: bool,
}

impl Details {
    pub fn new(root: &mut Node, theme: Theme) -> Option<Self> {
        let items = lists::items_mut(root, LIST)?;
        let template = (!items.children.is_empty()).then(|| items.children.remove(0))?;
        items.children.clear();
        let border = template.find(BORDER)?.color;
        Some(Self { theme, template, border, bars: Vec::new(), hint: None, active: None, reveal: false })
    }

    pub fn hint(&self) -> Option<&str> {
        self.hint.as_deref()
    }

    pub fn clear(&mut self, root: &mut Node) {
        show(root, PANEL, false);
        if let Some(items) = lists::items_mut(root, LIST) {
            items.children.clear();
        }
        self.bars.clear();
        self.hint = None;
    }

    pub fn select(&mut self, root: &mut Node, track: &RewardTrack, task: &RewardTrackTask, icon: &str, locale: &Locale, now: f64) {
        show(root, PANEL, true);
        let prefix = format!("reward_track.{}.task.{}", track.id, task.id);
        let text = |part: &str| locale.key(&format!("{prefix}.{part}"));
        caption(root, "task_info_name", &text("name"));
        caption(root, "task_info_description", &text("desc"));
        caption(root, "task_hint_text", &text("hint.desc"));
        asset(root, "task_info_img", icon);
        self.hint = Some(locale.property(&format!("{prefix}.hint.internal_link"))).filter(|link| !link.is_empty());
        show(root, HINT_BUTTON, self.hint.is_some());
        caption(root, HINT_BUTTON, &locale.get(&format!("{prefix}.hint.button_text"), ""));
        self.bars.clear();
        let mut nodes = Vec::with_capacity(task.levels.len());
        for (index, level) in task.levels.iter().enumerate() {
            let mut node = self.template.clone();
            node.name = format!("level_row_{index}").into();
            caption(&mut node, "level_name", &locale.with("reward_track.levels.level", "", &[("level", &(index + 1).to_string())]));
            caption(&mut node, "level_reward_txt", &level.points.to_string());
            show(&mut node, "locked_icon", false);
            if let Some(container) = node.find(BAR) {
                self.bars.push(TaskBar::new(container, task.ratio(level), now));
            }
            nodes.push(node);
        }
        if let Some(items) = lists::items_mut(root, LIST) {
            items.children = nodes;
            items.scroll = 0;
        }
        self.reveal = true;
        self.refresh(root, task, Motion::Snapped, now);
    }

    pub fn refresh(&mut self, root: &mut Node, task: &RewardTrackTask, motion: Motion, now: f64) {
        self.active = task.active_level_index();
        let Some(items) = lists::items_mut(root, LIST) else { return };
        for (index, ((node, bar), level)) in items.children.iter_mut().zip(&mut self.bars).zip(&task.levels).enumerate() {
            let ratio = task.ratio(level);
            bar.refresh(ratio, motion, now);
            caption(node, "level_progress_txt", &progress_text(task, level.required));
            show(node, "completed_icon", ratio >= 1.0);
            if let Some(border) = node.find_mut(BORDER) {
                border.color = if self.active == Some(index) { Some(self.theme.active) } else { self.border };
            }
            if let Some(container) = node.find_mut(BAR) {
                bar.render(container);
            }
        }
    }

    pub fn advance(&mut self, root: &mut Node, now: f64) -> bool {
        let Some(items) = lists::items_mut(root, LIST) else { return false };
        let mut moved = false;
        for (bar, node) in self.bars.iter_mut().zip(&mut items.children) {
            if bar.advance(now)
                && let Some(container) = node.find_mut(BAR)
            {
                bar.render(container);
                moved = true;
            }
        }
        moved
    }

    pub fn reveal_active_level(&mut self, root: &mut Node) -> bool {
        if !std::mem::take(&mut self.reveal) {
            return false;
        }
        let Some(items) = lists::items_mut(root, LIST) else { return false };
        let Some(level) = self.active.and_then(|index| items.children.get(index)) else { return false };
        let bottom = level.rect.y + items.scroll + level.rect.h;
        items.scroll = (bottom - items.rect.h).clamp(0, (items.extent - items.rect.h).max(0));
        true
    }
}
