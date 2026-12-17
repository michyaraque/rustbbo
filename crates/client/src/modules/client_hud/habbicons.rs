use render::Quad;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use crate::habbicons::picker::{Picker, PickerClick, PickerStyle};
use crate::habbicons::{Habbicons, ImageKey, OPEN_LINK, placed_quad};
use crate::host::{Ctx, Event, Focus};

pub const BUTTON: &str = "chat_extra_button";
pub const SET_ICON: &str = "chat_extra_set_icon";
pub const SEARCH_FIELD: &str = "habbicon_search";
const COUNTER: &str = "unseen_counter";
const SCREEN_LEFT_BORDER: i32 = 92;
const POPUP_OFFSET: i32 = 55;
const COUNTER_MARGIN: i32 = 2;
const STYLE: PickerStyle = PickerStyle {
    columns: 5,
    slot: 42,
    spacing: 2,
    min_height: 91,
    max_height: 292,
    top_bar: 42,
    bottom_padding: 6,
    filled: 4280229663,
    empty: 4281611316,
    hover: 4280953386,
    blends: None,
    colored_fallback: true,
};

#[derive(Default)]
pub struct ChatHabbicons {
    pub picker: Option<Picker>,
    set_icon: Vec<Quad>,
    counter: Option<usize>,
}

pub enum Outcome {
    None,
    Handled,
    HideStyles,
}

impl ChatHabbicons {
    pub fn visible(&self) -> bool {
        self.picker.as_ref().is_some_and(Picker::visible)
    }

    fn picker(&mut self, ctx: &Ctx) -> Option<&mut Picker> {
        if self.picker.is_none() {
            let boot = ctx.state.boot.as_ref()?;
            let ui = &boot.content.ui;
            self.picker = Some(Picker::new(&ui.habbicons.selector, &ui.unseen_counter.root, STYLE));
        }
        self.picker.as_mut()
    }

    pub fn hide(&mut self, ctx: &mut Ctx, reset_unseen: bool) {
        let Some(picker) = self.picker.as_mut().filter(|p| p.visible()) else { return };
        picker.hide(&mut ctx.state.habbicons, reset_unseen);
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(super::NAME, SEARCH_FIELD)) {
            ctx.state.focus = None;
        }
    }

    fn focus(ctx: &mut Ctx, query: &str) {
        ctx.state.focus = Some(Focus::new(super::NAME, SEARCH_FIELD, query));
    }

    pub fn click(&mut self, ctx: &mut Ctx, window: &Window, x: i32, y: i32) -> Outcome {
        if !ctx.state.habbicons.enabled {
            return Outcome::None;
        }
        if let Some(picker) = self.picker.as_ref().filter(|p| p.contains(x, y)) {
            let click = picker.window.hit(x, y).and_then(|p| picker.classify(&p));
            match click {
                Some(PickerClick::Habbicon(id)) => {
                    let store = &mut ctx.state.habbicons.store;
                    store.remove_unseen(id);
                    store.note_used(id);
                    ctx.send("TriggerHabbicon", |w| {
                        w.int(id);
                    });
                    if !ctx.state.modifiers.shift {
                        self.hide(ctx, false);
                    }
                }
                Some(PickerClick::OpenHub) => {
                    self.open_hub(ctx);
                    self.hide(ctx, true);
                }
                Some(PickerClick::Clear) => {
                    if let Some(p) = self.picker.as_mut() {
                        p.set_query("");
                    }
                    Self::focus(ctx, "");
                }
                Some(PickerClick::Search) => {
                    let query = self.picker.as_ref().map(|p| p.query().to_string()).unwrap_or_default();
                    Self::focus(ctx, &query);
                }
                None => {}
            }
            return Outcome::Handled;
        }
        let on_button = window.contains(x, y) && window.hit(x, y).is_some_and(|p| p.iter().any(|n| n == BUTTON));
        if on_button {
            if self.visible() {
                self.hide(ctx, true);
            } else if let Some(picker) = self.picker(ctx) {
                picker.show();
                let query = picker.query().to_string();
                Self::focus(ctx, &query);
            }
            return Outcome::HideStyles;
        }
        self.hide(ctx, true);
        Outcome::None
    }

    fn open_hub(&mut self, ctx: &mut Ctx) {
        ctx.state.habbicons.store.reset_unseen();
        ctx.emit(Event::ClientLink(OPEN_LINK.into()));
    }

    pub fn cancel(&mut self, ctx: &mut Ctx) {
        if let Some(picker) = self.picker.as_mut().filter(|p| p.visible() && !p.query().is_empty()) {
            picker.set_query("");
            Self::focus(ctx, "");
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some(picker) = self.picker.as_mut().filter(|p| p.visible()) {
            picker.hover(x, y);
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32) -> bool {
        self.picker.as_mut().is_some_and(|p| p.visible() && p.wheel(x, y, steps))
    }

    pub fn sync(&mut self, ctx: &mut Ctx) {
        let Some(picker) = self.picker.as_mut().filter(|p| p.visible()) else { return };
        let focus = ctx.state.focus.as_mut().filter(|f| f.is(super::NAME, SEARCH_FIELD));
        let focused = focus.is_some();
        if let Some(focus) = focus {
            if focus.text.chars().count() > crate::habbicons::picker::MAX_QUERY {
                focus.text = focus.text.chars().take(crate::habbicons::picker::MAX_QUERY).collect();
            }
            picker.set_query(&focus.text);
        }
        picker.set_input(focused);
    }

    pub fn place(&mut self, anchor: Rect) {
        let Some(picker) = self.picker.as_mut() else { return };
        let height = picker.window.root.rect.h;
        let mut x = anchor.x;
        if x < SCREEN_LEFT_BORDER {
            x = SCREEN_LEFT_BORDER;
        }
        let y = (anchor.y + anchor.h - POPUP_OFFSET - height).max(0);
        picker.window.origin = (x - picker.window.root.rect.x, y - picker.window.root.rect.y);
    }

    pub fn update_button(&mut self, window: &mut Window, habbicons: &mut Habbicons, assets: &mut crate::engine::assets::AssetStore, counter: &Node) {
        let enabled = habbicons.enabled;
        window.show(BUTTON, enabled);
        self.set_icon.clear();
        let collection = enabled.then(|| set_icon_collection(habbicons)).flatten();
        let tex = collection.and_then(|id| habbicons.library.image(assets, ImageKey::Collection { id, outlined: true }));
        if let (Some(tex), Some(node)) = (tex, window.root.find(SET_ICON)) {
            self.set_icon.push(placed_quad(tex, node));
        }
        window.show(SET_ICON, !self.set_icon.is_empty());
        let count = if enabled && !self.visible() { habbicons.store.unseen_count() } else { 0 };
        if self.counter == Some(count) {
            return;
        }
        self.counter = Some(count);
        let Some(button) = window.node_mut(BUTTON) else { return };
        if !button.children.iter().any(|c| &*c.name == COUNTER) {
            let mut node = counter.clone();
            node.name = COUNTER.into();
            node.rect.x = button.rect.w - node.rect.w - COUNTER_MARGIN;
            node.rect.y = COUNTER_MARGIN;
            button.children.push(node);
        }
        if let Some(node) = button.children.iter_mut().find(|c| &*c.name == COUNTER) {
            node.visible = count > 0;
            if let Some(text) = node.find_mut("count") {
                text.caption = count.to_string();
            }
        }
    }

    pub fn set_icon(&self) -> &[Quad] {
        &self.set_icon
    }
}

fn set_icon_collection(habbicons: &Habbicons) -> Option<i32> {
    let store = &habbicons.store;
    if !store.loaded_shop() {
        return None;
    }
    let from_recent = store.recent().first().copied().filter(|&id| id > 0).and_then(|id| {
        store
            .shop_item(id)
            .map(|h| h.collection_id)
            .filter(|&c| c > 0)
            .or_else(|| store.collections().iter().find(|c| c.reward_habbicon_id == id).map(|c| c.collection_id))
    });
    from_recent.or_else(|| store.collections().first().map(|c| c.collection_id)).filter(|&id| id > 0)
}
