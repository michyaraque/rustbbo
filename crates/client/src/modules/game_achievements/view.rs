use crate::content::localization::Params;
use assets::gamedata::Variables;
use proto::messages::{Achievement, DISPLAY_NEVER_SHOW_PROGRESS};
use ui::layout::Node;
use ui::window::{Print, Window};

use super::categories::Category;
use super::controller::Controller;
use crate::session::activity_points::icon_style;
use super::progress::{ProgressBar, attach};
use crate::content::AchievementLayouts;
use crate::session::badges::{PointLimits, badge_description, badge_name, split_level};
use crate::modules::game_inventory::badges_view::badge_url;

pub const ACHIEVEMENT_COLUMNS: usize = 6;
pub const ACHIEVEMENT_ROWS_MAX: usize = 4;
const ACHIEVEMENT_ROWS_MIN: usize = 2;
const ACHIEVEMENTS_OFFSET_Y: i32 = 3;
const SCROLL_GAP: i32 = 5;
const CATEGORY_COLUMNS: usize = 3;
const CATEGORY_ROWS: usize = 3;
const CATEGORIES_OFFSET_Y: i32 = 6;
const CATEGORY_SPACING_X: i32 = 8;
const CATEGORY_SPACING_Y: i32 = 5;
const HEADER_SIZE: i32 = 45;
const COLUMN_SPACING: i32 = 4;
const REWARD_SPACING: i32 = 3;
const LEVEL_BAR_AT: (i32, i32) = (115, 93);
const LEVEL_BAR_WIDTH: i32 = 180;
const TOTAL_BAR_AT: (i32, i32) = (72, 1);
const TOTAL_BAR_WIDTH: i32 = 246;
const UNSEEN_COLOR: u32 = 12910463;
const SEEN_COLOR: u32 = 0xFFFFFF;
const QUESTING: &str = "${image.library.questing.url}";
const LEVEL_PROGRESS_KEY: &str = "achievements.details.progress";
const TOTAL_PROGRESS_KEY: &str = "achievements.categories.totalprogress";
const REWARD_ROW: [&str; 3] = ["reward_caption_txt", "reward_amount_txt", "currency_icon"];
const BADGE_VAR_PREFIX: &str = "badge_image:";
const SCROLLABLE_LIST: &str = "_ITEMLIST";
pub const CATEGORY_PREFIX: &str = "category:";
pub const ACHIEVEMENT_PREFIX: &str = "achievement:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    Back,
    Category(usize),
    Achievement(usize),
}

pub fn classify(path: &[String]) -> Option<Click> {
    let indexed = |prefix: &str| path.iter().find_map(|p| p.strip_prefix(prefix)?.parse().ok());
    if path.iter().any(|p| p == "header_button_close") {
        Some(Click::Close)
    } else if path.iter().any(|p| p == "back_button") {
        Some(Click::Back)
    } else if path.iter().any(|p| p == "category_region") {
        indexed(CATEGORY_PREFIX).map(Click::Category)
    } else if path.iter().any(|p| p == "bg_region") {
        indexed(ACHIEVEMENT_PREFIX).map(Click::Achievement)
    } else {
        None
    }
}

pub fn hovered_category(path: &[String]) -> Option<usize> {
    match classify(path) {
        Some(Click::Category(i)) => Some(i),
        _ => None,
    }
}

pub struct Texts<'a> {
    pub texts: &'a Variables,
    pub vars: &'a Variables,
    pub limits: &'a PointLimits,
    pub score: Option<i32>,
}

impl Texts<'_> {
    fn get(&self, key: &str) -> Option<String> {
        self.texts.get(key)
    }

    fn or_key(&self, key: &str) -> String {
        self.get(key).unwrap_or_else(|| key.to_string())
    }

    fn category_name(&self, code: &str) -> String {
        self.or_key(&format!("quests.{code}.name"))
    }
}

fn achieved_badge(a: &Achievement) -> String {
    if a.level_count == 1 || a.final_level {
        return a.badge_id.clone();
    }
    let (base, level) = split_level(&a.badge_id);
    format!("{base}{}", level.saturating_sub(1).max(1))
}

pub(super) fn badge_image(node: &mut Node, code: &str, greyscale: bool) {
    let vars: Vec<(Box<str>, Box<str>)> =
        node.vars.iter().filter_map(|(k, v)| Some((k.strip_prefix(BADGE_VAR_PREFIX)?.into(), v.clone()))).collect();
    node.kind = "static_bitmap".into();
    node.vars.extend(vars);
    node.vars.insert("asset_uri".into(), badge_url(code).into());
    node.vars.insert("greyscale".into(), greyscale.to_string().into());
}

fn show(node: &mut Node, name: &str, visible: bool) {
    if let Some(n) = node.find_mut(name) {
        n.visible = visible;
    }
}

fn caption(node: &mut Node, name: &str, text: impl Into<String>) {
    if let Some(n) = node.find_mut(name) {
        n.caption = text.into();
    }
}

fn lowest_point(node: &Node) -> i32 {
    node.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0).max(0)
}

fn set_height(node: &mut Node, height: i32) {
    let (min, max) = node.height_limits;
    let height = if max > 0 { height.min(max) } else { height }.max(min);
    let width = node.rect.w;
    node.resize(width, height);
}

pub struct AchievementsView {
    pub window: Window,
    category: Node,
    entry: Node,
    level_template: String,
    category_progress_template: String,
    score_template: String,
    pub level_bar: ProgressBar,
    pub total_bar: ProgressBar,
    hovered: Option<usize>,
    settled: Option<Print>,
}

impl AchievementsView {
    pub fn new(layouts: &AchievementLayouts, screen: (i32, i32)) -> Self {
        let mut window = Window::new(layouts.window.root.clone());
        let template = |name: &str| layouts.window.root.find(name).map(|n| n.caption.clone()).unwrap_or_default();
        if let Some(details) = window.node_mut("achievement_cont") {
            attach(details, &layouts.progress_bar.root, LEVEL_BAR_AT, LEVEL_BAR_WIDTH);
        }
        if let Some(footer) = window.node_mut("categories_footer_cont") {
            attach(footer, &layouts.progress_bar.root, TOTAL_BAR_AT, TOTAL_BAR_WIDTH);
        }
        if let Some(area) = window.node_mut("achievements_scrollarea") {
            area.tags.push(SCROLLABLE_LIST.into());
        }
        window.center(screen);
        Self {
            window,
            category: layouts.category.root.clone(),
            entry: layouts.achievement.root.clone(),
            level_template: template("level_txt"),
            category_progress_template: template("category_progress_txt"),
            score_template: template("achievement_score_txt"),
            level_bar: ProgressBar::new(LEVEL_BAR_WIDTH, true),
            total_bar: ProgressBar::new(TOTAL_BAR_WIDTH, true),
            hovered: None,
            settled: None,
        }
    }

    fn content(&mut self) -> Option<&mut Node> {
        self.window.root.find_tag_mut("_CONTENT")
    }

    pub fn refresh(&mut self, model: &Controller, texts: &Texts) {
        self.hovered = None;
        self.settled = None;
        self.refresh_categories(model, texts);
        self.refresh_footer(model, texts);
        self.refresh_header(model, texts);
        self.refresh_list(model);
        self.refresh_details(model, texts);
    }

    fn category_entry(&self, index: usize, category: Option<&Category>, model: &Controller, texts: &Texts) -> Node {
        let mut node = self.category.clone();
        node.name = format!("{CATEGORY_PREFIX}{index}").into();
        let (w, h) = (node.rect.w, node.rect.h);
        node.rect.x = (w + CATEGORY_SPACING_X) * (index % CATEGORY_COLUMNS) as i32;
        node.rect.y = (h + CATEGORY_SPACING_Y) * (index / CATEGORY_COLUMNS) as i32 + CATEGORIES_OFFSET_Y;
        let some = category.is_some();
        show(&mut node, "category_region", some);
        show(&mut node, "category_bg_inact", !some);
        show(&mut node, "category_bg_act", some);
        show(&mut node, "category_bg_act_hover", false);
        for name in ["header_txt", "completion_txt", "category_pic_bitmap"] {
            show(&mut node, name, some);
        }
        show(&mut node, "unseen_count_border", false);
        if let Some(c) = category {
            caption(&mut node, "header_txt", texts.category_name(&c.code));
            caption(&mut node, "completion_txt", format!("{}/{}", c.progress(), c.max_progress()));
            if let Some(pic) = node.find_mut("category_pic_bitmap") {
                pic.vars.insert("asset_uri".into(), format!("{QUESTING}ach_category_{}.png", c.code).into());
            }
            let unseen = model.unseen_in(&c.code);
            if unseen > 0 {
                show(&mut node, "unseen_count_border", true);
                caption(&mut node, "unseen_count", unseen.to_string());
            }
        }
        node
    }

    fn refresh_categories(&mut self, model: &Controller, texts: &Texts) {
        let Some(categories) = model.categories.as_ref() else { return };
        let visible = model.category.is_none();
        let mut entries = Vec::new();
        if visible {
            let shown: Vec<&Category> = categories.visible().collect();
            let slots = shown.len().max(CATEGORY_COLUMNS * CATEGORY_ROWS);
            entries = (0..slots).map(|i| self.category_entry(i, shown.get(i).copied(), model, texts)).collect();
        }
        let Some(container) = self.window.node_mut("categories_cont") else { return };
        container.visible = visible;
        if !visible {
            return;
        }
        container.children = entries;
        let height = lowest_point(container);
        set_height(container, height);
    }

    fn refresh_footer(&mut self, model: &Controller, texts: &Texts) {
        let Some(categories) = model.categories.as_ref() else { return };
        let visible = model.category.is_none();
        if visible {
            self.total_bar.refresh(categories.progress(), categories.max_progress(), 0, 0);
        }
        let template = texts.or_key(TOTAL_PROGRESS_KEY);
        let score = texts.score.map(|s| self.score_template.fill_param("score", &s.to_string()));
        let bar = self.total_bar;
        let Some(footer) = self.window.node_mut("categories_footer_cont") else { return };
        footer.visible = visible;
        if visible {
            bar.apply(footer, &template);
            if let Some(score) = score {
                caption(footer, "achievement_score_txt", score);
            }
        }
    }

    fn refresh_header(&mut self, model: &Controller, texts: &Texts) {
        let category = model.current_category();
        let progress = category.map(|c| {
            self.category_progress_template
                .fill_param("progress", &c.progress().to_string())
                .fill_param("limit", &c.max_progress().to_string())
        });
        let Some(header) = self.window.node_mut("achievements_header_cont") else { return };
        let (Some(c), Some(progress)) = (category, progress) else {
            header.visible = false;
            return;
        };
        header.visible = true;
        caption(header, "category_name_txt", texts.category_name(&c.code));
        caption(header, "category_progress_txt", progress);
        if let Some(pic) = header.find_mut("category_pic_bitmap") {
            pic.vars.insert("asset_uri".into(), format!("{QUESTING}achicon_{}.png", c.code).into());
        }
    }

    fn achievement_entry(&self, index: usize, achievement: Option<&Achievement>, model: &Controller, scrolling: bool) -> Node {
        let columns = if scrolling { ACHIEVEMENT_COLUMNS - 1 } else { ACHIEVEMENT_COLUMNS };
        let mut node = self.entry.clone();
        node.name = format!("{ACHIEVEMENT_PREFIX}{index}").into();
        let (w, h) = (node.rect.w, node.rect.h);
        node.rect.x = (w + if scrolling { SCROLL_GAP } else { 0 }) * (index % columns) as i32;
        node.rect.y = h * (index / columns) as i32 + ACHIEVEMENTS_OFFSET_Y;
        show(&mut node, "bg_region", achievement.is_some());
        if let Some(pic) = node.find_mut("achievement_pic_bitmap") {
            match achievement {
                Some(a) => {
                    badge_image(pic, &achieved_badge(a), !a.first_level_achieved());
                    pic.visible = true;
                }
                None => pic.visible = false,
            }
        }
        let selected = achievement.is_some() && achievement == model.selected.as_ref();
        if let Some(bg) = node.find_mut("bg_unselected_bitmap") {
            bg.color = Some(if achievement.is_some_and(|a| model.is_unseen(a.id)) { UNSEEN_COLOR } else { SEEN_COLOR });
            bg.visible = !selected;
        }
        show(&mut node, "bg_selected_bitmap", selected);
        node
    }

    fn refresh_list(&mut self, model: &Controller) {
        if model.current_category().is_none() {
            self.window.show("achievements_list", false);
            return;
        }
        let scrolling = model.needs_scrolling(ACHIEVEMENT_COLUMNS, ACHIEVEMENT_ROWS_MAX);
        let columns = if scrolling { ACHIEVEMENT_COLUMNS - 1 } else { ACHIEVEMENT_COLUMNS };
        let shown = model.shown_achievements();
        let slots = shown.len().max(ACHIEVEMENT_ROWS_MIN * columns);
        let entries: Vec<Node> = (0..slots).map(|i| self.achievement_entry(i, shown.get(i).copied(), model, scrolling)).collect();
        let Some(list) = self.window.node_mut("achievements_list") else { return };
        list.visible = true;
        let Some(container) = list.find_mut("achievements_cont") else { return };
        container.children = entries;
        let height = lowest_point(container);
        set_height(container, height);
        set_height(list, height + 1);
        let list_height = list.rect.h;
        if let Some(area) = list.find_mut("achievements_scrollarea") {
            set_height(area, list_height);
        }
        if let Some(bar) = list.find_mut("achievements_scrollbar") {
            bar.visible = scrolling;
            set_height(bar, list_height);
        }
    }

    fn refresh_details(&mut self, model: &Controller, texts: &Texts) {
        let Some(a) = model.selected.as_ref() else {
            self.window.show("achievement_cont", false);
            return;
        };
        let badge = achieved_badge(a);
        let lookup = |k: &str| texts.get(k);
        let level = self.level_template.fill_param("level", &a.achieved_levels().to_string()).fill_param("limit", &a.level_count.to_string());
        let reward = !(a.level_reward_point_type < 0 || a.level_reward_points < 1) && !a.final_level;
        self.level_bar.refresh(a.current_points(), a.score_limit(), a.id as i64 * 10_000 + a.level as i64, a.score_at_start_of_level);
        self.level_bar.visible = a.display_method != DISPLAY_NEVER_SHOW_PROGRESS && !a.final_level;
        let bar = self.level_bar;
        let template = texts.or_key(LEVEL_PROGRESS_KEY);
        let Some(details) = self.window.node_mut("achievement_cont") else { return };
        details.visible = true;
        caption(details, "achievement_name_txt", badge_name(lookup, &badge));
        caption(details, "achievement_desc_txt", badge_description(lookup, texts.limits, &badge));
        caption(details, "level_txt", level);
        for name in REWARD_ROW {
            show(details, name, reward);
        }
        if reward {
            caption(details, "reward_amount_txt", a.level_reward_points.to_string());
            if let Some(icon) = details.find_mut("currency_icon") {
                icon.style = icon_style(a.level_reward_point_type, true, texts.vars);
            }
        }
        if let Some(pic) = details.find_mut("achievement_pic_bitmap") {
            badge_image(pic, &badge, !a.first_level_achieved());
            pic.visible = true;
        }
        bar.apply(details, &template);
    }

    pub fn animate(&mut self, texts: &Texts, elapsed_ms: f32) {
        let updating = self.level_bar.updating() || self.total_bar.updating();
        self.level_bar.step(elapsed_ms);
        self.total_bar.step(elapsed_ms);
        if !updating {
            return;
        }
        self.settled = None;
        let (level, total) = (self.level_bar, self.total_bar);
        let (level_key, total_key) = (texts.or_key(LEVEL_PROGRESS_KEY), texts.or_key(TOTAL_PROGRESS_KEY));
        if let Some(details) = self.window.node_mut("achievement_cont") {
            level.apply(details, &level_key);
        }
        if let Some(footer) = self.window.node_mut("categories_footer_cont") {
            total.apply(footer, &total_key);
        }
    }

    pub fn finish(&mut self) {
        let before = self.window.root.print();
        if self.settled == Some(before) {
            return;
        }
        self.place();
        self.settled = (self.window.root.print() == before).then_some(before);
    }

    fn place(&mut self) {
        let (level, total) = (self.level_bar, self.total_bar);
        if let Some(details) = self.window.node_mut("achievement_cont") {
            level.center_text(details);
            if details.find("reward_caption_txt").is_some_and(|n| n.visible) {
                let mut x = details.find("reward_caption_txt").map_or(0, |n| n.rect.x);
                for name in REWARD_ROW {
                    if let Some(n) = details.find_mut(name).filter(|n| n.visible) {
                        n.rect.x = x;
                        x += n.rect.w + REWARD_SPACING;
                    }
                }
            }
        }
        if let Some(footer) = self.window.node_mut("categories_footer_cont") {
            total.center_text(footer);
        }
        let Some(content) = self.content() else { return };
        let mut y = 0;
        for child in content.children.iter_mut().filter(|c| c.visible && c.rect.h > 0) {
            child.rect.y = y;
            y += child.rect.h + COLUMN_SPACING;
        }
        let height = lowest_point(content) + HEADER_SIZE;
        let width = self.window.root.rect.w;
        self.window.root.resize(width, height);
        self.window.arrange();
    }

    pub fn hover(&mut self, index: Option<usize>) {
        if index == self.hovered {
            return;
        }
        self.hovered = index;
        let Some(container) = self.window.node_mut("categories_cont") else { return };
        for (i, entry) in container.children.iter_mut().enumerate() {
            let on = Some(i) == index;
            show(entry, "category_bg_act", !on);
            show(entry, "category_bg_act_hover", on);
            if let Some(hover) = entry.find_mut("hover_container") {
                hover.rect.x = if on { 0 } else { 1 };
                hover.rect.y = if on { 0 } else { 1 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::categories::achievement;
    use super::*;

    #[test]
    fn the_shown_badge_is_the_last_achieved_level() {
        let mut a = achievement(1, "ACH_Login3", "identity", 3, 10);
        assert_eq!(achieved_badge(&a), "ACH_Login2");
        a.final_level = true;
        assert_eq!(achieved_badge(&a), "ACH_Login3");
        assert_eq!(achieved_badge(&achievement(2, "ACH_Motto1", "identity", 1, 3)), "ACH_Motto1");
        assert_eq!(achieved_badge(&achievement(3, "ACH_One1", "identity", 1, 1)), "ACH_One1");
    }

    #[test]
    fn clicks_resolve_to_entries() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["w", "categories_cont", "category:4", "category_region"])), Some(Click::Category(4)));
        assert_eq!(classify(&path(&["w", "achievements_cont", "achievement:7", "bg_region"])), Some(Click::Achievement(7)));
        assert_eq!(classify(&path(&["w", "back_button"])), Some(Click::Back));
        assert_eq!(classify(&path(&["w", "header_button_close"])), Some(Click::Close));
    }
}
