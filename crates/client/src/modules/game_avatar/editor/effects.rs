use proto::wire::{Reader, WireResult};
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;

use super::model::Editor;
use super::figure::NO_EFFECT;
use super::images::REMOVE_ICON;
use super::view::PART_PREFIX;
use crate::modules::game_avatar::avatar_effects::AvatarEffects;

const DAY: i32 = 3600 * 24;
const BAR_FILL: u32 = 0x20BF20;
const BAR_BACKGROUND: u32 = 0x000000;
const BAR_FILL_NAME: &str = "bar_fill";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectItem {
    pub kind: i32,
    pub amount: i32,
    pub permanent: bool,
    pub active: bool,
    pub seconds_left: i32,
    pub duration: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectsGrid {
    pub items: Vec<EffectItem>,
    pub selected: Option<usize>,
    pub shown: Option<EffectItem>,
    shown_at: f64,
}

impl EffectsGrid {
    pub fn refresh(&mut self, effects: &AvatarEffects, now: f64) {
        self.items = effects
            .effects()
            .iter()
            .map(|e| EffectItem {
                kind: e.kind,
                amount: e.amount,
                permanent: e.permanent,
                active: e.active,
                seconds_left: e.seconds_left(now),
                duration: e.duration,
            })
            .collect();
    }

    fn grid_index(&self, kind: i32) -> Option<usize> {
        if kind == NO_EFFECT {
            return Some(0);
        }
        self.items.iter().position(|e| e.kind == kind).map(|i| i + 1)
    }

    pub fn select(&mut self, index: Option<usize>, figure_effect: i32, now: f64) -> Option<i32> {
        let mut chosen = None;
        let mut shown = None;
        let selected = match index {
            None if figure_effect != NO_EFFECT => {
                shown = self.items.iter().find(|e| e.kind == figure_effect).cloned();
                self.grid_index(figure_effect)
            }
            None | Some(0) => {
                chosen = Some(NO_EFFECT);
                Some(0)
            }
            Some(i) => {
                shown = self.items.get(i - 1).cloned();
                chosen = shown.as_ref().map(|e| e.kind);
                Some(i)
            }
        };
        self.selected = selected;
        self.shown = shown;
        self.shown_at = now;
        chosen
    }

    pub fn shown_seconds(&self, now: f64) -> i32 {
        let ticks = (now - self.shown_at).floor() as i32;
        self.shown.as_ref().map_or(0, |e| if e.active { e.seconds_left - (ticks - 1).max(0) } else { e.seconds_left })
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EditorEffects {
    pub grid: EffectsGrid,
    inventory: AvatarEffects,
    now: f64,
    initialized: bool,
    changed: bool,
}

impl EditorEffects {
    pub fn sync(&mut self, inventory: &AvatarEffects, now: f64) {
        if self.inventory != *inventory {
            self.inventory.clone_from(inventory);
        }
        self.now = now;
    }

    pub fn last_activated(&self) -> i32 {
        self.inventory.last_activated()
    }

    pub fn show(&mut self) -> bool {
        self.initialized = true;
        self.grid.refresh(&self.inventory, self.now);
        self.grid.selected = None;
        self.grid.items.is_empty()
    }

    pub fn reset(&mut self, figure_effect: &mut i32) -> bool {
        if !self.initialized {
            return false;
        }
        self.grid.refresh(&self.inventory, self.now);
        self.choose(None, figure_effect)
    }

    pub fn choose(&mut self, index: Option<usize>, figure_effect: &mut i32) -> bool {
        let Some(kind) = self.grid.select(index, *figure_effect, self.now) else { return false };
        *figure_effect = kind;
        self.changed = true;
        true
    }

    pub fn take_change(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }
}

fn fill_bar(node: &mut Node, seconds: i32, duration: i32) {
    let width = (f64::from(node.rect.w) * (f64::from(seconds) / f64::from(duration))).trunc();
    let width = if width.is_finite() { width.clamp(0.0, f64::from(node.rect.w)) as i32 } else { 0 };
    node.kind = "container".into();
    node.background = true;
    node.color = Some(BAR_BACKGROUND);
    node.vars.clear();
    let mut fill =
        Node { name: BAR_FILL_NAME.into(), params: PARENT_CONTEXT, background: true, color: Some(BAR_FILL), ..Node::default() };
    fill.rect.w = width;
    fill.rect.h = node.rect.h;
    node.children = vec![fill];
}

fn set_amount(node: &mut Node, amount: i32) {
    if let Some(badge) = node.find_mut("effect_amount_bg1") {
        badge.visible = amount > 1;
    }
    if let Some(text) = node.find_mut("effect_amount") {
        text.caption = amount.to_string();
    }
}

pub fn grid_nodes(template: &Node, grid: &EffectsGrid) -> Vec<Node> {
    if grid.items.is_empty() {
        return Vec::new();
    }
    let remove = std::iter::once(None);
    remove
        .chain(grid.items.iter().map(Some))
        .enumerate()
        .map(|(i, item)| {
            let mut node = template.clone();
            node.name = format!("{PART_PREFIX}{i}").into();
            let icon = item.map_or_else(|| REMOVE_ICON.to_string(), |e| format!("fx_icon_{}_png", e.kind));
            if let Some(bitmap) = node.find_mut("bitmap") {
                bitmap.vars.insert("asset_uri".into(), icon.into());
            }
            set_amount(&mut node, item.map_or(1, |e| e.amount));
            if let Some(e) = item.filter(|e| e.permanent || e.active) {
                let seconds = if e.permanent { e.duration } else { e.seconds_left };
                if let Some(container) = node.find_mut("duration_container") {
                    container.visible = true;
                }
                if let Some(bar) = node.find_mut("progress_bar") {
                    fill_bar(bar, seconds, e.duration);
                }
            }
            if let Some(hover) = node.find_tag_mut("BG_COLOR") {
                hover.visible = grid.selected == Some(i);
                hover.blend = 1.0;
            }
            node
        })
        .collect()
}

fn two(value: i32) -> String {
    format!("{}{value}", if value < 10 { "0" } else { "" })
}

pub fn time_text(seconds: i32, permanent: bool, texts: &impl Fn(&str) -> Option<String>) -> String {
    if permanent {
        return texts("avatareditor.effects.active.permanent").unwrap_or_default();
    }
    if seconds > DAY {
        let text = texts("avatareditor.effects.active.daysleft").unwrap_or_default();
        return text.replacen("%days_left%", &(seconds / DAY).to_string(), 1);
    }
    let text = texts("avatareditor.effects.active.timeleft").unwrap_or_default();
    let (hours, minutes, secs) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    let shown = if hours > 0 { format!("{}:{}:{}", two(hours), two(minutes), two(secs)) } else { format!("{}:{}", two(minutes), two(secs)) };
    text.replacen("%time_left%", &shown, 1)
}

pub fn sync_params(params: &mut Node, grid: &EffectsGrid, now: f64, texts: &impl Fn(&str) -> Option<String>) -> bool {
    let before = captions(params);
    apply_params(params, grid, now, texts);
    captions(params) != before
}

fn captions(node: &Node) -> [Option<String>; 2] {
    ["effect_name", "effect_time_left"].map(|name| node.find(name).map(|n| n.caption.clone()))
}

fn apply_params(params: &mut Node, grid: &EffectsGrid, now: f64, texts: &impl Fn(&str) -> Option<String>) {
    let Some(effect) = grid.shown.as_ref() else {
        for name in ["time_left_bg", "save_to_activate", "effect_name"] {
            if let Some(n) = params.find_mut(name) {
                n.visible = false;
            }
        }
        return;
    };
    if let Some(name) = params.find_mut("effect_name") {
        name.visible = true;
        name.caption = texts(&format!("fx_{}", effect.kind)).unwrap_or_default();
    }
    let running = effect.active || effect.permanent;
    if let Some(n) = params.find_mut("save_to_activate") {
        n.visible = !running;
    }
    let Some(background) = params.find_mut("time_left_bg") else { return };
    background.visible = running;
    if !running {
        return;
    }
    let seconds = grid.shown_seconds(now);
    if let Some(bar) = background.find_mut("progress_bar_bitmap") {
        fill_bar(bar, if effect.permanent { effect.duration } else { seconds }, effect.duration);
    }
    if let Some(text) = background.find_mut("effect_time_left") {
        text.caption = time_text(seconds, effect.permanent, texts);
    }
}

pub fn packet(editor: &mut Editor, own: Option<i32>, name: &str, r: &mut Reader) -> WireResult<()> {
    match name {
        "AvatarEffectAdded" => editor.reset_effects(),
        "AvatarEffectActivated" => {
            let kind = r.int()?;
            editor.reset_effects();
            editor.set_figure_effect(kind);
        }
        "AvatarEffectExpired" => {
            let kind = r.int()?;
            editor.reset_effects();
            if editor.figure().effect == kind {
                editor.set_figure_effect(NO_EFFECT);
            }
        }
        "AvatarEffect" => {
            let (index, effect) = (r.int()?, r.int()?);
            if own == Some(index) {
                editor.set_figure_effect(effect);
            }
        }
        "AvatarEffectSelected" => editor.set_figure_effect(r.int()?),
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: i32) -> EffectItem {
        EffectItem { kind, amount: 1, permanent: false, active: false, seconds_left: 60, duration: 60 }
    }

    fn grid() -> EffectsGrid {
        EffectsGrid { items: vec![item(4), item(9)], ..EffectsGrid::default() }
    }

    #[test]
    fn picking_an_item_chooses_its_effect_and_the_first_removes_it() {
        let mut g = grid();
        assert_eq!(g.select(Some(2), NO_EFFECT, 0.0), Some(9));
        assert_eq!((g.selected, g.shown.as_ref().map(|e| e.kind)), (Some(2), Some(9)));
        assert_eq!(g.select(Some(0), 9, 0.0), Some(NO_EFFECT));
        assert_eq!((g.selected, g.shown.is_none()), (Some(0), true));
    }

    #[test]
    fn a_reset_selects_the_worn_effect_without_choosing() {
        let mut g = grid();
        assert_eq!(g.select(None, 4, 0.0), None);
        assert_eq!((g.selected, g.shown.as_ref().map(|e| e.kind)), (Some(1), Some(4)));
        assert_eq!(g.select(None, 77, 0.0), None);
        assert_eq!((g.selected, g.shown.is_none()), (None, true));
        assert_eq!(g.select(None, NO_EFFECT, 0.0), Some(NO_EFFECT));
        assert_eq!(g.selected, Some(0));
    }

    #[test]
    fn grid_items_start_with_the_remove_item() {
        let template = Node {
            children: vec![
                Node { name: "bitmap".into(), ..Node::default() },
                Node { name: "duration_container".into(), visible: false, ..Node::default() },
            ],
            ..Node::default()
        };
        let mut g = grid();
        g.items[1].active = true;
        g.items[1].seconds_left = 30;
        let nodes = grid_nodes(&template, &g);
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].find("bitmap").and_then(|b| b.var("asset_uri")), Some(REMOVE_ICON));
        assert_eq!(nodes[2].find("bitmap").and_then(|b| b.var("asset_uri")), Some("fx_icon_9_png"));
        assert!(nodes[2].find("duration_container").is_some_and(|n| n.visible));
        assert!(!nodes[1].find("duration_container").is_some_and(|n| n.visible));
        assert!(grid_nodes(&template, &EffectsGrid::default()).is_empty());
    }

    #[test]
    fn the_shown_countdown_repeats_its_first_second_like_the_reference_timer() {
        let mut g = grid();
        g.items[0].active = true;
        g.select(Some(1), NO_EFFECT, 10.0);
        assert_eq!((g.shown_seconds(10.5), g.shown_seconds(11.0), g.shown_seconds(12.0), g.shown_seconds(13.9)), (60, 60, 59, 58));
    }

    #[test]
    fn time_text_follows_the_editor_keys() {
        let texts = |key: &str| match key {
            "avatareditor.effects.active.timeleft" => Some("%time_left% left".to_string()),
            "avatareditor.effects.active.permanent" => Some("Permanent".to_string()),
            _ => None,
        };
        assert_eq!(time_text(125, false, &texts), "02:05 left");
        assert_eq!(time_text(125, true, &texts), "Permanent");
    }
}
