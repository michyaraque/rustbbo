use ui::layout::Node;

use super::view::Measure;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;

pub(super) struct Measurer<'a> {
    pub(super) ui: &'a UiContent,
    pub(super) text: &'a mut TextCache,
    pub(super) assets: &'a mut AssetStore,
    pub(super) texts: &'a assets::gamedata::Variables,
}

impl Measure for Measurer<'_> {
    fn text_width(&mut self, node: &Node) -> i32 {
        crate::windows::text_width(self.ui, self.text, node)
    }

    fn image_size(&mut self, asset: &str) -> Option<(i32, i32)> {
        let ui = self.ui;
        match self.assets.peek_image(asset) {
            Some(t) => Some((t.w as i32, t.h as i32)),
            None => {
                self.assets.request_image(asset, || ui.url(asset));
                None
            }
        }
    }

    fn text(&self, key: &str) -> String {
        self.texts.get(key).unwrap_or_else(|| key.to_string())
    }
}
