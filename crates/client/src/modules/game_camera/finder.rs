use render::Quad;
use ui::animation::{DelayedFade, Fading};
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use super::pixels::{filled, framed};
use super::slots::{PhotoSlots, SLOTS};
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::host::Frame;
use crate::imaging::canvas::Canvas;
use crate::scene::capture::{Finder, RoomCapture};
use crate::windows::WindowPainter;

const ASSET_URI: &str = "asset_uri";
const IMAGE: &str = "image";
const FLASH: &str = "flash";
const RELEASE: &str = "button_release";
const RELEASE_BITMAP: &str = "release_bitmap";
const PHOTO_BORDER: &str = "photo_border";
const DELETE: &str = "delete_photo_button";
const SLOT_CONTAINER: &str = "slot_container";
const BORDER_SHIFT: (i32, i32) = (-1, -3);
const FLASH_MS: f64 = 350.0;
const EMPTY_SLOT: u32 = 0xD2_D2_D2;
const SLOT_BORDER: u32 = 1;
const SLOT_IMAGES: [&str; SLOTS] = ["cameraSlot_0", "cameraSlot_1", "cameraSlot_2", "cameraSlot_3", "cameraSlot_4"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Edit,
    Delete,
    Help,
    Release,
    Photo(usize),
    ChooseSlot(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Live,
    Preview,
}

fn slot_of(name: &str, prefix: &str) -> Option<usize> {
    name.strip_prefix(prefix)?.parse().ok().filter(|&index| index < SLOTS)
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" => Some(Click::Close),
        "button_editor" => Some(Click::Edit),
        DELETE => Some(Click::Delete),
        "header_button_help" => Some(Click::Help),
        RELEASE => Some(Click::Release),
        name => slot_of(name, "cameraButton_").map(Click::Photo).or_else(|| slot_of(name, "chooseSlotButton_").map(Click::ChooseSlot)),
    })
}

pub struct Env<'a> {
    pub assets: &'a mut AssetStore,
    pub text: &'a mut TextCache,
    pub ui: &'a mut ui::window::Frame,
    pub now_ms: f64,
}

pub struct ViewFinder {
    pub window: Window,
    pub mode: Mode,
    preview: Canvas,
    slots: [Canvas; SLOTS],
    flash: Option<DelayedFade>,
}

fn set_asset(window: &mut Window, name: &str, asset: &str) {
    if let Some(node) = window.node_mut(name) {
        node.vars.insert(ASSET_URI.into(), asset.into());
    }
}

impl ViewFinder {
    pub fn new(template: &Node, slots: &PhotoSlots) -> Self {
        let mut window = Window::new(template.clone());
        window.visible = false;
        window.show(SLOT_CONTAINER, !slots.is_empty());
        window.arrange();
        let mut finder = Self {
            window,
            mode: Mode::Live,
            preview: Canvas::new("preview"),
            slots: std::array::from_fn(|index| Canvas::new(format!("slot{index}"))),
            flash: None,
        };
        finder.set_mode(Mode::Live);
        finder.mark_active(slots.active());
        finder
    }

    pub fn open(&mut self, slots: &PhotoSlots, assets: &mut AssetStore, screen: (i32, i32)) {
        for index in 0..SLOTS {
            self.refresh_slot(slots, index, assets);
        }
        self.window.visible = true;
        self.window.center(screen);
        self.set_mode(Mode::Live);
    }

    pub fn dispose(&mut self, assets: &mut AssetStore) {
        self.preview.clear(assets);
        for canvas in &mut self.slots {
            canvas.clear(assets);
        }
    }

    pub fn view(&self) -> Option<Rect> {
        self.window.rect_of(IMAGE)
    }

    pub fn refresh_slot(&mut self, slots: &PhotoSlots, index: usize, assets: &mut AssetStore) {
        let Some(size) = self.window.root.find(SLOT_IMAGES[index]).map(|n| n.rect.w.unsigned_abs()) else { return };
        let image = match slots.photo(index) {
            Some(photo) => framed(&photo.image, size, SLOT_BORDER),
            None => framed(&filled(1, 1, EMPTY_SLOT), size, SLOT_BORDER),
        };
        self.slots[index].show(assets, image);
    }

    pub fn show_slots(&mut self) {
        self.window.show(SLOT_CONTAINER, true);
    }

    pub fn start_flash(&mut self, now_ms: f64) {
        self.flash = Some(DelayedFade::new(now_ms, 0.0, FLASH_MS, Fading::Fades));
    }

    pub fn show_photo(&mut self, slots: &PhotoSlots, index: usize, assets: &mut AssetStore) {
        if let Some(photo) = slots.photo(index) {
            self.preview.show(assets, (*photo.image).clone());
            self.set_mode(Mode::Preview);
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        let preview = mode == Mode::Preview;
        self.window.show("camera_crosshair", !preview);
        for name in [DELETE, "button_editor", "buyButtonBg"] {
            self.window.show(name, preview);
        }
    }

    pub fn mark_active(&mut self, active: usize) {
        for index in 0..SLOTS {
            set_asset(&mut self.window, &format!("slotImage_{index}"), if index == active { "camera_arrow_green" } else { "camera_arrow_gray" });
        }
        let (Some(container), Some(button)) = (self.window.rect_of(SLOT_CONTAINER), self.window.rect_of(&format!("cameraButton_{active}")))
        else {
            return;
        };
        let (x, y) = (button.x - container.x + BORDER_SHIFT.0, button.y - container.y + BORDER_SHIFT.1);
        let mut right = x;
        if let Some(border) = self.window.node_mut(PHOTO_BORDER) {
            (border.rect.x, border.rect.y, border.visible) = (x, y, true);
            right += border.rect.w;
        }
        if let Some(delete) = self.window.node_mut(DELETE) {
            (delete.rect.x, delete.rect.y) = (right - delete.rect.w, y);
        }
    }

    pub fn hover(&mut self, x: i32, y: i32, pressed: bool) {
        self.window.hover(x, y, pressed);
        let over = self.window.hit(x, y).is_some_and(|path| path.iter().any(|name| name == RELEASE));
        let asset = match (over, pressed) {
            (true, true) => "camera_camera_btn_down",
            (true, false) => "camera_cam_btn_hi",
            (false, _) => "camera_camera_btn",
        };
        set_asset(&mut self.window, RELEASE_BITMAP, asset);
    }

    pub fn draw(&mut self, capture: &mut RoomCapture, ui: &UiContent, env: &mut Env, frame: &mut Frame) {
        if !self.window.visible {
            return;
        }
        self.window.keep_inside(env.ui.desktop);
        let mut image: Vec<Quad> = Vec::new();
        match (self.mode, self.view()) {
            (Mode::Live, Some(view)) => {
                capture.watch(Finder::Camera, view);
                image.extend(capture.picture(Finder::Camera).map(|tex| Quad::sprite(tex, 0.0, 0.0, false)));
            }
            _ => image.extend(self.preview.quad(env.assets)),
        }
        self.flash = self.flash.filter(|flash| !flash.gone(env.now_ms));
        let size = self.window.root.find(FLASH).map_or((0.0, 0.0), |n| (n.rect.w as f32, n.rect.h as f32));
        let flash: Vec<Quad> = self
            .flash
            .iter()
            .map(|flash| Quad::sprite(env.text.white, 0.0, 0.0, false).scaled(size.0, size.1).opacity(flash.blend(env.now_ms) as f32))
            .collect();
        let slots: [Vec<Quad>; SLOTS] = std::array::from_fn(|index| self.slots[index].quad(env.assets).into_iter().collect());
        let mut bitmaps: Vec<(&str, &[Quad])> = vec![(IMAGE, &image), (FLASH, &flash)];
        bitmaps.extend(SLOT_IMAGES.iter().zip(&slots).map(|(name, quads)| (*name, quads.as_slice())));
        WindowPainter::new(ui, env.assets, env.text, &mut frame.overlay).with_bitmaps(&bitmaps).window(&mut self.window, env.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_follow_the_reference_names() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["bgBorder", "slot_container", "cameraButton_3"])), Some(Click::Photo(3)));
        assert_eq!(classify(&path(&["bgBorder", "chooseSlotButton_0"])), Some(Click::ChooseSlot(0)));
        assert_eq!(classify(&path(&["bgBorder", "cameraButton_9"])), None);
        assert_eq!(classify(&path(&["bgBorder", "button_release"])), Some(Click::Release));
        assert_eq!(classify(&path(&["bgBorder"])), None);
    }
}
