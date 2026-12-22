use ui::window::Window;

use super::row::ASSET;
use crate::engine::assets::AssetStore;

const LIBRARY: &str = "image.library.playlist.url";
const WHITE: u32 = 0xFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Natural,
    Cropped,
}

struct Slot {
    path: &'static [&'static str],
    image: &'static str,
    fit: Fit,
}

const SLOTS: [Slot; 5] = [
    Slot { path: &["music_inventory_splash_image"], image: "title_mymusic", fit: Fit::Natural },
    Slot { path: &["playlist_editor_splash_image"], image: "title_playlist", fit: Fit::Natural },
    Slot { path: &["preview_play_background_image"], image: "background_preview_playing", fit: Fit::Cropped },
    Slot { path: &["get_more_music_container", "get_more_music_background_image"], image: "background_get_more_music", fit: Fit::Cropped },
    Slot { path: &["now_playing_container", "background_image"], image: "background_add_songs", fit: Fit::Natural },
];

struct Pending {
    slot: &'static Slot,
    url: String,
}

#[derive(Default)]
pub struct Splashes {
    pending: Vec<Pending>,
}

impl Splashes {
    pub fn request(assets: &mut AssetStore, variable: impl Fn(&str) -> Option<String>, resolve: impl Fn(&str) -> Option<String>) -> Self {
        let library = variable(LIBRARY).unwrap_or_default();
        let request = |slot: &'static Slot| {
            let url = format!("{library}{}.gif", slot.image);
            assets.request_image(&url, || resolve(&url));
            Pending { slot, url }
        };
        Self { pending: SLOTS.iter().map(request).collect() }
    }

    pub fn place(&mut self, window: &mut Window, assets: &AssetStore) {
        self.pending.retain(|pending| {
            let Some(texture) = assets.peek_image(&pending.url) else { return !assets.is_failed(&pending.url) };
            place(window, pending, (i32::from(texture.w), i32::from(texture.h)));
            false
        });
    }
}

fn place(window: &mut Window, pending: &Pending, (width, height): (i32, i32)) {
    let Some(picture) = window.node_at_mut(pending.slot.path) else { return };
    picture.vars.insert(ASSET.into(), pending.url.as_str().into());
    match pending.slot.fit {
        Fit::Natural => picture.resize(width, height),
        Fit::Cropped => {
            for axis in ["stretched_x", "stretched_y"] {
                picture.vars.insert(axis.into(), "false".into());
            }
            if let [container, _] = pending.slot.path
                && let Some(container) = window.node_mut(container)
            {
                container.color = Some(WHITE);
                container.background = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;
    use ui::skin::Rect;

    use super::*;

    fn named(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), rect: Rect::new(0, 0, 278, 110), children, ..Node::default() }
    }

    #[test]
    fn titles_take_the_size_of_their_image_and_backgrounds_are_cropped() {
        let backgrounds = named("get_more_music_container", vec![named("get_more_music_background_image", Vec::new())]);
        let mut window = Window::new(named("", vec![named("music_inventory_splash_image", Vec::new()), backgrounds]));
        for slot in [&SLOTS[0], &SLOTS[3]] {
            place(&mut window, &Pending { slot, url: "//demo/image.gif".into() }, (90, 80));
        }
        let title = &window.root.children[0];
        assert_eq!((title.rect.w, title.rect.h, title.var(ASSET)), (90, 80, Some("//demo/image.gif")));
        let container = &window.root.children[1];
        assert_eq!((container.color, container.background), (Some(WHITE), true));
        assert_eq!((container.children[0].rect.w, container.children[0].var("stretched_x")), (278, Some("false")));
    }
}
