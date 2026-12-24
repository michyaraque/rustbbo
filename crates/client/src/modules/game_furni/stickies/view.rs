use plugins::events::TextPlace;
use ui::layout::Layout;
use ui::window::Window;

use super::note::{COLOR_BUTTON_NAMES, Note, background_asset};
use crate::content::UiContent;
use crate::windows::words::{Author, letting_read};

pub const TEXT_FIELD: &str = "text";
const BACKGROUND: &str = "bg";
const CLOSE: &str = "close";
const DELETE: &str = "delete";
const BLANK: &str = "stickie_blanco";
const CLOSE_IMAGE: &str = "stickie_close";
const DELETE_IMAGE: &str = "stickie_remove";
const ASSET_VAR: &str = "asset_uri";
const CARET_VAR: &str = "caret";
const IMAGE_SUFFIX: &str = ".png";
const POINTER_GAP: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Delete,
    Color(u32),
    Text,
    Nothing,
}

pub struct StickieWindow {
    pub window: Window,
    pub note: Note,
    pub field: String,
    pub drag: Option<(i32, i32)>,
}

pub fn beside(pointer: (i32, i32), size: (i32, i32), screen: (i32, i32)) -> (i32, i32) {
    let right = pointer.0 + POINTER_GAP;
    let x = if right + size.0 <= screen.0 { right } else { pointer.0 - POINTER_GAP - size.0 };
    let y = pointer.1 - size.1 / 2;
    (x.clamp(0, (screen.0 - size.0).max(0)), y.clamp(0, (screen.1 - size.1).max(0)))
}

fn is_image(ui: &UiContent, asset: &str) -> bool {
    ui.url(asset).is_some_and(|url| url.ends_with(IMAGE_SUFFIX))
}

impl StickieWindow {
    pub fn open(ui: &UiContent, layout: &Layout, note: Note, pointer: (i32, i32), screen: (i32, i32)) -> Self {
        let mut window = Window::new(layout.root.clone());
        if let Some(text) = window.node_mut(TEXT_FIELD) {
            letting_read(text, TextPlace::Note, &Author::default());
        }
        window.origin = beside(pointer, (window.root.rect.w, window.root.rect.h), screen);
        let field = note.text.clone();
        let mut view = Self { window, note, field, drag: None };
        view.show(ui);
        view
    }

    pub fn show(&mut self, ui: &UiContent) {
        let special = background_asset(&self.note.object_type);
        let (asset, color) = if is_image(ui, &special) {
            (special, None)
        } else {
            (BLANK.to_string(), u32::from_str_radix(&self.note.color_hex, 16).ok())
        };
        if let Some(bg) = self.window.node_mut(BACKGROUND) {
            bg.vars.insert(ASSET_VAR.into(), asset.into());
            bg.color = color;
        }
        if let Some(close) = self.window.node_mut(CLOSE) {
            close.vars.insert(ASSET_VAR.into(), CLOSE_IMAGE.into());
        }
        if self.note.controller
            && let Some(delete) = self.window.node_mut(DELETE)
        {
            delete.vars.insert(ASSET_VAR.into(), DELETE_IMAGE.into());
            delete.vars.insert("stretched_x".into(), "false".into());
        }
        let colors = self.note.shows_colors();
        for name in COLOR_BUTTON_NAMES {
            self.window.show(name, colors);
        }
        self.field.clone_from(&self.note.text);
        let text = self.field.clone();
        self.set_text(&text, false);
    }

    pub fn set_text(&mut self, text: &str, focused: bool) {
        if let Some(field) = self.window.node_mut(TEXT_FIELD) {
            text.clone_into(&mut field.caption);
            field.vars.insert(CARET_VAR.into(), if focused { "true" } else { "false" }.into());
        }
    }

    pub fn click(&self, path: &[String]) -> Click {
        let Some(name) = path.last() else { return Click::Nothing };
        if COLOR_BUTTON_NAMES.contains(&name.as_str()) {
            let node = self.window.root.find(name);
            return node.filter(|n| n.visible).and_then(|n| n.color).map_or(Click::Nothing, Click::Color);
        }
        match name.as_str() {
            CLOSE => Click::Close,
            DELETE if self.note.controller => Click::Delete,
            TEXT_FIELD => Click::Text,
            _ => Click::Nothing,
        }
    }
}
