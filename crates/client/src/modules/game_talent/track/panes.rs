use proto::messages::{TALENT_CITIZENSHIP, TALENT_HELPER, TalentLevel, TalentState, TalentTask, TalentTrack};
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;

use super::texts::Texts;
use crate::widgets::badge;

pub const PANORAMA: &str = "panorama";
pub const STRIP: &str = "panorama_strip";
pub const SCROLL_BAR: &str = "panorama_scrollbar";
const LEVEL_PANE: &str = "level_pane";
const TASK_REGION: &str = "task_ongoing_region";
const TASK_PREFIX: &str = "talent_task_";
const BEGIN: &str = "begin_";
const NO_CITIZENSHIP: &str = "_no_citizenship";
const REWARD: &str = "level_reward";
const TASKS: &str = "level_task";
const ILLUSTRATION: &str = "level_illustration";
const FRAME: &str = "frame";
const LISTS: [&str; 2] = ["task_list_top", "task_list_bottom"];

pub fn pane_name(index: usize) -> String {
    format!("{LEVEL_PANE}_{index}")
}

pub fn task_of(path: &[String]) -> Option<i32> {
    path.iter().find_map(|name| name.strip_prefix(TASK_PREFIX)?.parse().ok())
}

fn caption(node: &mut Node, name: &str, text: String) {
    if let Some(label) = node.find_mut(name) {
        label.caption = text;
    }
}

fn beginnings(track: &str, citizenship: bool) -> [(String, bool); 3] {
    let shown = |name: &str| name == track;
    [
        (format!("{BEGIN}{TALENT_CITIZENSHIP}"), shown(TALENT_CITIZENSHIP) && citizenship),
        (format!("{BEGIN}{TALENT_HELPER}"), shown(TALENT_HELPER) && citizenship),
        (format!("{BEGIN}{TALENT_HELPER}{NO_CITIZENSHIP}"), shown(TALENT_HELPER) && !citizenship),
    ]
}

struct Templates {
    pane: Node,
    achieved: Node,
    ongoing: Node,
    locked: Node,
}

impl Templates {
    fn of(root: &Node) -> Option<Self> {
        let copy = |name: &str| root.find(name).cloned();
        let mut pane = copy(LEVEL_PANE)?;
        for list in LISTS {
            pane.find_mut(list)?.children.clear();
        }
        let freed = pane.find_mut(REWARD).map_or(0, |reward| {
            reward.visible = false;
            reward.rect.w
        });
        if let Some(tasks) = pane.find_mut(TASKS) {
            tasks.resize(tasks.rect.w + freed, tasks.rect.h);
        }
        Some(Self { pane, achieved: copy("task_achieved")?, ongoing: copy("task_ongoing")?, locked: copy("task_locked")? })
    }

    fn task(&self, task: &TalentTask, texts: &Texts) -> Option<Node> {
        if task.badge.is_empty() {
            return None;
        }
        let mut node = match task.state {
            TalentState::Achieved => self.achieved.clone(),
            TalentState::Ongoing => self.ongoing.clone(),
            TalentState::Locked => self.locked.clone(),
        };
        if let Some(picture) = node.find_mut("badge") {
            badge::show(picture, &task.badge);
        }
        caption(&mut node, "title", texts.achievement_name(&task.badge).to_uppercase());
        caption(&mut node, "description", texts.instruction(&task.badge));
        if let Some(region) = node.find_mut(TASK_REGION) {
            region.name = format!("{TASK_PREFIX}{}", task.achievement_id).into();
        }
        Some(node)
    }

    fn level(&self, track: &str, level: &TalentLevel, index: usize, texts: &Texts) -> Node {
        let mut pane = self.pane.clone();
        pane.name = pane_name(index).into();
        for part in ["title", "description"] {
            caption(&mut pane, &format!("level_{part}"), texts.get(&format!("talent.track.{track}.level.{}.{part}", level.level)));
        }
        if let Some(picture) = pane.find_mut(ILLUSTRATION) {
            picture.vars.insert("asset_uri".into(), format!("${{image.library.url}}talent/{track}_{}.png", level.level).into());
        }
        for task in level.tasks.iter().filter_map(|task| self.task(task, texts)) {
            let [top, bottom] = LISTS.map(|list| pane.find(list).map_or(0, |list| list.children.len()));
            if let Some(list) = pane.find_mut(LISTS[usize::from(top > bottom)]) {
                list.children.push(task);
            }
        }
        pane
    }
}

pub fn write(root: &mut Node, track: &TalentTrack, citizenship: bool, texts: &Texts) {
    let Some(templates) = Templates::of(root) else { return };
    for (name, visible) in beginnings(&track.name, citizenship) {
        if let Some(pane) = root.find_mut(&name) {
            pane.visible = visible;
        }
    }
    for (name, key) in [("frame_title", "frame.title"), ("frame_subtitle", "frame.subtitle"), ("progress_text", "progress.title")] {
        caption(root, name, texts.get(&format!("talent.track.{}.{key}", track.name)));
    }
    let Some(panorama) = root.find_mut(PANORAMA) else { return };
    let mut strip = Node { name: STRIP.into(), params: PARENT_CONTEXT, ..panorama.clone() };
    (strip.rect.x, strip.rect.y) = (0, 0);
    strip.width_limits = (0, 0);
    strip.children.retain(|pane| *pane.name != *LEVEL_PANE);
    strip.children.extend(track.levels.iter().enumerate().map(|(index, level)| templates.level(&track.name, level, index, texts)));
    panorama.kind = "container".into();
    panorama.children = vec![strip];
}

pub fn stretch(root: &mut Node, width: i32) {
    let Some(frame) = root.find_mut(FRAME) else { return };
    let growth = width - frame.rect.w;
    let height = frame.rect.h;
    frame.resize(width, height);
    for name in [PANORAMA, SCROLL_BAR] {
        if let Some(part) = frame.find_mut(name) {
            part.resize(part.rect.w + growth, part.rect.h);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::session::badges::PointLimits;
    use assets::gamedata::Variables;
    use proto::messages::TalentRewards;
    use ui::skin::Rect;

    use super::*;

    fn node(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    fn window() -> Node {
        let part = |name: &str| node(name, Vec::new());
        let ongoing = node("task_ongoing", vec![part("title"), part(TASK_REGION)]);
        let top = node(LISTS[0], vec![node("task_achieved", vec![part("title")]), ongoing, part("task_locked")]);
        let pane = node(LEVEL_PANE, vec![part("level_title"), part(REWARD), part(ILLUSTRATION), top, part(LISTS[1])]);
        node("", vec![node(PANORAMA, vec![part("begin_citizenship"), part("begin_helper"), part("begin_helper_no_citizenship"), pane])])
    }

    fn track(tasks: usize) -> TalentTrack {
        let task = |id: usize| TalentTask {
            achievement_id: id as i32,
            required_level: 1,
            badge: "ACH_Test1".into(),
            state: TalentState::Ongoing,
            score: 0,
            total_score: 1,
        };
        let tasks = (1..=tasks).map(task).collect();
        let level = TalentLevel { level: 4, state: TalentState::Ongoing, tasks, rewards: TalentRewards::default() };
        TalentTrack::new(TALENT_HELPER.into(), vec![level])
    }

    #[test]
    fn levels_follow_the_beginning_of_their_track() {
        let texts = Variables::parse("talent.track.helper.level.4.title=Fourth\nbadge_name_ACH_Test=Tester\n");
        let limits = PointLimits::default();
        let mut root = window();
        write(&mut root, &track(4), false, &Texts { texts: &texts, limits: &limits });
        let shown = |name: &str| root.find(name).is_some_and(|pane| pane.visible);
        assert_eq!([shown("begin_citizenship"), shown("begin_helper"), shown("begin_helper_no_citizenship")], [false, false, true]);
        let pane = root.find(&pane_name(0)).unwrap();
        assert_eq!(pane.find("level_title").map(|title| title.caption.as_str()), Some("Fourth"));
        let count = |list: &str| pane.find(list).map_or(0, |list| list.children.len());
        assert_eq!((count(LISTS[0]), count(LISTS[1])), (2, 2));
        assert!(pane.find("talent_task_4").is_some());
    }

    #[test]
    fn nothing_of_the_templates_is_left_on_screen() {
        let texts = Variables::parse("");
        let mut root = window();
        write(&mut root, &track(1), false, &Texts { texts: &texts, limits: &PointLimits::default() });
        assert!(root.find(LEVEL_PANE).is_none());
        let pane = root.find(&pane_name(0)).unwrap();
        assert!(pane.find("task_achieved").is_none() && pane.find("task_locked").is_none());
        assert_eq!(pane.find(REWARD).map(|reward| reward.visible), Some(false));
        assert_eq!(pane.find(ILLUSTRATION).and_then(|picture| picture.var("asset_uri")), Some("${image.library.url}talent/helper_4.png"));
    }

    #[test]
    fn the_frame_and_what_it_holds_follow_the_width_of_the_window() {
        let sized = |name: &str, width: i32, children: Vec<Node>| Node { rect: Rect::new(0, 0, width, 20), ..node(name, children) };
        let mut root = node("", vec![sized(FRAME, 1000, vec![sized(PANORAMA, 998, Vec::new()), sized(SCROLL_BAR, 996, Vec::new())])]);
        for width in [800, 1200] {
            stretch(&mut root, width);
            let seen = [FRAME, PANORAMA, SCROLL_BAR].map(|name| root.find(name).map_or(0, |node| node.rect.w));
            assert_eq!(seen, [width, width - 2, width - 4]);
        }
    }

    #[test]
    fn a_task_is_found_by_the_region_under_the_pointer() {
        assert_eq!(task_of(&["".into(), "talent_task_12".into()]), Some(12));
        assert_eq!(task_of(&["".into(), "progress_container".into()]), None);
    }
}
