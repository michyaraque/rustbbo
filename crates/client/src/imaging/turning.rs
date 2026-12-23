use render::{Clip, Quad, TexRect};
use ui::bitmap::BitmapFit;
use ui::layout::Node;
use ui::skin::Rect;

use crate::host::State;

const DEGREES: f64 = 360.0;

pub const STAR: &str = "bg_star";
pub const LOADING: &str = "loading_icon";
pub const STAR_SPEED: f64 = 20.0;
pub const LOADING_SPEED: f64 = 90.0;

pub struct Turning {
    node: &'static str,
    speed: f64,
    angle: f64,
    asset: Box<str>,
    fit: BitmapFit,
    area: Rect,
    quads: Vec<Quad>,
}

fn rotated(quad: Quad, degrees: f64) -> Quad {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (sin, cos) = (sin as f32, cos as f32);
    let (width, height) = (quad.axis_x[0], quad.axis_y[1]);
    let (axis_x, axis_y) = ([width * cos, width * sin], [-height * sin, height * cos]);
    let origin = [(width - axis_x[0] - axis_y[0]) / 2.0, (height - axis_x[1] - axis_y[1]) / 2.0];
    Quad { origin, axis_x, axis_y, ..quad }.clip(Clip::Rect { x: 0.0, y: 0.0, w: width, h: height })
}

fn placed(image: TexRect, fit: &BitmapFit, area: Rect, degrees: f64) -> Option<Quad> {
    let place = fit.place((u32::from(image.w), u32::from(image.h)), area)?;
    Some(rotated(Quad::sprite(image, 0.0, 0.0, false).scaled(place.w, place.h), degrees).translated(place.x, place.y))
}

impl Turning {
    pub fn new(node: &'static str, speed: f64) -> Self {
        Self { node, speed, angle: 0.0, asset: Box::default(), fit: BitmapFit::default(), area: Rect::default(), quads: Vec::new() }
    }

    pub fn attach(&mut self, root: &mut Node) {
        let Some(node) = root.find_mut(self.node) else { return };
        self.fit = BitmapFit::from_node(node);
        self.area = Rect::new(0, 0, node.rect.w, node.rect.h);
        self.asset = node.vars.remove("asset_uri").unwrap_or_default();
        node.kind = "bitmap".into();
    }

    pub fn turn_to(&mut self, state: &mut State, angle: f64) {
        self.angle = angle;
        self.advance(state, 0.0);
    }

    pub fn advance(&mut self, state: &mut State, seconds: f64) {
        self.angle = (self.angle + self.speed * seconds) % DEGREES;
        self.quads.clear();
        let Some(boot) = state.boot.as_ref() else { return };
        if let Some(image) = state.assets.image(&self.asset, || boot.content.ui.url(&self.asset)) {
            self.quads.extend(placed(image, &self.fit, self.area, self.angle));
        }
    }

    pub fn bitmap(&self) -> (&str, &[Quad]) {
        (self.node, &self.quads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_turn_around_their_centre() {
        let quad = Quad::sprite(TexRect { w: 40, h: 40, ..TexRect::default() }, 0.0, 0.0, false);
        let turned = rotated(quad, 90.0);
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
        assert!(near(turned.origin, [40.0, 0.0]) && near(turned.axis_x, [0.0, 40.0]) && near(turned.axis_y, [-40.0, 0.0]));
        assert!(near(rotated(quad, 0.0).origin, [0.0, 0.0]));
    }

    #[test]
    fn images_take_the_size_and_the_place_of_their_node() {
        let image = TexRect { w: 144, h: 144, ..TexRect::default() };
        let stretched = placed(image, &BitmapFit::default(), Rect::new(0, 0, 75, 75), 0.0).unwrap();
        assert_eq!((stretched.origin, stretched.axis_x, stretched.axis_y), ([0.0, 0.0], [75.0, 0.0], [0.0, 75.0]));
        let centred = BitmapFit { pivot: ui::bitmap::Pivot::Center, stretch: [false; 2], ..BitmapFit::default() };
        let centred = placed(image, &centred, Rect::new(0, 0, 200, 184), 0.0).unwrap();
        assert_eq!((centred.origin, centred.axis_x), ([28.0, 20.0], [144.0, 0.0]));
    }
}
