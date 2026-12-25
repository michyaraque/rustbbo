use ahash::AHashMap;
use assets::emission::{Emission, Emissions};
use assets::furni::Ink;
use avatar::compose::EffectSprite;
use glam::DVec3;
use room::furni::Layer;
use room::materials::Area;

use render::{Caster, Opening, Shape, Surface};

use super::Owner;
use super::relief::Obstacle;
use super::{CLOTHES, LEFT_WALL, OFF_THE_WALL, Source, single, upright};
use crate::engine::pick::Target;

const LEAST_POWER: f32 = 24.0;
const WHOLE_POWER: f32 = 700.0;
const MOST_STRENGTH: f32 = 1.3;
const LEAST_STRENGTH: f32 = 0.05;
const FAINT: f32 = 0.12;
const CLEAR: f32 = 0.4;
const LARGE_SCALE: f32 = 64.0;
const LEAST_HEIGHT: f64 = 0.2;
const GROWTH: f32 = 0.38;
const SMALL_SPRITE: u16 = 40;
const SHINING: [&str; 19] = [
    "light",
    "lamp",
    "candle",
    "fire",
    "torch",
    "lantern",
    "neon",
    "bulb",
    "flame",
    "bauble",
    "chandelier",
    "lava",
    "sparkler",
    "ledtube",
    "glitterball",
    "beacon",
    "brazier",
    "glow",
    "lightning",
];
const FESTIVE: [&str; 3] = ["xmas", "festive", "christmas"];
const FLAMES: [u32; 4] = [1027, 1031, 1058, 1113];
const FLAME: [f32; 3] = [1.0, 0.62, 0.24];
const FLAME_STRENGTH: f32 = 0.6;
const HAND_HEIGHT: f64 = 1.1;
const SMALLEST_WINDOW: f32 = 0.4;
const LEAST_GLASS: f32 = 0.12;
const LEAST_PANE: f64 = 1.2;
const PANE_SHARE: f32 = 0.86;
const HALF_TILE: f64 = 0.51;
const SUN_LANDS: f64 = 3.1;
const FLATTEST: f64 = 0.45;
const STEEPEST: f64 = 2.5;
const GLASS: f32 = 0.95;
const SOLID: u8 = 140;
const BACK_CORNER: f64 = 0.25;
const TALLEST: f64 = 3.5;
const LOWEST: f32 = 0.2;
const TOP_OF_A_TILE: f32 = 0.5;
const UNEVEN: f32 = 0.52;
const THINNEST: f32 = 0.35;
const WIDEST: f32 = 0.92;
const FLAT_SHARE: f32 = 0.32;
const RICHNESS: f32 = 1.5;
const SHARING: f32 = 0.35;
const WHITE: u32 = 0xFFFFFF;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stand {
    Floor { middle: DVec3 },
    WallFacingX,
    WallFacingY,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub surface: Surface,
    pub block: Option<Obstacle>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footprint {
    at: DVec3,
    stand: Stand,
    scale: f32,
}

impl Footprint {
    pub fn standing(at: DVec3, dimensions: [f32; 3], direction_degrees: i32, scale: u16) -> Self {
        let [x, y, _] = dimensions.map(f64::from);
        let (x, y) = if direction_degrees.rem_euclid(180) == 90 { (y, x) } else { (x, y) };
        let middle = at + DVec3::new((x - 1.0).max(0.0) / 2.0, (y - 1.0).max(0.0) / 2.0, 0.0);
        Self { at, stand: Stand::Floor { middle }, scale: f32::from(scale) }
    }

    pub fn hanging(at: DVec3, direction_degrees: i32, scale: u16) -> Self {
        let stand = if direction_degrees == LEFT_WALL { Stand::WallFacingX } else { Stand::WallFacingY };
        Self { at, stand, scale: f32::from(scale) }
    }

    pub fn surface(&self, layers: &[Layer]) -> Surface {
        match self.stand {
            Stand::WallFacingX => Surface::facing_x(single(self.at)),
            Stand::WallFacingY => Surface::facing_y(single(self.at)),
            Stand::Floor { middle } => {
                let body = layers.iter().filter(|layer| layer.ink != Ink::Add && !layer.shadow);
                let top = body.map(|layer| layer.y).min().unwrap_or(0);
                if top as f32 >= -self.scale * FLAT_SHARE { Surface::floor(single(self.at)) } else { upright(middle) }
            }
        }
    }

    pub fn ground(&self, layers: &[Layer], height: f32) -> Option<Ground> {
        let Stand::Floor { middle } = self.stand else { return None };
        let body = || layers.iter().filter(|layer| layer.ink != Ink::Add && !layer.shadow);
        let (left, right) = (body().map(|layer| layer.x).min()?, body().map(|layer| layer.x + i32::from(layer.frame.w)).max()?);
        let [wide, tall] = [right - left, -body().map(|layer| layer.y).min()?].map(|side| side as f32 * 2.0 / self.scale);
        let half = (middle - self.at + DVec3::new(0.5, 0.5, 0.0)).truncate().as_vec2().to_array();
        let edge = (wide / 2.0 - half[0] - half[1]).max(0.0) / 2.0;
        let seen = tall - edge - TOP_OF_A_TILE;
        let top = self.at.z + f64::from(height);
        let block = (height >= LOWEST).then_some(Obstacle { middle, half, top: top as f32, caster: 0, is_drawn: false });
        ((seen - height).abs() <= UNEVEN).then(|| Ground { surface: Surface::floor(single(self.at.with_z(top))), block })
    }

    pub fn window(&self, layers: &[Layer], floor: impl FnOnce(i32, i32) -> f64) -> Option<(DVec3, Opening)> {
        let facing_x = match self.stand {
            Stand::WallFacingX => true,
            Stand::WallFacingY => false,
            Stand::Floor { .. } => return self.standing_window(layers),
        };
        let body = || layers.iter().filter(|layer| layer.ink != Ink::Add && !layer.shadow);
        let (left, right) = (body().map(|layer| layer.x).min()?, body().map(|layer| layer.x + i32::from(layer.frame.w)).max()?);
        let (top, bottom) = (body().map(|layer| layer.y).min()?, body().map(|layer| layer.y + i32::from(layer.frame.h)).max()?);
        let (width, tall) = ((right - left) as f32 / self.scale * 2.0, (bottom - top) as f32 / self.scale * 2.0);
        let height = tall - width / 2.0;
        if width < SMALLEST_WINDOW || height < SMALLEST_WINDOW {
            return None;
        }
        let middle = self.place([(left + right) as f32 / 2.0, (top + bottom) as f32 / 2.0]);
        let out = if facing_x { DVec3::X } else { DVec3::Y } * OFF_THE_WALL;
        let front = (self.at + out.normalize() * HALF_TILE).round();
        let drop = ((middle.z - floor(front.x as i32, front.y as i32)) / SUN_LANDS).clamp(FLATTEST, STEEPEST) as f32;
        Some((middle - out, Opening { half: [width / 2.0 * GLASS, height / 2.0 * GLASS], facing_x, drop, pane: 0 }))
    }

    pub fn caster(&self, layers: &[Layer]) -> Option<Caster> {
        let Stand::Floor { middle } = self.stand else { return None };
        let body = || layers.iter().filter(|layer| layer.ink != Ink::Add && !layer.shadow && layer.alpha >= SOLID);
        let (left, right) = (body().map(|layer| layer.x).min()?, body().map(|layer| layer.x + i32::from(layer.frame.w)).max()?);
        Some(Caster { at: single(middle), half_width: (right - left) as f32 / self.scale / 2.0, shape: Shape::Body })
    }

    pub fn opened(&self, area: Area, floor: impl FnOnce(i32, i32) -> f64) -> Option<(DVec3, Opening)> {
        let half = f64::from(self.scale) / 2.0;
        let [x, y, width, height] = [area.x, area.y, area.width, area.height].map(|side| f64::from(side) / half);
        let (along, out, facing_x) = match self.stand {
            Stand::WallFacingX => (DVec3::NEG_Y, DVec3::X, true),
            Stand::WallFacingY => (DVec3::X, DVec3::Y, false),
            Stand::Floor { .. } => return None,
        };
        let middle = self.at + along * (x + width / 2.0) - DVec3::Z * (y + height / 2.0);
        let front = (self.at + out * HALF_TILE).round();
        let drop = ((middle.z - floor(front.x as i32, front.y as i32)) / SUN_LANDS).clamp(FLATTEST, STEEPEST) as f32;
        Some((middle, Opening { half: [(width / 2.0) as f32, (height / 2.0) as f32], facing_x, drop, pane: 0 }))
    }

    pub fn has_glass(layers: &[Layer], emissions: &AHashMap<(u16, u16), Emissions>) -> bool {
        let shares = layers.iter().filter_map(|layer| emissions.get(&(layer.frame.x, layer.frame.y)));
        shares.map(|found| found.glass).fold(0.0, f32::max) >= LEAST_GLASS
    }

    fn standing_window(&self, layers: &[Layer]) -> Option<(DVec3, Opening)> {
        let Stand::Floor { middle } = self.stand else { return None };
        let long = (middle - self.at) * 2.0;
        let (width, facing_x) = if long.y > long.x { (long.y + 1.0, true) } else { (long.x + 1.0, false) };
        let top = layers.iter().filter(|layer| layer.ink != Ink::Add && !layer.shadow).map(|layer| layer.y).min()?;
        let tall = (self.place([0.0, top as f32]).z - self.at.z - BACK_CORNER).min(TALLEST);
        (long.x.min(long.y) == 0.0 && tall >= LEAST_PANE).then(|| {
            let half = [(width / 2.0) as f32 * GLASS, (tall / 2.0) as f32 * PANE_SHARE];
            let drop = (tall / 2.0 / SUN_LANDS).clamp(FLATTEST, STEEPEST) as f32;
            (middle + DVec3::Z * (tall / 2.0), Opening { half, facing_x, drop, pane: 0 })
        })
    }

    pub fn is_outside(&self, is_floor: impl Fn(i32, i32) -> bool, facing_x: bool) -> bool {
        let behind = (self.at - if facing_x { DVec3::X } else { DVec3::Y }).round();
        !is_floor(behind.x as i32, behind.y as i32)
    }

    pub fn obstacle(&self, layers: &[Layer], dimensions: [f32; 3], direction_degrees: i32) -> Option<Obstacle> {
        let Stand::Floor { middle } = self.stand else { return None };
        let body = || layers.iter().filter(|layer| layer.ink != Ink::Add && !layer.shadow && layer.alpha >= SOLID);
        let (left, right) = (body().map(|layer| layer.x).min()?, body().map(|layer| layer.x + i32::from(layer.frame.w)).max()?);
        let top = body().map(|layer| layer.y).min()?;
        let height = (-f64::from(top) * 2.0 / f64::from(self.scale) - BACK_CORNER).min(TALLEST) as f32;
        if height < LOWEST {
            return None;
        }
        let [x, y, _] = dimensions;
        let (x, y) = if direction_degrees.rem_euclid(180) == 90 { (y, x) } else { (x, y) };
        let seen = (right - left) as f32 / self.scale;
        let share = (seen * 2.0 / (x + y).max(1.0)).clamp(THINNEST, WIDEST);
        Some(Obstacle {
            middle,
            half: [x.max(1.0) / 2.0 * share, y.max(1.0) / 2.0 * share],
            top: self.at.z as f32 + height,
            caster: 0,
            is_drawn: false,
        })
    }

    fn place(&self, [x, y]: [f32; 2]) -> DVec3 {
        let half = f64::from(self.scale) / 2.0;
        let (x, y) = (f64::from(x) / half, f64::from(y) / half);
        match self.stand {
            Stand::Floor { middle } => {
                let off = middle - self.at;
                let side = (x - (off.x - off.y)) / 2.0;
                middle + DVec3::new(side, -side, ((off.x + off.y) / 2.0 - y).max(LEAST_HEIGHT))
            }
            Stand::WallFacingX => self.at + DVec3::new(OFF_THE_WALL, -x, -x / 2.0 - y),
            Stand::WallFacingY => self.at + DVec3::new(x, OFF_THE_WALL, x / 2.0 - y),
        }
    }
}

fn rich(color: [f32; 3]) -> [f32; 3] {
    let level = (color[0] + color[1] + color[2]) / 3.0;
    let color = color.map(|channel| (level + (channel - level) * RICHNESS).max(0.0));
    let strongest = color.into_iter().fold(f32::MIN_POSITIVE, f32::max);
    color.map(|channel| channel / strongest)
}

fn tinted(color: [f32; 3], tint: u32) -> [f32; 3] {
    let channel = |shift: u32| ((tint >> shift) & 0xFF) as f32 / 255.0;
    [color[0] * channel(16), color[1] * channel(8), color[2] * channel(0)]
}

pub fn glows_of<'a>(
    layers: &'a [Layer],
    emissions: &'a AHashMap<(u16, u16), Emissions>,
    is_lamp: bool,
    footprint: Footprint,
    target: Target,
) -> impl Iterator<Item = Source> + 'a {
    let shining = layers.iter().filter(move |layer| (layer.ink == Ink::Add || is_lamp) && !layer.external && !layer.shadow);
    let found = shining.filter_map(|layer| Some((layer, emissions.get(&(layer.frame.x, layer.frame.y))?)));
    found.flat_map(move |(layer, found)| {
        let (points, tint) = if layer.ink == Ink::Add { (&found.whole, WHITE) } else { (&found.vivid, layer.color) };
        let share = (points.len() as f32).max(1.0).powf(-SHARING);
        points.iter().filter_map(move |point| {
            source(point, layer, tint, &footprint, target).map(|found| Source { strength: found.strength * share, ..found })
        })
    })
}

fn source(point: &Emission, layer: &Layer, tint: u32, footprint: &Footprint, target: Target) -> Option<Source> {
    let across = if layer.frame.flip_h { f32::from(layer.frame.w) - point.at[0] } else { point.at[0] };
    let at = [layer.x as f32 + across, layer.y as f32 + point.at[1]];
    let alpha = f32::from(layer.alpha) / 255.0;
    let faded = Emission { power: point.power * alpha, intensity: point.intensity * alpha, color: tinted(point.color, tint), at };
    shining(&faded, footprint, target)
}

fn shining(light: &Emission, footprint: &Footprint, target: Target) -> Option<Source> {
    let power = light.power * (LARGE_SCALE / footprint.scale).powi(2);
    let clarity = ((light.intensity - FAINT) / (CLEAR - FAINT)).clamp(0.0, 1.0);
    let strength = (power / WHOLE_POWER).powf(GROWTH).min(MOST_STRENGTH) * clarity;
    (power >= LEAST_POWER && strength >= LEAST_STRENGTH).then(|| Source {
        owner: Owner::Object(target),
        at: footprint.place(light.at),
        color: rich(light.color),
        strength,
    })
}

pub fn glows_of_effect<'a>(
    sprite: &EffectSprite,
    emissions: &'a AHashMap<(u16, u16), Emissions>,
    footprint: Footprint,
    target: Target,
) -> impl Iterator<Item = Source> + 'a {
    let (x, y) = (sprite.x as f32, sprite.y as f32);
    let is_small = sprite.frame.w <= SMALL_SPRITE && sprite.frame.h <= SMALL_SPRITE;
    let found = emissions.get(&(sprite.frame.x, sprite.frame.y)).filter(|_| sprite.additive || is_small);
    let points = found.map(|found| if sprite.additive { &*found.whole } else { &*found.vivid }).unwrap_or_default();
    points.iter().filter_map(move |point| shining(&Emission { at: [x + point.at[0], y + point.at[1]], ..*point }, &footprint, target))
}

pub fn shines_by_name(class: &str) -> bool {
    let is_tree = class.contains("tree") && FESTIVE.iter().any(|word| class.contains(word));
    !class.starts_with(CLOTHES) && (is_tree || SHINING.iter().any(|word| class.contains(word)))
}

pub fn carried_flame(item: u32, at: DVec3, target: Target) -> Option<Source> {
    FLAMES.contains(&item).then(|| Source {
        owner: Owner::Object(target),
        at: at + DVec3::Z * HAND_HEIGHT,
        color: FLAME,
        strength: FLAME_STRENGTH,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_furni_shines_from_its_middle() {
        let footprint = Footprint::standing(DVec3::new(4.0, 6.0, 1.0), [2.0, 1.0, 1.0], 90, 64);
        assert_eq!(footprint.stand, Stand::Floor { middle: DVec3::new(4.0, 6.5, 1.0) });
        assert_eq!(footprint.place([-16.0, -24.0]), DVec3::new(4.0, 6.5, 2.0));
        let straight = Footprint::standing(DVec3::new(4.0, 6.0, 1.0), [1.0, 1.0, 1.0], 0, 64);
        assert_eq!(straight.place([0.0, -32.0]), DVec3::new(4.0, 6.0, 2.0));
        assert_eq!(straight.place([16.0, 8.0]), DVec3::new(4.25, 5.75, 1.0 + LEAST_HEIGHT));
    }

    #[test]
    fn what_is_walked_on_is_one_floor_with_its_neighbours() {
        let tile = |top| Layer { y: top, ..layer() };
        let at = Footprint::standing(DVec3::new(4.0, 6.0, 1.0), [2.0, 2.0, 0.1], 0, 64);
        let thin = at.ground(&[tile(-22)], 0.1).expect("its top is flat");
        assert_eq!((thin.surface, thin.block), (Surface::floor([4.0, 6.0, 1.1]), None));
        let block = at.ground(&[tile(-53)], 1.0).and_then(|ground| ground.block).expect("it is a tall block");
        assert_eq!((block.middle, block.half, block.top), (DVec3::new(4.5, 6.5, 1.0), [1.0, 1.0], 2.0));
        assert_eq!(at.ground(&[tile(-90)], 0.1), None);
        let frame = assets::library::AssetFrame { w: 186, h: 100, ..Default::default() };
        let shore = Layer { frame, x: -100, ..tile(-38) };
        assert!(at.ground(&[shore], 0.0).is_some(), "the edge of the water goes over its neighbours");
    }

    #[test]
    fn a_wall_lamp_shines_in_front_of_its_wall() {
        let left = Footprint::hanging(DVec3::new(1.5, 4.0, 2.0), 90, 64);
        assert_eq!(left.place([0.0, -32.0]), DVec3::new(1.85, 4.0, 3.0));
        assert_eq!(left.place([-32.0, 16.0]), DVec3::new(1.85, 5.0, 2.0));
        let right = Footprint::hanging(DVec3::new(4.0, 1.5, 2.0), 180, 64);
        assert_eq!(right.place([32.0, 16.0]), DVec3::new(5.0, 1.85, 2.0));
    }

    #[test]
    fn what_shines_is_known_by_its_name() {
        assert!(["fall_c23_campfire", "xmas_c25_tree1a", "festivetree2"].into_iter().all(shines_by_name));
        assert!(!["clothing_firehelm", "plant_pineapple_tree", "chair_norja"].into_iter().any(shines_by_name));
    }

    #[test]
    fn a_window_lets_the_light_in_through_its_glass() {
        let frame = assets::library::AssetFrame { w: 64, h: 96, ..Default::default() };
        let pane = Layer { frame, x: -32, y: -96, ..layer() };
        let (middle, opening) = Footprint::hanging(DVec3::new(0.5, 4.0, 1.0), 90, 64).window(&[pane], |_, _| 0.0).expect("it is on a wall");
        assert_eq!((middle, opening.facing_x), (DVec3::new(0.5, 4.0, 2.5), true));
        assert_eq!(opening.half, [GLASS, GLASS]);
        let standing = Footprint::standing(DVec3::new(4.0, 1.0, 0.0), [1.0, 3.0, 1.0], 0, 64);
        let (middle, opening) = standing.window(&[pane], |_, _| 0.0).expect("it is a tall pane");
        assert!(opening.facing_x && middle.y == 2.0 && opening.half[0] > 1.4, "{middle} {opening:?}");
        assert!(standing.is_outside(|x, _| x >= 4, true) && !standing.is_outside(|_, _| true, true));
    }

    #[test]
    fn the_hole_of_a_window_is_the_one_cut_in_the_wall() {
        let right = Footprint::hanging(DVec3::new(4.0, 0.5, 2.0), 180, 64);
        let (middle, opening) = right.opened(Area::new(-16, -48, 32, 32), |_, _| 0.0).expect("it is on a wall");
        assert_eq!((middle, opening.half, opening.facing_x), (DVec3::new(4.0, 0.5, 3.0), [0.5, 0.5], false));
        let left = Footprint::hanging(DVec3::new(0.5, 4.0, 2.0), 90, 64);
        assert_eq!(left.opened(Area::new(0, -32, 32, 32), |_, _| 0.0).map(|(middle, _)| middle), Some(DVec3::new(0.5, 3.5, 2.5)));
    }

    fn layer() -> Layer {
        Layer {
            frame: Default::default(),
            x: 0,
            y: 0,
            relative_depth: 0.0,
            alpha: 255,
            color: WHITE,
            ink: Ink::Normal,
            ignore_mouse: false,
            external: false,
            shadow: false,
            tag: Default::default(),
        }
    }

    #[test]
    fn colors_keep_their_strongest_channel_and_grow_richer() {
        let [r, g, b] = rich([1.0, 0.8, 0.6]);
        assert!(r == 1.0 && g < 0.8 && b < 0.6, "{r} {g} {b}");
        assert_eq!(rich([0.5; 3]), [1.0; 3]);
    }
}
