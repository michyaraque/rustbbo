use std::hash::{Hash, Hasher};

use ui::skin::Rect;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::host::Ctx;
use crate::imaging::badge_slots::BadgeSlots;

const ASSET_URI: &str = "asset_uri";
const LIST: &str = "block_results";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub node: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    pub node: String,
    pub code: String,
}

#[derive(Debug)]
struct Tile {
    block: usize,
    picture: Picture,
    badge: Option<Badge>,
}

#[derive(Debug, Default)]
pub struct Pictures(Vec<Picture>);

impl Pictures {
    pub fn want(&mut self, picture: Picture) {
        self.0.push(picture);
    }

    pub fn resolve(&mut self, window: &mut Window, assets: &mut AssetStore, ui: &UiContent) {
        if self.0.is_empty() {
            return;
        }
        let mut changed = false;
        self.0.retain(|picture| {
            if assets.peek_image(&picture.url).is_some() {
                if let Some(node) = window.node_mut(&picture.node) {
                    node.vars.insert(ASSET_URI.into(), picture.url.as_str().into());
                }
                changed = true;
                return false;
            }
            let Some(url) = ui.url(&picture.url) else { return false };
            assets.request_image(&picture.url, || Some(url));
            !assets.is_failed(&picture.url)
        });
        if changed {
            window.arrange();
        }
    }
}

#[derive(Debug, Default)]
pub struct Tiles {
    hidden: Vec<Tile>,
    pictures: Pictures,
    badges: BadgeSlots,
    seen: Option<u64>,
}

fn view_key(window: &Window, viewport: Rect) -> u64 {
    let scroll = window.root.find(LIST).and_then(|list| list.find_tag("_ITEMLIST")).map_or(0, |items| items.scroll);
    let mut hasher = ahash::AHasher::default();
    (scroll, viewport.w, viewport.h).hash(&mut hasher);
    hasher.finish()
}

impl Tiles {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn clear_block(&mut self, block: usize) {
        self.hidden.retain(|tile| tile.block != block);
        self.seen = None;
    }

    pub fn want(&mut self, block: usize, picture: Picture, badge: Option<Badge>) {
        self.hidden.push(Tile { block, picture, badge });
        self.seen = None;
    }

    fn reveal(&mut self, window: &Window) {
        let Some(viewport) = window.rect_of(LIST).filter(|_| !self.hidden.is_empty()) else { return };
        let key = view_key(window, viewport);
        if self.seen.replace(key) == Some(key) {
            return;
        }
        let on_screen = |tile: &mut Tile| window.rect_of(&tile.picture.node).is_some_and(|area| !area.intersect(viewport).is_empty());
        for tile in self.hidden.extract_if(.., on_screen) {
            self.pictures.want(tile.picture);
            if let Some(badge) = tile.badge {
                self.badges.show(badge.node, &badge.code);
            }
        }
    }

    pub fn resolve(&mut self, ctx: &mut Ctx, window: &mut Window, ui: &UiContent) {
        self.reveal(window);
        self.pictures.resolve(window, &mut ctx.state.assets, ui);
        if !self.badges.is_empty() {
            self.badges.load(ctx, &mut window.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    fn window(scroll: i32) -> Window {
        let tile =
            |index: i32| Node { name: format!("picture_{index}").into(), rect: Rect::new(0, index * 100, 50, 50), ..Node::default() };
        let mut items = Node {
            kind: "itemlist_vertical".into(),
            rect: Rect::new(0, 0, 100, 150),
            tags: vec!["_ITEMLIST".into()],
            children: (0..5).map(tile).collect(),
            ..Node::default()
        };
        items.scroll = scroll;
        items.children.iter_mut().for_each(|child| child.rect.y -= scroll);
        Window::new(Node { name: LIST.into(), rect: Rect::new(0, 0, 100, 150), children: vec![items], ..Node::default() })
    }

    fn tiles() -> Tiles {
        let mut tiles = Tiles::default();
        for index in 0..5 {
            let picture = Picture { node: format!("picture_{index}"), url: format!("{index}.png") };
            tiles.want(index / 3, picture, None);
        }
        tiles
    }

    fn requested(tiles: &Tiles) -> Vec<&str> {
        tiles.pictures.0.iter().map(|picture| picture.url.as_str()).collect()
    }

    #[test]
    fn only_the_tiles_on_screen_ask_for_their_pictures() {
        let mut tiles = tiles();
        tiles.reveal(&window(0));
        assert_eq!(requested(&tiles), ["0.png", "1.png"]);
        tiles.reveal(&window(0));
        assert_eq!(tiles.hidden.len(), 3);
        tiles.reveal(&window(200));
        assert_eq!(requested(&tiles), ["0.png", "1.png", "2.png", "3.png"]);
    }

    #[test]
    fn a_rebuilt_block_forgets_its_waiting_tiles() {
        let mut tiles = tiles();
        tiles.clear_block(1);
        assert!(tiles.hidden.iter().all(|tile| tile.block == 0));
    }
}
