use std::path::PathBuf;

use assets::image::Rgba;
use crossbeam_channel::Receiver;
use plugin_host::{ListedPicture, PackedPicture};
use ui::window::Window;

use super::shelf::Shelf;
use super::shop::{Problem, Shop, packed_picture};
use crate::engine::assets::{AssetStore, Decoded};
use crate::host::{Ctx, Event, State};
use crate::windows::panel::{Drag, clicked, is_close};

const VIEW: &str = "plugin_picture";
const WHOLE: &str = "whole";
const STAGE: (u32, u32) = (420, 250);
/// What the window around a whole picture takes, with some room up to the sides of the screen.
const AROUND: (i32, i32) = (40, 80);
const FRAME: (i32, i32) = (6, 40);

type Arriving = Receiver<Result<Rgba, Problem>>;

/// Where a picture of a plugin is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Print {
    /// In the list, to download it.
    Listed(ListedPicture),
    /// Inside of the file of the plugin.
    Packed { path: PathBuf, picture: PackedPicture },
}

impl Print {
    /// Those of the list and, when it has none of this plugin, those of its file.
    fn all(shop: &Shop, shelf: &Shelf, plugin: &str) -> Vec<Self> {
        let listed = shop.offer(plugin).map(|offer| offer.pictures.as_slice()).unwrap_or_default();
        if !listed.is_empty() {
            return listed.iter().cloned().map(Self::Listed).collect();
        }
        let Some(installed) = shelf.find(plugin) else { return Vec::new() };
        let packed = installed.summary.iter().flat_map(|summary| &summary.pictures);
        packed.map(|picture| Self::Packed { path: installed.path.clone(), picture: picture.clone() }).collect()
    }

    fn sides(&self) -> (u32, u32) {
        match self {
            Self::Listed(picture) => (picture.width, picture.height),
            Self::Packed { picture, .. } => (picture.width, picture.height),
        }
    }

    /// Gets it away from the frame, so many whole times smaller.
    fn get(&self, shop: &Shop, times: u32) -> Arriving {
        match self {
            Self::Listed(picture) => shop.picture(picture, times),
            Self::Packed { path, picture } => packed_picture(path.clone(), picture.clone(), times),
        }
    }
}

enum Look {
    Unseen,
    Arriving(Arriving),
    Here,
    Lost,
}

struct Shown {
    picture: Print,
    look: Look,
}

/// How the page draws the picture that is chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    /// The room for the largest of them, so that the page does not move from one to another.
    pub height: u32,
    pub size: (u32, u32),
    /// The name of the picture for the views, once it is here.
    pub asset: Option<String>,
    pub is_lost: bool,
    /// Whether it is smaller here than it really is.
    pub is_reduced: bool,
    pub at: usize,
    pub count: usize,
}

/// The pictures of the plugin whose page is open. Each one is downloaded when it is seen, and all of them go away with the page.
#[derive(Default)]
pub struct Gallery {
    plugin: String,
    at: usize,
    shown: Vec<Shown>,
    viewer: Option<Viewer>,
}

/// A picture at its size, in a window of its own.
struct Viewer {
    window: Window,
    drag: Drag,
    asset: String,
    arriving: Option<Arriving>,
}

/// How many whole times smaller a picture has to be to fit.
fn times(picture: &Print, room: (u32, u32)) -> u32 {
    let (width, height) = picture.sides();
    width.div_ceil(room.0.max(1)).max(height.div_ceil(room.1.max(1))).max(1)
}

fn size(picture: &Print, times: u32) -> (u32, u32) {
    let (width, height) = picture.sides();
    (width / times, height / times)
}

impl Gallery {
    fn asset(&self, at: usize) -> String {
        format!("plugin_picture/{}/{at}", self.plugin)
    }

    /// Shows the pictures of the plugin whose page is open, or of none.
    pub fn turn_to(&mut self, assets: &mut AssetStore, (shop, shelf): (&Shop, &Shelf), plugin: Option<&str>) {
        let pictures = plugin.map(|id| Print::all(shop, shelf, id)).unwrap_or_default();
        if plugin.unwrap_or_default() == self.plugin && self.shown.iter().map(|shown| &shown.picture).eq(&pictures) {
            return;
        }
        self.clear(assets);
        self.plugin = plugin.unwrap_or_default().to_owned();
        self.shown = pictures.into_iter().map(|picture| Shown { picture, look: Look::Unseen }).collect();
    }

    /// Asks for the picture that is seen, and says whether there is something new to draw.
    pub fn follow(&mut self, assets: &mut AssetStore, shop: &Shop) -> bool {
        self.viewer.take_if(|viewer| !viewer.follow(assets));
        let arrived = (0..self.shown.len()).filter(|&at| self.receive(assets, at)).count();
        if let Some(shown) = self.shown.get_mut(self.at)
            && matches!(shown.look, Look::Unseen)
        {
            shown.look = Look::Arriving(shown.picture.get(shop, times(&shown.picture, STAGE)));
        }
        arrived > 0
    }

    fn receive(&mut self, assets: &mut AssetStore, at: usize) -> bool {
        let Look::Arriving(arriving) = &self.shown[at].look else { return false };
        let Ok(result) = arriving.try_recv() else { return false };
        self.shown[at].look = match result {
            Ok(image) => {
                assets.adopt(&self.asset(at), Decoded::Image(image));
                Look::Here
            }
            Err(_) => Look::Lost,
        };
        true
    }

    pub fn stage(&self) -> Option<Stage> {
        let shown = self.shown.get(self.at)?;
        let sizes = self.shown.iter().map(|shown| size(&shown.picture, times(&shown.picture, STAGE)));
        Some(Stage {
            height: sizes.map(|(_, height)| height).max()?,
            size: size(&shown.picture, times(&shown.picture, STAGE)),
            asset: matches!(shown.look, Look::Here).then(|| self.asset(self.at)),
            is_lost: matches!(shown.look, Look::Lost),
            is_reduced: times(&shown.picture, STAGE) > 1,
            at: self.at,
            count: self.shown.len(),
        })
    }

    pub fn next(&mut self) {
        self.at = (self.at + 1) % self.shown.len().max(1);
    }

    pub fn previous(&mut self) {
        self.at = self.at.checked_sub(1).unwrap_or(self.shown.len().saturating_sub(1));
    }

    /// Lets go of every picture.
    pub fn clear(&mut self, assets: &mut AssetStore) {
        self.close_viewer(assets);
        for (at, shown) in self.shown.iter().enumerate() {
            if matches!(shown.look, Look::Here) {
                assets.release(&self.asset(at));
            }
        }
        *self = Self::default();
    }

    /// Opens the chosen picture at its size, or as large as the screen lets it be.
    pub fn enlarge(&mut self, ctx: &mut Ctx, shop: &Shop, title: &str) {
        self.close_viewer(&mut ctx.state.assets);
        let Some(shown) = self.shown.get(self.at) else { return };
        let asset = format!("plugin_picture/{}/{WHOLE}", self.plugin);
        self.viewer = Viewer::open(ctx.state, shop, &shown.picture, title, asset);
    }

    pub fn close_viewer(&mut self, assets: &mut AssetStore) {
        if let Some(viewer) = self.viewer.take()
            && viewer.arriving.is_none()
        {
            assets.release(&viewer.asset);
        }
    }

    pub fn viewer_mut(&mut self) -> Option<&mut Window> {
        self.viewer.as_mut().map(|viewer| &mut viewer.window)
    }

    /// Whether an event was for the window of the whole picture.
    pub fn takes(&mut self, ctx: &mut Ctx, event: &Event) -> bool {
        let Some(viewer) = &mut self.viewer else { return false };
        let (window, drag) = (&mut viewer.window, &mut viewer.drag);
        match *event {
            Event::Press { x, y } => return drag.press(window, &ctx.state.ui, x as i32, y as i32),
            Event::Hover { x, y } => drag.hover(window, x as i32, y as i32),
            Event::Release { .. } => drag.release(),
            Event::Click { x, y } => {
                let Some(path) = clicked(window, &ctx.state.ui, x as i32, y as i32) else { return false };
                if is_close(&path) {
                    self.close_viewer(&mut ctx.state.assets);
                }
                return true;
            }
            _ => {}
        }
        false
    }
}

impl Viewer {
    fn open(state: &mut State, shop: &Shop, picture: &Print, title: &str, asset: String) -> Option<Self> {
        let boot = state.boot.clone()?;
        let desktop = state.screen.size();
        let room = ((desktop.0 - AROUND.0).max(1) as u32, (desktop.1 - AROUND.1).max(1) as u32);
        let times = times(picture, room);
        let (width, height) = size(picture, times);
        let captions = [(VIEW, title.to_owned())];
        let mut window = state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions)?;
        window.node_mut(WHOLE)?.vars.insert("asset_uri".into(), asset.as_str().into());
        window.root.resize(width as i32 + FRAME.0, height as i32 + FRAME.1);
        window.arrange();
        window.center(desktop);
        state.ui.activate(window.id());
        Some(Self { window, drag: Drag::default(), asset, arriving: Some(picture.get(shop, times)) })
    }

    /// Shows the picture when it is here, and says whether there is something to show or to wait for.
    fn follow(&mut self, assets: &mut AssetStore) -> bool {
        match self.arriving.as_ref().and_then(|arriving| arriving.try_recv().ok()) {
            Some(Ok(image)) => {
                self.arriving = None;
                assets.adopt(&self.asset, Decoded::Image(image));
                true
            }
            Some(Err(_)) => false,
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32) -> Print {
        Print::Listed(ListedPicture { file: String::new(), size: 1, sha256: String::new(), width, height })
    }

    #[test]
    fn a_picture_is_reduced_by_whole_times_until_it_fits() {
        assert_eq!(times(&picture(300, 200), STAGE), 1, "a small one is shown as it is");
        assert_eq!((times(&picture(1100, 720), STAGE), size(&picture(1100, 720), 3)), (3, (366, 240)));
        assert_eq!(times(&picture(400, 1000), STAGE), 4);
    }

    #[test]
    fn the_pictures_go_round() {
        let shown = || Shown { picture: picture(9, 9), look: Look::Unseen };
        let mut gallery = Gallery { shown: vec![shown(), shown()], ..Gallery::default() };
        let mut go = |step: fn(&mut Gallery)| {
            step(&mut gallery);
            gallery.stage().map(|stage| stage.at)
        };
        assert_eq!([go(Gallery::previous), go(Gallery::next), go(Gallery::next)], [Some(1), Some(0), Some(1)]);
        assert_eq!(Gallery::default().stage(), None);
    }
}
