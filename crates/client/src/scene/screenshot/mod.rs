mod negative;

use assets::image::Rgba;
use render::{Blend, CaptureScene, DrawList, Filter, Pixels, Quad, Readback, Renderer, TexRect};

use self::negative::{Reduction, Trim};
use super::painter::{Owner, Painter, far_first};
use crate::engine::pick::Target;
use crate::host::Screen;

pub use self::negative::Negative;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layer {
    #[default]
    All,
    Me,
    Avatars,
    NoAvatars,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Extent {
    #[default]
    Room,
    View,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub layer: Layer,
    pub extent: Extent,
    pub has_background: bool,
    pub hides_me: bool,
    pub hides_shadows: bool,
    pub crops: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Cast {
    pub avatars: Vec<i32>,
    pub me: Option<i32>,
    pub shadows: [Option<TexRect>; 2],
    pub unlit: Vec<(Target, Option<Filter>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visibility {
    Drawn,
    Measured,
    Left,
}

impl Cast {
    fn visibility(&self, options: &Options, owner: Option<Owner>, tex: TexRect) -> Visibility {
        let avatar = match owner {
            Some(Owner::ScreenOnly) => return Visibility::Left,
            Some(Owner::Object(Target::Unit(index))) if self.avatars.contains(&index) => Some(index),
            _ => None,
        };
        let is_me = avatar.is_some() && avatar == self.me;
        let is_shown = match (options.layer, avatar) {
            (Layer::Me, _) => is_me,
            (_, Some(_)) if is_me && options.hides_me => false,
            (Layer::All, _) | (Layer::Avatars, Some(_)) | (Layer::NoAvatars, None) => true,
            (Layer::Avatars, None) | (Layer::NoAvatars, Some(_)) => false,
        };
        let is_hidden_shadow = options.hides_shadows && avatar.is_some() && self.shadows.contains(&Some(tex));
        if is_shown && !is_hidden_shadow { Visibility::Drawn } else { Visibility::Measured }
    }

    fn unlit(&self, owner: Option<Owner>) -> Option<Option<Filter>> {
        let Some(Owner::Object(target)) = owner else { return None };
        self.unlit.iter().find(|(lit, _)| *lit == target).map(|(_, filter)| *filter)
    }
}

struct Sprite {
    quad: Quad,
    owner: Option<Owner>,
}

struct Subject {
    options: Options,
    cast: Cast,
    background: u32,
    sprites: Vec<Sprite>,
    first: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Framing {
    origin: [f32; 2],
    size: (u32, u32),
    reduction: Option<Reduction>,
}

impl Framing {
    fn around(quads: impl Iterator<Item = Quad>) -> Self {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for q in quads {
            for axis in 0..2 {
                let (a, b) = (q.axis_x[axis], q.axis_y[axis]);
                low[axis] = low[axis].min(q.origin[axis] + a.min(0.0) + b.min(0.0));
                high[axis] = high[axis].max(q.origin[axis] + a.max(0.0) + b.max(0.0));
            }
        }
        if low[0] > high[0] {
            return Self { origin: [0.0; 2], size: (1, 1), reduction: None };
        }
        let origin = low.map(f32::floor);
        let side = |axis: usize| (high[axis] - origin[axis]).ceil().max(1.0) as u32;
        Self { origin, size: (side(0), side(1)), reduction: None }
    }

    fn view(screen: &Screen, list: &DrawList) -> Self {
        let size = (screen.width.max(1), screen.height.max(1));
        let Some(proxy) = &list.proxy else { return Self { origin: [0.0; 2], size, reduction: None } };
        let step = 1.0 / proxy.scale;
        let full = |side: u32| (side as f32 * step).ceil() as u32;
        Self {
            origin: proxy.pivot.map(|v| v * (1.0 - step)),
            size: (full(size.0), full(size.1)),
            reduction: Some(Reduction { step, size }),
        }
    }
}

impl Subject {
    fn collect(options: Options, cast: Cast, painter: &Painter) -> Option<Self> {
        let owners = painter.owners()?;
        let items = painter.items();
        let mut order: Vec<(u64, u32)> = items.iter().enumerate().map(|(i, (sort, _))| (far_first(*sort), i as u32)).collect();
        order.sort_unstable();
        let sprites = order.iter().map(|&(_, i)| Sprite { quad: items[i as usize].1, owner: owners[i as usize] }).collect();
        let first = usize::from(painter.colors().backdrop.is_some());
        Some(Self { options, cast, background: painter.colors().background, sprites, first })
    }

    fn fill(&self) -> Option<u32> {
        self.options.has_background.then_some(self.background)
    }

    fn placed(&self, sprite: &Sprite, finished: &Quad) -> Quad {
        match self.options.extent {
            Extent::View => *finished,
            Extent::Room => {
                let Quad { origin, axis_x, axis_y, .. } = sprite.quad;
                Quad { origin, axis_x, axis_y, ..*finished }
            }
        }
    }

    fn compose(&self, list: &DrawList, screen: &Screen) -> (DrawList, Framing) {
        let finished = list.quads.get(self.first..).unwrap_or_default();
        let sprites = || {
            self.sprites.iter().zip(finished).filter_map(|(sprite, finished)| {
                let visibility = self.cast.visibility(&self.options, sprite.owner, finished.tex);
                (visibility != Visibility::Left).then(|| (visibility, sprite.owner, self.placed(sprite, finished)))
            })
        };
        let framing = match self.options.extent {
            Extent::Room => Framing::around(sprites().map(|(_, _, quad)| quad)),
            Extent::View => Framing::view(screen, list),
        };
        let mut drawn = DrawList::default();
        for (_, owner, quad) in sprites().filter(|(visibility, ..)| *visibility == Visibility::Drawn) {
            match self.cast.unlit(owner).filter(|_| quad.filter.is_some() && quad.blend != Blend::Add) {
                None => drawn.extend_from(list.filters(), std::iter::once(quad)),
                Some(unlit) => {
                    let filter = unlit.map(|filter| drawn.filter(&filter));
                    drawn.push(quad.filter(filter));
                }
            }
        }
        (drawn, framing)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    TooLarge,
    Lost,
}

#[derive(Default)]
enum Stage {
    #[default]
    Idle,
    Aimed(Options, Cast),
    Collected(Subject),
    Developing(Negative, Readback),
    Done(Result<Negative, Refusal>),
}

#[derive(Default)]
pub struct Screenshots {
    stage: Stage,
}

impl Screenshots {
    pub fn aim(&mut self, options: Options, cast: Cast) {
        self.stage = Stage::Aimed(options, cast);
    }

    pub fn is_exposing(&self) -> bool {
        matches!(self.stage, Stage::Aimed(..) | Stage::Collected(_))
    }

    pub fn take(&mut self) -> Option<Result<Negative, Refusal>> {
        match std::mem::take(&mut self.stage) {
            Stage::Done(result) => Some(result),
            other => {
                self.stage = other;
                None
            }
        }
    }

    pub fn lose_device(&mut self) {
        if matches!(self.stage, Stage::Developing(..)) {
            self.stage = Stage::Done(Err(Refusal::Lost));
        }
    }

    pub fn collect(&mut self, painter: &Painter) {
        self.stage = match std::mem::take(&mut self.stage) {
            Stage::Aimed(options, cast) => Subject::collect(options, cast, painter).map_or(Stage::Idle, Stage::Collected),
            other => other,
        };
    }

    pub fn run(&mut self, renderer: &mut Renderer, list: &DrawList, screen: &Screen) {
        self.stage = match std::mem::take(&mut self.stage) {
            Stage::Collected(subject) => Self::expose(&subject, renderer, list, screen),
            other => other,
        };
        self.stage = match std::mem::take(&mut self.stage) {
            Stage::Developing(mut negative, readback) => match renderer.read_back(&readback) {
                Pixels::Waiting => Stage::Developing(negative, readback),
                Pixels::Ready(pixels) => {
                    negative.image.pixels = pixels;
                    Stage::Done(Ok(negative))
                }
                Pixels::Lost(reason) => {
                    log::warn!("screenshot: {reason}");
                    Stage::Done(Err(Refusal::Lost))
                }
            },
            other => other,
        };
    }

    fn expose(subject: &Subject, renderer: &mut Renderer, list: &DrawList, screen: &Screen) -> Stage {
        let (drawn, Framing { origin, size, reduction }) = subject.compose(list, screen);
        let (trim, background) =
            if subject.options.crops { (Trim::Cropped { fill: subject.fill() }, None) } else { (Trim::Whole, subject.fill()) };
        let scene = CaptureScene { quads: 0..drawn.quads.len(), origin, background };
        let Some(readback) = renderer.capture_pixels(&drawn, &scene, size) else {
            log::warn!("screenshot: {}x{} is more than the graphics card can draw", size.0, size.1);
            return Stage::Done(Err(Refusal::TooLarge));
        };
        let image = Rgba { width: size.0, height: size.1, pixels: Vec::new() };
        Stage::Developing(Negative { image, reduction, trim }, readback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: Owner = Owner::Object(Target::Unit(1));
    const OTHER: Owner = Owner::Object(Target::Unit(2));
    const PET: Owner = Owner::Object(Target::Unit(3));
    const CHAIR: Owner = Owner::Object(Target::Furni(1));
    const BODY: TexRect = TexRect { page: 0, x: 0, y: 0, w: 2, h: 2 };
    const SHADOW: TexRect = TexRect { page: 0, x: 8, y: 0, w: 2, h: 2 };

    fn cast() -> Cast {
        Cast { avatars: vec![1, 2], me: Some(1), shadows: [Some(SHADOW), None], unlit: Vec::new() }
    }

    fn drawn(options: Options) -> Vec<Option<Owner>> {
        let cast = cast();
        let all = [Some(ME), Some(OTHER), Some(PET), Some(CHAIR), None, Some(Owner::ScreenOnly)];
        all.into_iter().filter(|&owner| cast.visibility(&options, owner, BODY) == Visibility::Drawn).collect()
    }

    fn layer(layer: Layer) -> Options {
        Options { layer, ..Options::default() }
    }

    #[test]
    fn each_layer_keeps_its_own_objects() {
        assert_eq!(drawn(layer(Layer::All)), [Some(ME), Some(OTHER), Some(PET), Some(CHAIR), None]);
        assert_eq!(drawn(layer(Layer::Me)), [Some(ME)]);
        assert_eq!(drawn(layer(Layer::Avatars)), [Some(ME), Some(OTHER)]);
        assert_eq!(drawn(layer(Layer::NoAvatars)), [Some(PET), Some(CHAIR), None]);
    }

    #[test]
    fn my_avatar_can_be_left_out_unless_it_is_the_subject() {
        let without_me = |of| Options { hides_me: true, ..layer(of) };
        assert_eq!(drawn(without_me(Layer::All)), [Some(OTHER), Some(PET), Some(CHAIR), None]);
        assert_eq!(drawn(without_me(Layer::Avatars)), [Some(OTHER)]);
        assert_eq!(drawn(without_me(Layer::Me)), [Some(ME)]);
    }

    #[test]
    fn hidden_shadows_still_count_for_the_size() {
        let options = Options { hides_shadows: true, ..Options::default() };
        assert_eq!(cast().visibility(&options, Some(OTHER), SHADOW), Visibility::Measured);
        assert_eq!(cast().visibility(&options, Some(OTHER), BODY), Visibility::Drawn);
        assert_eq!(cast().visibility(&options, Some(Owner::ScreenOnly), BODY), Visibility::Left);
    }

    #[test]
    fn the_room_is_framed_by_its_sprites() {
        let quads = [Quad::sprite(BODY, -5.0, 3.0, false), Quad::sprite(BODY, 10.0, 7.0, false)];
        assert_eq!(Framing::around(quads.into_iter()), Framing { origin: [-5.0, 3.0], size: (17, 6), reduction: None });
        assert_eq!(Framing::around(std::iter::empty()).size, (1, 1));
    }
}
