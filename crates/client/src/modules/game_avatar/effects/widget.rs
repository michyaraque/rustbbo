use ui::layout::Node;
use ui::window::Window;

use super::row::{RowView, row_kind};
use crate::modules::game_avatar::avatar_effects::{AvatarEffects, Effect};
use crate::content::layouts::EffectsLayouts;

const LIST: &str = "list";
const ITEMLIST: &str = "_ITEMLIST";
const LIST_HEIGHT_MAX: i32 = 320;
const LIST_HEIGHT_MIN: i32 = 48;
const TOOLBAR_MARGIN: i32 = 2;
const HILITE: &str = "effect_hilite";

pub enum Click {
    Close,
    Select { kind: i32, in_use: bool },
}

pub struct EffectsWidget {
    pub window: Window,
    rows: Vec<RowView>,
    hovered: Option<i32>,
}

fn items(window: &mut Window) -> Option<&mut Node> {
    let list = window.node_mut(LIST)?;
    if list.find_tag(ITEMLIST).is_some() { list.find_tag_mut(ITEMLIST) } else { Some(list) }
}

impl EffectsWidget {
    pub fn new(layouts: &EffectsLayouts, toolbar_right: i32, toolbar_bottom: i32) -> Self {
        let mut window = Window::new(layouts.widget.root.clone());
        let r = window.root.rect;
        window.origin = (toolbar_right + TOOLBAR_MARGIN - r.x, toolbar_bottom - r.h - r.y);
        window.visible = false;
        Self { window, rows: Vec::new(), hovered: None }
    }

    pub fn update(&mut self, layouts: &EffectsLayouts, effects: &AvatarEffects, now: f64, texts: &impl Fn(&str) -> Option<String>) {
        let Some(list) = items(&mut self.window) else { return };
        let mut rows = Vec::with_capacity(effects.effects().len());
        let mut nodes = Vec::with_capacity(effects.effects().len());
        for effect in effects.effects() {
            let (row, node) = RowView::build(layouts, effect, now, texts);
            rows.push(row);
            nodes.push(node);
        }
        list.children = nodes;
        self.rows = rows;
        self.hovered = None;
        self.window.arrange();
        let extent = items(&mut self.window).map_or(0, |l| l.extent);
        let Some(scrollable) = self.window.node_mut(LIST) else { return };
        let height = extent.clamp(LIST_HEIGHT_MIN, LIST_HEIGHT_MAX);
        let grown = height - scrollable.rect.h;
        let width = scrollable.rect.w;
        scrollable.resize(width, height);
        if grown != 0 {
            let (w, h) = (self.window.root.rect.w, self.window.root.rect.h);
            self.window.root.resize_aligned(w, h + grown);
        }
        self.window.show("no_effects", effects.effects().is_empty());
        self.window.arrange();
    }

    pub fn tick(&mut self, effects: &AvatarEffects, now: f64, texts: &impl Fn(&str) -> Option<String>) {
        let Some(list) = items(&mut self.window) else { return };
        for (row, node) in self.rows.iter_mut().zip(list.children.iter_mut()) {
            if let Some(effect) = effects.effects().iter().find(|e| e.kind == row.kind) {
                row.tick(node, effect, now, texts);
            }
        }
    }

    fn row(&self, kind: i32) -> Option<&RowView> {
        self.rows.iter().find(|r| r.kind == kind)
    }

    pub fn hover(&mut self, effects: &AvatarEffects, x: i32, y: i32) {
        self.window.hover(x, y, false);
        let effect = |kind: i32| effects.effects().iter().find(|e| e.kind == kind);
        let over = self
            .window
            .hit(x, y)
            .and_then(|path| row_kind(&path))
            .filter(|&kind| self.row(kind).zip(effect(kind)).is_some_and(|(row, e): (&RowView, &Effect)| row.hovers(e)));
        if over == self.hovered {
            return;
        }
        for (kind, visible) in [(self.hovered, false), (over, true)] {
            let Some(kind) = kind else { continue };
            let Some(list) = items(&mut self.window) else { continue };
            let Some(node) = list.children.iter_mut().find(|n| row_kind(&[n.name.to_string()]) == Some(kind)) else { continue };
            if let Some(hilite) = node.find_mut(HILITE) {
                hilite.visible = visible;
            }
        }
        self.hovered = over;
    }

    pub fn click(&self, effects: &AvatarEffects, x: i32, y: i32) -> Option<Click> {
        let path = self.window.hit(x, y)?;
        if path.iter().any(|p| p == "close") {
            return Some(Click::Close);
        }
        let kind = row_kind(&path)?;
        let effect = effects.effects().iter().find(|e| e.kind == kind)?;
        self.row(kind).filter(|r| r.clicked(&path)).map(|_| Click::Select { kind, in_use: effect.in_use })
    }
}
