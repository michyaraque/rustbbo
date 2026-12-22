use assets::gamedata::Variables;
use ui::layout::Node;
use ui::window::Window;

use super::layout::Env;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;

pub(super) struct ClientEnv<'a> {
    pub(super) ui: &'a UiContent,
    pub(super) text: &'a mut TextCache,
    pub(super) assets: &'a mut AssetStore,
    pub(super) texts: &'a Variables,
    pub(super) views: &'a mut crate::views::Views,
    pub(super) pending: bool,
}

impl Env for ClientEnv<'_> {
    fn fit(&mut self, node: &mut Node) {
        let mut window = Window::new(std::mem::take(node));
        crate::windows::autosize(&mut window, self.ui, self.text);
        *node = window.root.into_node();
    }

    fn has_asset(&self, name: &str) -> bool {
        self.ui.url(name).is_some()
    }

    fn image_size(&mut self, name: &str) -> Option<(i32, i32)> {
        let ui = self.ui;
        match self.assets.image(name, || ui.url(name)) {
            Some(tex) => Some((tex.w as i32, tex.h as i32)),
            None => {
                self.pending |= !self.assets.is_failed(name);
                None
            }
        }
    }

    fn text(&self, key: &str) -> Option<String> {
        self.texts.get(key)
    }

    fn font_size(&self, node: &Node) -> i32 {
        ui::spec::text_spec(node, &self.ui.theme.text).size as i32
    }

    fn view(&mut self, name: &str) -> Option<Node> {
        self.views.root(name, self.ui, self.texts, self.text, &[])
    }
}
