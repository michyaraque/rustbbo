use bytemuck::{Pod, Zeroable};

use crate::lighting::Projection;
use crate::relief::Relief;
use crate::silhouettes::{Caster, Cell, MOST_CASTERS, Shape};

pub const MOST_LAMPS: usize = 128;
const NEAR: usize = 16;
const SECTORS: usize = 16;
const EVERYWHERE: [u16; SECTORS] = [u16::MAX; SECTORS];

const FAINTEST: f32 = 0.0075;
const FAINTEST_SHADED: f32 = 0.025;
const HALVINGS: usize = 14;
const FADING: f32 = 0.9;
const BEAM_MIDDLE: f32 = 2.0;
const SLANT: f32 = 0.32;
const ACROSS: f32 = 45.2548;
const ALONG_A_WALL: f32 = 32.0;
const SPARE: f32 = 0.01;
const WIDEST: f32 = 0.98;
const NOTHING_SOLID: f32 = -1.0e6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    pub half: [f32; 2],
    pub facing_x: bool,
    pub drop: f32,
    pub pane: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub at: [f32; 3],
    pub reach: f32,
    pub color: [f32; 3],
    pub shade: f32,
    pub own: u8,
    pub opening: Option<Opening>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct LampInstance {
    at: [f32; 4],
    color: [f32; 4],
    opening: [f32; 4],
    bounds: [f32; 4],
    near: [u8; NEAR],
    sectors: [u16; SECTORS],
}

pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Uint32x4, 5 => Uint32x4, 6 => Uint32x4
];

#[derive(Debug, Clone, Copy)]
struct Blur {
    least: f32,
    growth: f32,
}

const OF_A_LAMP: Blur = Blur { least: 0.7, growth: 3.0 };
const OF_A_BEAM: Blur = Blur { least: 0.7, growth: 0.9 };
const OF_A_PANE: Blur = Blur { least: 0.5, growth: 0.55 };

impl LampInstance {
    pub(crate) fn of(lamp: &Lamp, projection: &Projection, casters: &[Caster], cells: &[Cell], relief: Option<&Relief>) -> Self {
        let casters = &casters[..casters.len().min(MOST_CASTERS)];
        let near = nearest(lamp, casters);
        let ([x, y, z], [r, g, b]) = (projection.relative(lamp.at), lamp.color);
        let opening = lamp.opening.map_or([0.0; 4], |o| {
            let facing = if o.facing_x { 1.0 } else { 2.0 };
            [o.half[0], o.half[1], facing + 4.0 * f32::from(o.pane), o.drop]
        });
        let (half, sectors, solid) = match &lamp.opening {
            Some(opening) => {
                let half = beam_sides(opening, lamp.reach, cells);
                let solid = Solids { sectors: u16::MAX, ..Solids::around(lamp, half[0] + lamp.reach * SLANT.hypot(1.0), relief) };
                (half, beam_sectors(lamp, opening, half[0], &near, casters, cells), solid)
            }
            None => {
                let shaded = seen_until(lamp, FAINTEST_SHADED);
                let solid = Solids::around(lamp, shaded, relief);
                ([seen_until(lamp, FAINTEST); 2], lamp_sectors(lamp, shaded, &near, casters, cells), solid)
            }
        };
        Self {
            at: [x, y, z, lamp.reach],
            color: [r, g, b, lamp.shade],
            opening,
            bounds: [half[0], half[1], solid.tallest - projection.focus[2], f32::from(solid.sectors)],
            near,
            sectors,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Solids {
    tallest: f32,
    sectors: u16,
}

impl Solids {
    const NONE: Self = Self { tallest: NOTHING_SOLID, sectors: 0 };

    fn around(lamp: &Lamp, seen: f32, relief: Option<&Relief>) -> Self {
        let Some(relief) = relief.filter(|_| lamp.shade > 0.0) else { return Self::NONE };
        let mut found = Self::NONE;
        for solid in relief.solids([lamp.at[0], lamp.at[1]], seen) {
            found.tallest = found.tallest.max(solid.top + SPARE);
            if found.sectors != u16::MAX {
                sectors_of(solid.away, solid.radius).for_each(|sector| found.sectors |= 1 << sector);
            }
        }
        found
    }
}

fn seen_until(lamp: &Lamp, faintest: f32) -> f32 {
    let brightest = lamp.color.iter().copied().fold(0.0, f32::max);
    let strength = |distance: f32| {
        let left = 1.0 - (distance / lamp.reach).powi(2);
        brightest * left * left / (1.0 + FADING * distance * distance / lamp.reach)
    };
    if brightest < faintest {
        return 0.0;
    }
    let (mut seen, mut unseen) = (0.0, lamp.reach);
    for _ in 0..HALVINGS {
        let middle = f32::midpoint(seen, unseen);
        if strength(middle) < faintest { unseen = middle } else { seen = middle }
    }
    unseen
}

fn farthest(cell: &Cell, axis: usize) -> f32 {
    let (from, to) = (cell.rect[axis], cell.rect[axis + 2]);
    (from - cell.anchor[axis]).abs().max((to - cell.anchor[axis]).abs()) / cell.anchor[2]
}

fn beam_sides(opening: &Opening, reach: f32, cells: &[Cell]) -> [f32; 2] {
    let pane = usize::from(opening.pane).checked_sub(1).and_then(|index| cells.get(index)).filter(|cell| cell.anchor[3] == 0.0);
    let Some(pane) = pane else {
        let edge = 0.04 + 0.035 * reach;
        return opening.half.map(|half| half + edge);
    };
    if pane.anchor[2] == 0.0 {
        return [0.0; 2];
    }
    let blurred = (OF_A_PANE.least + OF_A_PANE.growth * reach) / ALONG_A_WALL;
    let [across, up] = [0, 1].map(|axis| farthest(pane, axis) / ALONG_A_WALL + blurred);
    [across, up + across * 0.5]
}

fn half_width(cell: &Cell, blur: Blur, behind: f32) -> f32 {
    (farthest(cell, 0) + blur.least + blur.growth * behind) / ACROSS
}

fn drawn<'a>(near: &'a [u8; NEAR], casters: &'a [Caster], cells: &'a [Cell]) -> impl Iterator<Item = (u16, &'a Caster, &'a Cell)> {
    let known = |(place, &number): (usize, &u8)| {
        let index = usize::from(number).checked_sub(1)?;
        Some((1 << place, casters.get(index)?, cells.get(index).filter(|cell| cell.anchor[2] > 0.0)?))
    };
    near.iter().enumerate().filter_map(known)
}

fn turn([x, y]: [f32; 2]) -> f32 {
    let slope = y / (x.abs() + y.abs()).max(f32::MIN_POSITIVE);
    (1.0 + if x >= 0.0 { slope } else { 2.0 - slope }) * SECTORS as f32 / 4.0
}

fn sectors_of([x, y]: [f32; 2], radius: f32) -> impl Iterator<Item = usize> {
    let distance = x.hypot(y);
    let wide = radius + SPARE * distance;
    let (from, count) = if wide < distance * WIDEST {
        let lean = wide / (distance * distance - wide * wide).sqrt();
        let [from, to] = [-lean, lean].map(|lean| turn([x - y * lean, y + x * lean]) as usize % SECTORS);
        (from, (to + SECTORS - from) % SECTORS + 1)
    } else {
        (0, SECTORS)
    };
    (from..from + count).map(|sector| sector % SECTORS)
}

fn lamp_sectors(lamp: &Lamp, seen: f32, near: &[u8; NEAR], casters: &[Caster], cells: &[Cell]) -> [u16; SECTORS] {
    let mut sectors = [0; SECTORS];
    for (bit, caster, cell) in drawn(near, casters, cells) {
        let away = [caster.at[0] - lamp.at[0], caster.at[1] - lamp.at[1]];
        let distance = away[0].hypot(away[1]);
        let half = half_width(cell, OF_A_LAMP, (seen - distance).max(0.0)) / (1.0 - OF_A_LAMP.growth / ACROSS);
        if distance - half > seen {
            continue;
        }
        sectors_of(away, half).for_each(|sector| sectors[sector] |= bit);
    }
    sectors
}

fn beam_sectors(lamp: &Lamp, opening: &Opening, half: f32, near: &[u8; NEAR], casters: &[Caster], cells: &[Cell]) -> [u16; SECTORS] {
    if half <= 0.0 {
        return EVERYWHERE;
    }
    let mut sectors = [0; SECTORS];
    let longer = SLANT.hypot(1.0);
    for (bit, caster, cell) in drawn(near, casters, cells) {
        let [x, y] = [caster.at[0] - lamp.at[0], caster.at[1] - lamp.at[1]];
        let (depth, along) = if opening.facing_x { (x, y) } else { (y, x) };
        let middle = along - SLANT * depth;
        let spread = half_width(cell, OF_A_BEAM, lamp.reach * longer) * longer + SPARE;
        let sector = |at: f32| ((at / half + 1.0) / 2.0 * SECTORS as f32).floor();
        let (from, to) = (sector(middle - spread).max(0.0), sector(middle + spread).min(SECTORS as f32 - 1.0));
        if from <= to {
            sectors[from as usize..=to as usize].iter_mut().for_each(|sector| *sector |= bit);
        }
    }
    sectors
}

fn nearest(lamp: &Lamp, casters: &[Caster]) -> [u8; NEAR] {
    let mut near = [(f32::MAX, 0); NEAR];
    if lamp.shade == 0.0 {
        return [0; NEAR];
    }
    let inward = lamp.opening.map_or([0.0; 2], |o| if o.facing_x { [BEAM_MIDDLE, 0.0] } else { [0.0, BEAM_MIDDLE] });
    let middle = [lamp.at[0] + inward[0], lamp.at[1] + inward[1]];
    let bodies = (1..).zip(casters).filter(|(_, caster)| caster.shape == Shape::Body);
    for (index, caster) in bodies {
        let distance = (caster.at[0] - middle[0]).hypot(caster.at[1] - middle[1]);
        if distance > lamp.reach || index == lamp.own || (lamp.opening.is_none() && distance <= caster.half_width) {
            continue;
        }
        let place = near.partition_point(|&(known, _)| known <= distance);
        if place < NEAR {
            near[place..].rotate_right(1);
            near[place] = (distance, index);
        }
    }
    near.map(|(_, index)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAMP: Lamp = Lamp { at: [0.0; 3], reach: 20.0, color: [1.0; 3], shade: 1.0, own: 0, opening: None };
    const CELL: Cell = Cell { foot: [0.0; 4], anchor: [50.0, 90.0, 1.0, 0.0], rect: [40.0, 0.0, 60.0, 90.0] };

    fn caster(x: f32, y: f32) -> Caster {
        Caster { at: [x, y, 0.0], half_width: 0.25, shape: Shape::Body }
    }

    #[test]
    fn a_lamp_keeps_the_closest_casters_but_not_its_own_furni() {
        let casters: Vec<Caster> = [12.0, 0.1, 3.0, 9.0, 1.0, 30.0].map(|x| caster(x, 0.0)).to_vec();
        assert_eq!(nearest(&LAMP, &casters)[..5], [5, 3, 4, 1, 0]);
        assert_eq!(nearest(&Lamp { own: 5, ..LAMP }, &casters)[..4], [3, 4, 1, 0]);
        assert_eq!(nearest(&Lamp { shade: 0.0, ..LAMP }, &casters), [0; NEAR]);
    }

    #[test]
    fn a_lamp_ends_where_its_light_is_not_seen() {
        let (strong, weak) = (seen_until(&LAMP, FAINTEST), seen_until(&Lamp { color: [0.1; 3], ..LAMP }, FAINTEST));
        assert!(weak < strong && strong < LAMP.reach, "{weak} {strong}");
        assert_eq!(seen_until(&Lamp { color: [0.0; 3], ..LAMP }, FAINTEST), 0.0);
    }

    #[test]
    fn a_shadow_is_looked_for_only_behind_its_caster() {
        let casters = [caster(5.0, 0.0), caster(0.1, 0.35)];
        let sectors = lamp_sectors(&LAMP, 8.0, &nearest(&LAMP, &casters), &casters, &[CELL; 2]);
        let toward = |x: f32, y: f32| sectors[turn([x, y]) as usize % SECTORS];
        assert_eq!((toward(6.0, 0.1), toward(-6.0, 0.1), toward(0.0, 6.0)), (0b11, 0b01, 0b01));
    }

    #[test]
    fn every_direction_a_shadow_can_reach_knows_its_caster() {
        for step in 0..360 {
            let angle = (step as f32).to_radians();
            let casters = [caster(3.0 * angle.cos(), 3.0 * angle.sin())];
            let sectors = lamp_sectors(&LAMP, 8.0, &nearest(&LAMP, &casters), &casters, &[CELL]);
            for side in [-0.24_f32, -0.1, 0.0, 0.1, 0.24] {
                let pixel = [angle.cos() * 6.0 - angle.sin() * side * 2.0, angle.sin() * 6.0 + angle.cos() * side * 2.0];
                assert_eq!(sectors[turn(pixel) as usize % SECTORS], 1, "{step} {side}");
            }
        }
    }

    #[test]
    fn a_beam_knows_who_stands_in_each_strip() {
        let opening = Opening { half: [1.0, 0.5], facing_x: true, drop: 0.6, pane: 0 };
        let lamp = Lamp { reach: 8.0, opening: Some(opening), ..LAMP };
        let [half, _] = beam_sides(&opening, lamp.reach, &[]);
        let casters = [caster(2.0, 2.0 * SLANT + 0.9)];
        let sectors = beam_sectors(&lamp, &opening, half, &nearest(&lamp, &casters), &casters, &[CELL]);
        assert_eq!((sectors[0], sectors[SECTORS - 2]), (0, 1), "{sectors:?}");
    }
}
