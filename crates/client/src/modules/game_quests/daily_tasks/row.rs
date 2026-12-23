use proto::messages::{DailyTask, DailyTaskReward, DailyTaskStatus};
use ui::layout::Node;
use ui::param::EXPAND_TO_CHILDREN;
use ui::skin::State;

use super::super::locale::Locale;
use super::super::nodes::{asset, caption, color, paint, show};
use super::super::progress::{ProgressBar, Reading};
use crate::imaging::product_icon::{Catalogue, Product, ProductIcons};

const PREFIX: &str = "task_";
const IMAGES: &str = "${image.library.dailytasks.url}";
const PROGRESS_KEY: &str = "quests.tracker.progress";
const BAR: &str = "progress_bar_wrapper";
const BAR_MARGIN: i32 = 8;
const REWARDS: &str = "rewards_list";
const REWARD_TEMPLATE: &str = "reward_template";
const REWARD_ICON: &str = "reward_display_widget";
const REWARD_AMOUNT: &str = "reward_amount_border";
const TITLE_BORDER: &str = "task_name_cont";
const REWARD_BORDER: &str = "reward_title_border";
const HINT_REGION: &str = "info_hover_region";
const CLAIM: &str = "claim_button";
const CLAIM_ROOM: &str = "claim_button_container";

struct Palette {
    background: u32,
    title: u32,
    reward: u32,
}

const ACTIVE: Palette = Palette { background: 0xFFF2_DDB7, title: 0xFFEC_B139, reward: 0xFFEF_C88D };
const DONE: Palette = Palette { background: 0xFFC6_E0B4, title: 0xFF4B_B245, reward: 0xFFA6_CE92 };
const BONUS: Palette = Palette { background: 0xFFEF_F3B5, title: 0xFFD8_CE63, reward: 0xFFE1_E592 };

impl Palette {
    fn apply(&self, node: &mut Node) {
        paint(node, self.background);
        color(node, TITLE_BORDER, self.title);
        color(node, REWARD_BORDER, self.reward);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    Animated,
    Immediate,
}

pub struct Templates {
    task: Node,
    reward: Node,
    bar: Node,
}

fn fit_claim(task: &mut Node) {
    let Some(room) = task.find_mut(CLAIM_ROOM) else { return };
    let height = room.rect.h;
    if let Some(button) = room.find_mut(CLAIM) {
        button.params &= !EXPAND_TO_CHILDREN;
        button.rect.h = height;
    }
}

impl Templates {
    pub fn new(mut task: Node, bar: Node) -> Option<Self> {
        let reward = task.find_mut(REWARDS)?.take(REWARD_TEMPLATE)?;
        fit_claim(&mut task);
        Some(Self { task, reward, bar })
    }

    pub fn height(&self) -> i32 {
        self.task.rect.h
    }

    fn reward_node(&self, reward: &DailyTaskReward, slot: &str, icons: &mut ProductIcons, catalogue: &Catalogue) -> Node {
        let mut node = self.reward.clone();
        let height = node.rect.h;
        show(&mut node, REWARD_AMOUNT, reward.amount > 1);
        caption(&mut node, "reward_amount_text", &format!("x{}", reward.amount));
        if let Some(widget) = node.find_mut(REWARD_ICON) {
            if reward.amount <= 1 {
                widget.rect.y = height / 2 - widget.rect.h / 2;
            }
            let product = Product::reward(reward.product_type, &reward.reward_type, &reward.extra);
            icons.show(widget, slot, &product, catalogue);
        }
        node
    }
}

pub fn clicked_claim(path: &[String]) -> Option<i64> {
    path.iter().any(|name| name == CLAIM).then_some(())?;
    path.iter().find_map(|name| name.strip_prefix(PREFIX)?.parse().ok())
}

pub struct Row {
    pub id: i64,
    name: String,
    bar: ProgressBar,
    completing: bool,
}

impl Row {
    pub fn build(task: &DailyTask, templates: &Templates, icons: &mut ProductIcons, catalogue: &Catalogue) -> (Self, Node) {
        let locale = Locale::new(catalogue.gamedata);
        let mut node = templates.task.clone();
        let name = format!("{PREFIX}{}", task.id);
        node.name = name.as_str().into();
        let width = (node.find(BAR).map_or(0, |bar| bar.rect.w) - BAR_MARGIN).max(0);
        if let Some(wrapper) = node.find_mut(BAR) {
            ProgressBar::attach(&templates.bar, wrapper, (0, 0), width);
        }
        if let Some(list) = node.find_mut(REWARDS) {
            list.children = task
                .rewards
                .iter()
                .enumerate()
                .map(|(index, reward)| templates.reward_node(reward, &format!("reward_{}_{index}", task.id), icons, catalogue))
                .collect();
        }
        let text = |part: &str| locale.key(&format!("dailytask.{}.{part}", task.code));
        caption(&mut node, "task_title_txt", &text("name"));
        caption(&mut node, "task_desc_txt", &text("desc"));
        if let Some(region) = node.find_mut(HINT_REGION) {
            region.vars.insert("tool_tip_caption".into(), text("hint").into());
        }
        asset(&mut node, "task_static_bitmap", &locale.expand(&format!("{IMAGES}{}{}.png", task.code, task.image_version)));
        if task.bonus {
            BONUS.apply(&mut node);
        }
        let bar = ProgressBar::new(width, PROGRESS_KEY, true).reading(Reading::Percentage);
        let mut row = Self { id: task.id, name, bar, completing: false };
        row.refresh(&mut node, task, &locale, Transition::Animated);
        (row, node)
    }

    pub fn node<'a>(&self, root: &'a mut Node) -> Option<&'a mut Node> {
        root.find_mut(&self.name)
    }

    pub fn refresh(&mut self, node: &mut Node, task: &DailyTask, locale: &Locale, transition: Transition) {
        let bar_shown = node.find(BAR).is_some_and(|bar| bar.visible);
        if task.status == DailyTaskStatus::Completed && bar_shown && transition == Transition::Animated {
            self.bar.refresh(task.required, task.required, task.id, 0);
            self.bar.apply(node, locale);
            self.completing = true;
            return;
        }
        let active = task.status == DailyTaskStatus::Active;
        if !task.bonus {
            if active { ACTIVE } else { DONE }.apply(node);
        }
        show(node, "completion_cont", !active);
        show(node, CLAIM_ROOM, !active);
        show(node, BAR, active);
        if active {
            self.bar.refresh(task.repeats, task.required, task.id, 0);
            self.bar.apply(node, locale);
            return;
        }
        let claimed = task.status == DailyTaskStatus::Claimed;
        Self::enable_claim(node, !claimed);
        caption(node, "claim_txt", &locale.key(if claimed { "dailytasks.claimed" } else { "dailytasks.claim" }));
    }

    fn enable_claim(node: &mut Node, enabled: bool) {
        if let Some(button) = node.find_mut(CLAIM) {
            button.state = if enabled { State::Default } else { State::Disabled };
        }
    }

    pub fn claim(node: &mut Node) {
        Self::enable_claim(node, false);
    }

    pub fn is_animating(&self) -> bool {
        self.completing || self.bar.is_moving()
    }

    pub fn advance(&mut self, node: &mut Node, task: &DailyTask, locale: &Locale, elapsed_ms: f64) {
        self.bar.step(elapsed_ms);
        self.bar.apply(node, locale);
        if self.completing && !self.bar.is_moving() {
            self.completing = false;
            self.refresh(node, task, locale, Transition::Immediate);
        }
    }

    pub fn place_progress(&self, node: &mut Node) {
        self.bar.place_text(node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_claim_button_keeps_the_height_of_its_room() {
        let named = |name: &str, height: i32, children: Vec<Node>| Node {
            name: name.into(),
            rect: ui::skin::Rect::new(0, 0, 110, height),
            children,
            ..Node::default()
        };
        let button = Node { params: EXPAND_TO_CHILDREN, ..named(CLAIM, 28, vec![named("_BTN_TEXT", 28, Vec::new())]) };
        let mut window = ui::window::Window::new(named("task", 113, vec![named(CLAIM_ROOM, 23, vec![button])]));
        fit_claim(&mut window.root);
        window.arrange();
        assert_eq!(window.root.find(CLAIM).map(|button| button.rect.h), Some(23));
    }

    #[test]
    fn claims_come_from_the_button_of_their_row() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(clicked_claim(&path(&["tasks_list", "task_1099511627776", "right_cont", "claim_button"])), Some(1 << 40));
        assert_eq!(clicked_claim(&path(&["tasks_list", "task_2", "info_hover_region"])), None);
    }
}
