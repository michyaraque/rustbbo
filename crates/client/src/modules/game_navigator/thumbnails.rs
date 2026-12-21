use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::assets::AssetStore;

const ASSET_URI: &str = "asset_uri";

struct Pending {
    node: String,
    child: Option<&'static str>,
    url: String,
}

#[derive(Default)]
pub struct Thumbnails {
    pending: Vec<Pending>,
}

fn apply(node: &mut Node, name: &str, child: Option<&str>, url: &str) {
    if &*node.name == name {
        let target = match child {
            Some(child) => node.find_mut(child),
            None => Some(node),
        };
        if let Some(target) = target {
            target.vars.insert(ASSET_URI.into(), url.into());
        }
        return;
    }
    for c in &mut node.children {
        apply(c, name, child, url);
    }
}

impl Thumbnails {
    pub fn clear(&mut self) {
        self.pending.clear();
    }

    pub fn want(&mut self, node: String, child: Option<&'static str>, url: String) {
        self.pending.push(Pending { node, child, url });
    }

    pub fn resolve(&mut self, window: &mut Window, assets: &mut AssetStore, ui: &UiContent) {
        if self.pending.is_empty() {
            return;
        }
        let mut changed = false;
        self.pending.retain(|p| {
            if assets.peek_image(&p.url).is_some() {
                apply(&mut window.root, &p.node, p.child, &p.url);
                changed = true;
                return false;
            }
            let Some(url) = ui.url(&p.url) else { return false };
            assets.request_image(&p.url, || Some(url));
            !assets.is_failed(&p.url)
        });
        if changed {
            window.arrange();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_thumbnails_replace_every_matching_placeholder() {
        let mut root = Node { name: "root".into(), ..Node::default() };
        for _ in 0..2 {
            let mut tile = Node { name: "room_3".into(), ..Node::default() };
            tile.children.push(Node { name: "room_pic_placeholder".into(), ..Node::default() });
            root.children.push(tile);
        }
        apply(&mut root, "room_3", Some("room_pic_placeholder"), "u.png");
        assert!(root.children.iter().all(|t| t.children[0].var(ASSET_URI) == Some("u.png")));
    }
}
