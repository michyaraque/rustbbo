use assets::gamedata::Variables;
use proto::messages::WiredUiConfiguration;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::{Context, Window};

use super::keyboard_layout::{self as layout, ARROWS, CHAT_KEY, ROWS, WASD};
use crate::content::UiContent;

const KEY_WIDTH: i32 = 34;
const KEY_HEIGHT: i32 = 30;
const GAP: i32 = 4;
const GROUP_GAP: i32 = 5;
const MAX_COLUMNS: i32 = 6;
const SPLIT: i32 = 16;
const RIGHT_MARGIN: i32 = 100;
const MIN_WIDTH: i32 = 200;
const SIDE: i32 = 20;
const SPACE_MAX: i32 = 160;
const TOP: i32 = 10;
const BOTTOM: i32 = 6;
const FIRST_REPEAT_MS: f64 = 500.0;
const REPEAT_MS: f64 = 100.0;
const PRESSED_COLOR: u32 = 0xFFB8_E2FC;
const KEY_COLOR: u32 = 0xFFFF_FFFF;
const ARROW_COLOR: u32 = 0xFF00_0000;
const AZERTY: i32 = 1;
const KEY_PREFIX: &str = "wired_keyboard_key_";
const TRANSPARENCY: &str = "transparency_button";
const BACKGROUND: &str = "keyboard_background";
const TRANSLUCENT: f32 = 0.3;
const ICON_WIDTH: i32 = 38;
const ICON_SHIFT: i32 = 4;

#[derive(Debug, Clone, Copy, Default)]
struct Key {
    code: i32,
    shown: bool,
    rect: Rect,
    by_keyboard: bool,
    by_mouse: bool,
    next: f64,
}

impl Key {
    fn held(&self) -> bool {
        self.by_keyboard || self.by_mouse
    }
}

pub enum Click {
    Transparency,
    Key(i32),
}

pub struct Keyboard {
    pub window: Window,
    pub data: WiredUiConfiguration,
    template: Node,
    keys: Vec<Key>,
    held: Vec<i32>,
    layout: i32,
    pub chat_pending: bool,
    pub handed_to_chat: bool,
    translucent: bool,
}

fn swap(code: i32, layout: i32) -> i32 {
    if layout != AZERTY {
        return code;
    }
    match code {
        87 => 90,
        90 => 87,
        65 => 81,
        81 => 65,
        other => other,
    }
}

impl Keyboard {
    pub fn new(ui: &UiContent) -> Self {
        let mut root = ui.wired_ui.keyboard.root.clone();
        let template = take(&mut root, "key_template").unwrap_or_default();
        raise_to_frame(&mut root);
        if let Some(icon) = root.find_mut("header_icon") {
            icon.vars.insert("asset_uri".into(), "dialog_icons_keyboard".into());
            icon.rect.w = ICON_WIDTH;
            icon.rect.x -= ICON_SHIFT;
        }
        let keys = layout::keys().map(|code| Key { code, ..Key::default() }).collect();
        let mut window = Window::new(root).in_context(Context::Widgets);
        window.visible = false;
        Self { window, data: WiredUiConfiguration::default(), template, keys, held: Vec::new(), layout: 0, chat_pending: false, handed_to_chat: false, translucent: false }
    }

    fn target(&self, code: i32) -> i32 {
        if self.data.bind_wasd_to_arrows { layout::bound(code) } else { code }
    }

    fn has(&self, code: i32) -> bool {
        layout::input_name(code).is_some() && self.data.keys.contains(&self.target(code))
    }

    fn arrows(&self) -> bool {
        ARROWS.iter().any(|&c| self.has(c))
    }

    fn physical(&self, code: i32) -> i32 {
        if self.data.bind_wasd_to_arrows { swap(code, self.layout) } else { code }
    }

    pub fn show(&mut self, ui: &UiContent, texts: &Variables, data: WiredUiConfiguration, layout: i32, desktop: (i32, i32)) {
        self.reset();
        self.data = data;
        self.layout = layout;
        let arrows = self.arrows();
        for i in 0..self.keys.len() {
            let code = self.keys[i].code;
            let navigation = ARROWS.contains(&code) || (self.data.bind_wasd_to_arrows && WASD.contains(&code));
            self.keys[i].shown = self.has(code) || (arrows && navigation);
        }
        let title = if self.data.title.is_empty() { texts.get("wired.ui.default.title.3").unwrap_or_default() } else { self.data.title.clone() };
        self.window.root.set_caption(&title);
        self.layout_keys();
        self.render(ui);
        self.window.center(desktop);
        self.window.origin.0 = (desktop.0 - self.window.root.rect.w - RIGHT_MARGIN).max(0) - self.window.root.rect.x;
        self.window.visible = true;
    }

    pub fn set_layout(&mut self, ui: &UiContent, layout: i32) {
        if self.layout != layout {
            self.reset();
            self.layout = layout;
            self.render(ui);
        }
    }

    fn place(&mut self, code: i32, x: i32, y: i32, w: i32) {
        if let Some(k) = self.keys.iter_mut().find(|k| k.code == code) {
            k.rect = Rect::new(x, y, w, KEY_HEIGHT);
        }
    }

    fn rows(&mut self, codes: &[i32], width: i32, mut y: i32) -> i32 {
        let pitch = KEY_WIDTH + GAP;
        let per_row = ((width - SIDE + GAP) / pitch).clamp(1, MAX_COLUMNS) as usize;
        for chunk in codes.chunks(per_row) {
            let x0 = (width - chunk.len() as i32 * pitch + GAP) / 2;
            for (f, &code) in chunk.iter().enumerate() {
                self.place(code, x0 + f as i32 * pitch, y, KEY_WIDTH);
            }
            y += KEY_HEIGHT + GAP;
        }
        y
    }

    fn cross(&mut self, codes: [i32; 4], x: i32, y: i32) {
        for (s, &code) in codes.iter().enumerate() {
            let column = if s == 0 { 1 } else { s as i32 - 1 };
            let row = if s == 0 { 0 } else { KEY_HEIGHT + GAP };
            self.place(code, x + column * (KEY_WIDTH + GAP), y + row, KEY_WIDTH);
        }
    }

    fn layout_keys(&mut self) {
        let (space, enter, arrows) = (self.has(32), self.has(13), self.arrows());
        let both = self.data.bind_wasd_to_arrows && arrows;
        let cross = 3 * KEY_WIDTH + 2 * GAP;
        let navigation = if both { 2 * cross + SPLIT } else { cross };
        let listed: Vec<i32> = ROWS.iter().flat_map(|r| r.iter().copied()).filter(|&c| self.has(c) && !(both && WASD.contains(&c))).collect();
        let digits: Vec<i32> = listed.iter().copied().filter(|c| (48..=57).contains(c)).collect();
        let letters: Vec<i32> = listed.iter().copied().filter(|c| (65..=90).contains(c)).collect();
        let columns = MAX_COLUMNS.min(digits.len().max(letters.len()) as i32);
        let width = MIN_WIDTH.max(navigation + SIDE).max(columns * (KEY_WIDTH + GAP) - GAP + SIDE);
        let mut y = self.rows(&digits, width, TOP);
        if !digits.is_empty() && !letters.is_empty() {
            y += GROUP_GAP;
        }
        y = self.rows(&letters, width, y);
        if arrows {
            if !digits.is_empty() || !letters.is_empty() {
                y += GROUP_GAP;
            }
            let mut x = (width - navigation) / 2;
            if both {
                self.cross(WASD, x, y);
                x += cross + SPLIT;
            }
            self.cross(ARROWS, x, y);
            y += 2 * (KEY_HEIGHT + GAP);
        }
        if space || enter {
            if !digits.is_empty() || !letters.is_empty() || arrows {
                y += GROUP_GAP;
            }
            let enter_w = if enter { KEY_WIDTH * layout::units(13) } else { 0 };
            let between = if space && enter { GAP } else { 0 };
            let space_w = if space { SPACE_MAX.min(width - SIDE - enter_w - between) } else { 0 };
            let x = (width - space_w - between - enter_w) / 2;
            if space {
                self.place(32, x, y, space_w);
            }
            if enter {
                self.place(13, x + space_w + between, y, enter_w);
            }
            y += KEY_HEIGHT + GAP;
        }
        let height = y + BOTTOM;
        let root = &mut self.window.root;
        let (content_w, content_h) = root.find_tag("_CONTENT").map_or((0, 0), |c| (c.rect.w, c.rect.h));
        let (w, h) = (root.rect.w + width - content_w, root.rect.h + height - content_h);
        root.resize(w, h);
    }

    fn pressed(&self, code: i32) -> bool {
        let target = self.target(code);
        self.held.iter().any(|&c| self.target(c) == target)
    }

    pub fn render(&mut self, _ui: &UiContent) {
        let mut nodes = Vec::new();
        for key in self.keys.iter().filter(|k| k.shown) {
            let mut node = self.template.clone();
            node.visible = true;
            node.name = format!("{KEY_PREFIX}{}", key.code).into();
            node.width_limits = (key.rect.w, key.rect.w);
            node.resize(key.rect.w, KEY_HEIGHT);
            node.rect.x = key.rect.x;
            node.rect.y = key.rect.y;
            node.color = Some(if self.pressed(key.code) { PRESSED_COLOR } else { KEY_COLOR });
            match layout::arrow(key.code) {
                Some(style) => {
                    node.set_caption("");
                    let vertical = key.code == 38 || key.code == 40;
                    let (w, h) = if vertical { (9, 10) } else { (10, 9) };
                    node.children.push(Node {
                        kind: "icon".into(),
                        name: "key_arrow".into(),
                        style: style as i32,
                        rect: Rect::new((key.rect.w - w) / 2, (KEY_HEIGHT - h) / 2, w, h),
                        color: Some(ARROW_COLOR),
                        params: ui::param::PARENT_CONTEXT,
                        ..Node::default()
                    });
                }
                None => node.set_caption(&layout::label(self.physical(key.code))),
            }
            if !self.has(key.code) {
                crate::windows::disable_section(&mut node, true);
            }
            nodes.push(node);
        }
        if let Some(content) = self.window.root.find_tag_mut("_CONTENT") {
            content.children.retain(|c| !c.name.starts_with(KEY_PREFIX));
            content.children.extend(nodes);
        }
        self.window.root.blend = if self.translucent { TRANSLUCENT } else { 1.0 };
        self.window.arrange();
    }

    pub fn clicked(&self, path: &[String]) -> Option<Click> {
        if path.iter().any(|p| p == TRANSPARENCY) {
            return Some(Click::Transparency);
        }
        path.iter().find_map(|p| p.strip_prefix(KEY_PREFIX)).and_then(|c| c.parse().ok()).map(Click::Key)
    }

    pub fn toggle_transparency(&mut self) {
        self.translucent = !self.translucent;
    }

    fn by_key_code(&self, code: i32) -> Option<i32> {
        let code = if (96..=105).contains(&code) { code - 48 } else { code };
        self.keys.iter().find(|k| self.physical(k.code) == code).map(|k| k.code)
    }

    pub fn key_down(&mut self, code: i32, now: f64) -> Option<String> {
        if code == CHAT_KEY {
            self.reset();
            self.chat_pending = true;
            return None;
        }
        let key = self.by_key_code(code)?;
        self.press(key, true, now)
    }

    pub fn key_up(&mut self, code: i32) -> bool {
        if code == CHAT_KEY && std::mem::take(&mut self.chat_pending) {
            return true;
        }
        if let Some(key) = self.by_key_code(code) {
            self.release(key, true);
        }
        false
    }

    pub fn press(&mut self, code: i32, by_keyboard: bool, now: f64) -> Option<String> {
        if !self.window.visible || !self.has(code) {
            return None;
        }
        let key = self.keys.iter_mut().find(|k| k.code == code && k.shown)?;
        let was = key.held();
        if by_keyboard {
            key.by_keyboard = true;
        } else {
            key.by_mouse = true;
        }
        if was {
            return None;
        }
        key.next = now + FIRST_REPEAT_MS;
        self.held.push(code);
        layout::input_name(self.target(code))
    }

    pub fn release(&mut self, code: i32, by_keyboard: bool) {
        let Some(key) = self.keys.iter_mut().find(|k| k.code == code) else { return };
        let was = key.held();
        if by_keyboard {
            key.by_keyboard = false;
        } else {
            key.by_mouse = false;
        }
        if was && !key.held() {
            self.held.retain(|&c| c != code);
        }
    }

    pub fn release_mouse(&mut self) {
        let held: Vec<i32> = self.held.clone();
        for code in held.into_iter().rev() {
            self.release(code, false);
        }
    }

    pub fn repeat(&mut self, now: f64) -> Option<String> {
        if !self.data.repeat_trigger_when_pressed {
            return None;
        }
        let last = *self.held.last()?;
        let target = self.target(last);
        let key = self.keys.iter_mut().find(|k| k.code == last)?;
        if now < key.next {
            return None;
        }
        key.next = now + REPEAT_MS;
        layout::input_name(target)
    }

    pub fn reset(&mut self) {
        self.held.clear();
        for k in &mut self.keys {
            k.by_keyboard = false;
            k.by_mouse = false;
            k.next = 0.0;
        }
    }

    pub fn holding(&self) -> bool {
        !self.held.is_empty()
    }
}

fn raise_to_frame(root: &mut Node) {
    if let Some(background) = take(root, BACKGROUND) {
        root.children.insert(0, background);
    }
    let Some(close) = root.find_tag_mut("close") else { return };
    close.visible = false;
    let rect = close.rect;
    if let Some(transparency) = take(root, TRANSPARENCY) {
        root.children.push(Node { rect, ..transparency });
    }
}

fn take(node: &mut Node, name: &str) -> Option<Node> {
    if let Some(i) = node.children.iter().position(|c| &*c.name == name) {
        return Some(node.children.remove(i));
    }
    node.children.iter_mut().find_map(|c| take(c, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyboard(keys: Vec<i32>, bind: bool) -> Keyboard {
        let data = WiredUiConfiguration { keys, bind_wasd_to_arrows: bind, repeat_trigger_when_pressed: true, ..WiredUiConfiguration::default() };
        let mut window = Window::new(Node::default());
        window.visible = true;
        let keys = layout::keys().map(|code| Key { code, shown: true, ..Key::default() }).collect();
        Keyboard { window, data, template: Node::default(), keys, held: Vec::new(), layout: 0, chat_pending: false, handed_to_chat: false, translucent: false }
    }

    #[test]
    fn wasd_presses_send_the_arrow_inputs_and_repeat() {
        let mut k = keyboard(vec![37, 38], true);
        assert_eq!(k.key_down(65, 0.0).as_deref(), Some("key_left"));
        assert_eq!(k.key_down(65, 10.0), None);
        assert_eq!(k.repeat(400.0), None);
        assert_eq!(k.repeat(500.0).as_deref(), Some("key_left"));
        assert_eq!(k.repeat(550.0), None);
        assert_eq!(k.repeat(600.0).as_deref(), Some("key_left"));
        k.key_up(65);
        assert!(!k.holding());
        assert_eq!(k.key_down(81, 0.0), None);
    }

    #[test]
    fn the_transparency_button_takes_the_place_of_the_close_button() {
        let named = |name: &str, rect: Rect| Node { name: name.into(), rect, ..Node::default() };
        let place = Rect::new(200, 9, 19, 20);
        let content = Node { children: vec![named(BACKGROUND, Rect::new(3, 47, 224, 129)), named(TRANSPARENCY, Rect::default()), named("key", Rect::default())], ..named("content", Rect::default()) };
        let close = Node { tags: vec!["close".into()], ..named("close", place) };
        let mut root = Node { children: vec![content, close], ..Node::default() };
        raise_to_frame(&mut root);
        let order: Vec<(&str, bool)> = root.children.iter().map(|child| (&*child.name, child.visible)).collect();
        assert_eq!(order, [(BACKGROUND, true), ("content", true), ("close", false), (TRANSPARENCY, true)]);
        assert_eq!((root.children[3].rect, root.children[1].children.len()), (place, 1));
    }

    #[test]
    fn the_chat_key_hands_over_on_release() {
        let mut k = keyboard(vec![32], false);
        assert_eq!(k.key_down(CHAT_KEY, 0.0), None);
        assert!(k.key_up(CHAT_KEY));
        assert!(!k.key_up(CHAT_KEY));
    }
}
