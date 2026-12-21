use assets::image::Rgba;
use render::Quad;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::host::Frame;
use crate::imaging::canvas::Canvas;
use crate::windows::{WindowPainter, autosize, text_height};

const ITEM_SPACING: i32 = 10;
const VERTICAL_SPACE: i32 = 71;
const IMAGE: &str = "imageLoader";
const PREVIOUS: &str = "previousButton";
const NEXT: &str = "nextButton";
const BACKGROUND: &str = "bgBorder";
const BUTTONS: &str = "buttonContainer";
const SENDER_BUTTON: &str = "senderNameButton";
const SENDER: &str = "senderName";
const CREATED: &str = "creationDate";
const CAPTION: &str = "captionText";
const MODERATION: &str = "moderationText";
const NAME_INSET: i32 = 3;
const TEXT_GUTTER: i32 = 4;
const OUTLINE: i32 = 1;
const EDGE: i32 = 50;
const SIDE_MARGIN: i32 = 100;
const END_MARGIN: i32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Remove,
    Report,
    MakeOwn,
    Sender,
    Next,
    Previous,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "closebutton" => Some(Click::Close),
        "removebutton" => Some(Click::Remove),
        "reportButton" => Some(Click::Report),
        "makeOwnButton" => Some(Click::MakeOwn),
        SENDER_BUTTON => Some(Click::Sender),
        NEXT => Some(Click::Next),
        PREVIOUS => Some(Click::Previous),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Buttons {
    pub remove: bool,
    pub report: bool,
    pub browse: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sender {
    pub name: String,
    pub date: String,
}

pub struct PhotoWindow {
    pub window: Window,
    canvas: Canvas,
    image: (i32, i32),
    browse: bool,
}

fn outlined(image: &Rgba) -> Rgba {
    let (width, height) = (image.width + 2, image.height + 2);
    let sample = |x: i64, y: i64| {
        let inside = x >= 0 && y >= 0 && x < i64::from(image.width) && y < i64::from(image.height);
        inside.then(|| {
            let at = ((y * i64::from(image.width) + x) * 4) as usize;
            [image.pixels[at], image.pixels[at + 1], image.pixels[at + 2], image.pixels[at + 3]]
        })
    };
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..i64::from(height) {
        for x in 0..i64::from(width) {
            let edge = [(0, 1), (1, 0), (1, 2), (2, 1)].iter().filter_map(|&(dx, dy)| sample(x - dx, y - dy)).map(|px| px[3]).max();
            let outline = [0, 0, 0, edge.unwrap_or_default()];
            let px = sample(x - 1, y - 1).map_or(outline, |px| {
                let rest = u32::from(u8::MAX - px[3]);
                std::array::from_fn(|i| px[i].saturating_add((u32::from(outline[i]) * rest / u32::from(u8::MAX)) as u8))
            });
            pixels.extend_from_slice(&px);
        }
    }
    Rgba { width, height, pixels }
}

fn place(window: &mut Window, name: &str, at: impl FnOnce(&Rect) -> (i32, i32)) {
    if let Some(node) = window.node_mut(name) {
        (node.rect.x, node.rect.y) = at(&node.rect);
    }
}

impl PhotoWindow {
    pub fn new(template: &Node) -> Self {
        let mut window = Window::new(template.clone());
        window.show("shareArea", false);
        let size = window.root.find(IMAGE).map_or((1, 1), |n| ((n.rect.w - 2 * OUTLINE).max(1), (n.rect.h - 2 * OUTLINE).max(1)));
        Self { window, canvas: Canvas::new("wall_photo"), image: size, browse: false }
    }

    pub fn clear(&mut self, buttons: Buttons, assets: &mut AssetStore) {
        self.browse = buttons.browse;
        self.window.show("removeButtonContainer", buttons.remove);
        self.window.show("reportButtonContainer", buttons.report);
        self.window.show(SENDER_BUTTON, false);
        self.window.show(MODERATION, false);
        for name in [CAPTION, SENDER, CREATED] {
            self.window.caption(name, "");
        }
        let (width, height) = (self.image.0 as u32, self.image.1 as u32);
        let black = Rgba { width, height, pixels: [0, 0, 0, u8::MAX].repeat((width * height) as usize) };
        self.show_image(&black, assets);
    }

    pub fn show_image(&mut self, image: &Rgba, assets: &mut AssetStore) {
        self.image = (image.width as i32, image.height as i32);
        self.canvas.show(assets, outlined(image));
    }

    pub fn describe(&mut self, sender: Option<Sender>, caption: String) {
        if let Some(sender) = sender {
            self.window.caption(SENDER, sender.name);
            self.window.caption(CREATED, sender.date);
            self.window.show(SENDER_BUTTON, true);
        }
        self.window.caption(CAPTION, caption);
    }

    pub fn show_moderated(&mut self) {
        self.window.show(MODERATION, true);
    }

    pub fn arrange(&mut self, screen: (i32, i32), ui: &UiContent, text: &mut TextCache) {
        autosize(&mut self.window, ui, text);
        if let Some(node) = self.window.node_mut(MODERATION) {
            node.rect.h = text_height(ui, text, node) + TEXT_GUTTER;
        }
        let arrow = self.window.root.find(PREVIOUS).map_or(0, |n| n.rect.w);
        let picture = Rect::new(ITEM_SPACING * 2 + arrow, VERTICAL_SPACE, self.image.0 + 2 * OUTLINE, self.image.1 + 2 * OUTLINE);
        let (right, bottom) = (picture.x + picture.w, picture.y + picture.h);
        let size = (picture.w + ITEM_SPACING * 4 + arrow * 2, picture.h + VERTICAL_SPACE * 2);
        if let Some(node) = self.window.node_mut(IMAGE) {
            node.rect = picture;
        }
        (self.window.root.rect.w, self.window.root.rect.h) = size;
        if let Some(background) = self.window.node_mut(BACKGROUND) {
            background.resize(size.0, size.1);
            (background.rect.x, background.rect.y) = (0, 0);
        }
        place(&mut self.window, SENDER_BUTTON, |r| (right - r.w - NAME_INSET, bottom));
        place(&mut self.window, CREATED, |_| (picture.x + NAME_INSET, bottom));
        place(&mut self.window, BUTTONS, |r| (size.0 - r.w, 0));
        let visible = if size.1 > screen.1 { screen.1 } else { size.1 };
        place(&mut self.window, PREVIOUS, |r| (ITEM_SPACING, visible / 2 - r.h / 2));
        place(&mut self.window, NEXT, |r| (right + ITEM_SPACING, visible / 2 - r.h / 2));
        for name in [PREVIOUS, NEXT] {
            self.window.show(name, self.browse);
        }
        let wide = screen.0 - SIDE_MARGIN < self.image.0;
        let tall = screen.1 - END_MARGIN < self.image.1;
        let origin = (if wide { EDGE } else { (screen.0 - size.0) / 2 }, if tall { EDGE } else { (screen.1 - size.1) / 2 });
        let root = self.window.root.rect;
        self.window.origin = (origin.0 - root.x, origin.1 - root.y);
    }

    pub fn dispose(&mut self, assets: &mut AssetStore) {
        self.canvas.clear(assets);
    }

    pub fn draw(&mut self, ui: &UiContent, assets: &mut AssetStore, text: &mut TextCache, stage: &mut ui::window::Frame, frame: &mut Frame) {
        let image: Vec<Quad> = self.canvas.quad(assets).into_iter().collect();
        let bitmaps: [(&str, &[Quad]); 1] = [(IMAGE, &image)];
        WindowPainter::new(ui, assets, text, &mut frame.overlay).with_bitmaps(&bitmaps).window(&mut self.window, stage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_get_a_one_pixel_outline_without_corners() {
        let picture = outlined(&Rgba { width: 1, height: 1, pixels: vec![9, 8, 7, 255] });
        let alphas: Vec<u8> = picture.pixels.iter().skip(3).step_by(4).copied().collect();
        assert_eq!(alphas, [0, 255, 0, 255, 255, 255, 0, 255, 0]);
        assert_eq!(picture.pixels[16..20], [9, 8, 7, 255]);
    }

    #[test]
    fn clicks_follow_the_reference_names() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "buttonContainer", "removeButtonContainer", "removebutton"])), Some(Click::Remove));
        assert_eq!(classify(&path(&["", "senderNameButton"])), Some(Click::Sender));
        assert_eq!(classify(&path(&[""])), None);
    }
}
