use std::ops::Range;

use assets::image::Rgba;
use avatar::compose::{EffectSprite, Placed};
use room::furni::Layer;
use render::{CaptureScene, CaptureSurface, DrawList, Pixels, Quad, Readback, Renderer, TexRect};
use ui::skin::Rect;

use super::painter::{Painter, RoomColors};
use super::screenshot::Screenshots;
use crate::host::Screen;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finder {
    Camera,
    Thumbnail,
}

const FINDERS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Watch {
    Live(Rect),
    Frozen,
}

#[derive(Default)]
struct Slot {
    watch: Option<Watch>,
    view: Option<Rect>,
    is_blank: bool,
    surface: Option<CaptureSurface>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaintedAvatar {
    pub index: i32,
    pub at: [f32; 2],
    pub depth: f64,
    pub canvas: Rect,
    pub shift: (i32, i32),
    pub lift: i32,
    pub base_y: i32,
    pub alpha: f64,
    pub image_depth: f64,
    pub parts: Vec<Placed>,
    pub sprites: Vec<EffectSprite>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaintedPhoto {
    pub url: String,
    pub at: [f32; 2],
    pub depth: f64,
    pub direction: i32,
    pub average: u32,
    pub layers: Vec<Layer>,
}

#[derive(Default)]
pub struct Painted {
    pub avatars: Vec<PaintedAvatar>,
    pub photos: Vec<PaintedPhoto>,
}

pub struct RoomShot {
    pub view: Rect,
    pub image: Rgba,
    pub sprites: Vec<(f64, Quad)>,
    pub painted: Painted,
    pub planes_tint: u32,
    pub background: u32,
    pub center: [f32; 2],
    pub shift: [f32; 2],
}

#[derive(Default)]
struct Scene {
    quads: Range<usize>,
    sprites: Vec<(f64, Quad)>,
    colors: RoomColors,
}

#[derive(Default)]
pub struct RoomCapture {
    slots: [Slot; FINDERS],
    scene: Scene,
    aimed: Option<(Finder, Rect)>,
    painted: Painted,
    developing: Option<(Finder, RoomShot, Readback)>,
    shot: Option<(Finder, RoomShot)>,
    pub screenshots: Screenshots,
}

impl RoomCapture {
    pub fn watch(&mut self, finder: Finder, view: Rect) {
        self.slots[finder as usize].watch = Some(Watch::Live(view));
    }

    pub fn freeze(&mut self, finder: Finder) {
        self.slots[finder as usize].watch = Some(Watch::Frozen);
    }

    pub fn lose_device(&mut self) {
        for slot in &mut self.slots {
            slot.is_blank = true;
        }
        if let Some((finder, shot, _)) = self.developing.take() {
            self.shoot(finder, shot.view);
        }
        self.screenshots.lose_device();
    }

    pub fn picture(&self, finder: Finder) -> Option<TexRect> {
        self.slots[finder as usize].surface.as_ref().map(CaptureSurface::rect)
    }

    pub fn shoot(&mut self, finder: Finder, view: Rect) {
        self.aimed = Some((finder, view));
        self.developing = None;
        self.shot = None;
    }

    pub fn is_aimed(&self) -> bool {
        self.aimed.is_some() || self.screenshots.is_exposing() || self.slots.iter().any(|slot| slot.watch.is_some())
    }

    pub fn recording(&mut self) -> Option<&mut Painted> {
        self.aimed.is_some().then_some(&mut self.painted)
    }

    pub fn take_shot(&mut self, finder: Finder) -> Option<RoomShot> {
        self.shot.take_if(|(by, _)| *by == finder).map(|(_, shot)| shot)
    }

    pub fn collect(&mut self, painter: &Painter) {
        self.scene.colors = *painter.colors();
        let start = usize::from(self.scene.colors.backdrop.is_some());
        self.scene.quads = start..start + painter.items().len();
        self.scene.sprites.clear();
        self.screenshots.collect(painter);
        if self.aimed.is_some() {
            self.scene.sprites.extend_from_slice(painter.items());
        }
    }

    fn scene_at(&self, view: Rect) -> CaptureScene {
        CaptureScene { quads: self.scene.quads.clone(), origin: [view.x as f32, view.y as f32], background: Some(self.scene.colors.background) }
    }

    pub fn run(&mut self, renderer: &mut Renderer, list: &DrawList, screen: &Screen) {
        for index in 0..FINDERS {
            let watch = self.slots[index].watch.take();
            let mut surface = self.slots[index].surface.take();
            let slot = &mut self.slots[index];
            let aim = match watch {
                Some(Watch::Live(view)) => {
                    slot.view = Some(view);
                    slot.view
                }
                Some(Watch::Frozen) => slot.view.filter(|_| slot.is_blank),
                None => None,
            };
            if let Some(view) = aim {
                slot.is_blank = false;
                let size = (view.w.max(1) as u32, view.h.max(1) as u32);
                let mut live = surface.or_else(|| renderer.capture_surface(size.0, size.1));
                if let Some(live) = live.as_mut() {
                    renderer.capture(live, list, &self.scene_at(view));
                }
                surface = live;
            }
            match (watch, surface) {
                (None, Some(unused)) => renderer.free_capture(unused),
                (_, surface) => self.slots[index].surface = surface,
            }
        }
        if let Some((finder, view)) = self.aimed.take() {
            let size = (view.w.max(1) as u32, view.h.max(1) as u32);
            let readback = renderer.capture_pixels(list, &self.scene_at(view), size);
            let center = screen.center();
            let half = [(screen.width / 2) as f32, (screen.height / 2) as f32];
            let shift = |axis: usize| half[axis] * (1.0 - screen.room_scale);
            let shot = RoomShot {
                view,
                image: Rgba { width: size.0, height: size.1, pixels: Vec::new() },
                sprites: std::mem::take(&mut self.scene.sprites),
                painted: std::mem::take(&mut self.painted),
                planes_tint: self.scene.colors.planes,
                background: self.scene.colors.background,
                center,
                shift: [shift(0), shift(1)],
            };
            self.developing = readback.map(|readback| (finder, shot, readback));
        }
        self.screenshots.run(renderer, list, screen);
        self.develop(renderer);
    }

    fn develop(&mut self, renderer: &Renderer) {
        let Some((finder, mut shot, readback)) = self.developing.take() else { return };
        match renderer.read_back(&readback) {
            Pixels::Waiting => self.developing = Some((finder, shot, readback)),
            Pixels::Ready(pixels) => {
                shot.image.pixels = pixels;
                self.shot = Some((finder, shot));
            }
            Pixels::Lost(reason) => log::warn!("room picture: {reason}"),
        }
    }
}
