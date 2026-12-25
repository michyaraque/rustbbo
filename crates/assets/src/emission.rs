use ahash::AHashMap;

use crate::image::Rgba;
use crate::library::{AssetFrame, Library};

const SEE_THROUGH: f32 = 0.9;
const DIM: f32 = 0.55;
const PALE: f32 = 0.2;
const CELL: usize = 12;
const LEAST_SHARE: f32 = 0.15;
const LEAST_POWER: f32 = 4.0;
const LEAST_CELL: f32 = 2.0;
const MOST_POINTS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Emission {
    pub color: [f32; 3],
    pub power: f32,
    pub intensity: f32,
    pub at: [f32; 2],
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Emissions {
    pub whole: Box<[Emission]>,
    pub vivid: Box<[Emission]>,
    pub glass: f32,
}

#[derive(Clone, Copy, Default)]
struct Sum {
    color: [f32; 3],
    weight: f32,
    level: f32,
    densest: f32,
    at: [f32; 2],
}

impl Sum {
    fn add(&mut self, color: [f32; 3], weight: f32, at: [f32; 2]) {
        self.join(&Self {
            color: color.map(|channel| channel * weight),
            weight,
            level: weight * color[0].max(color[1]).max(color[2]),
            densest: 0.0,
            at: at.map(|value| value * weight),
        });
    }

    fn join(&mut self, other: &Self) {
        for (sum, channel) in self.color.iter_mut().zip(other.color) {
            *sum += channel;
        }
        self.at = [self.at[0] + other.at[0], self.at[1] + other.at[1]];
        self.weight += other.weight;
        self.level += other.level;
        self.densest = self.densest.max(other.densest);
    }

    fn emission(&self) -> Emission {
        let strongest = self.color.into_iter().fold(f32::MIN_POSITIVE, f32::max);
        Emission {
            color: self.color.map(|channel| channel / strongest),
            power: self.weight,
            intensity: self.densest,
            at: self.at.map(|at| at / self.weight),
        }
    }
}

struct Cells {
    columns: usize,
    sums: Vec<Sum>,
}

impl Cells {
    fn new(frame: &AssetFrame) -> Self {
        let columns = usize::from(frame.w).div_ceil(CELL).max(1);
        Self { columns, sums: vec![Sum::default(); columns * usize::from(frame.h).div_ceil(CELL).max(1)] }
    }

    fn add(&mut self, (x, y): (usize, usize), color: [f32; 3], weight: f32) {
        if weight > 0.0 {
            self.sums[y / CELL * self.columns + x / CELL].add(color, weight, [x as f32 + 0.5, y as f32 + 0.5]);
        }
    }

    fn around(&self, cell: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = (cell % self.columns, cell / self.columns);
        let rows = y.saturating_sub(1)..(y + 2).min(self.sums.len() / self.columns);
        rows.flat_map(move |row| (x.saturating_sub(1)..(x + 2).min(self.columns)).map(move |column| row * self.columns + column))
    }

    fn away(&self, a: usize, b: usize) -> usize {
        let ((ax, ay), (bx, by)) = ((a % self.columns, a / self.columns), (b % self.columns, b / self.columns));
        ax.abs_diff(bx).pow(2) + ay.abs_diff(by).pow(2)
    }

    fn weigh(mut self) -> Self {
        for sum in self.sums.iter_mut().filter(|sum| sum.weight >= LEAST_CELL) {
            sum.densest = sum.level / sum.weight;
        }
        self
    }

    fn points(&self) -> Box<[Emission]> {
        let whole: f32 = self.sums.iter().map(|sum| sum.weight).sum();
        if whole < LEAST_POWER {
            return Box::default();
        }
        let level: Vec<f32> = (0..self.sums.len())
            .map(|cell| self.sums[cell].weight + self.around(cell).map(|near| self.sums[near].weight).sum::<f32>())
            .collect();
        let strongest = level.iter().copied().fold(0.0, f32::max);
        let is_peak = |&cell: &usize| {
            level[cell] >= strongest * LEAST_SHARE
                && self.around(cell).all(|near| near == cell || (level[near], near) < (level[cell], cell))
        };
        let mut peaks: Vec<usize> = (0..self.sums.len()).filter(is_peak).collect();
        peaks.sort_by(|&a, &b| level[b].total_cmp(&level[a]));
        peaks.truncate(MOST_POINTS);
        let mut found = vec![Sum::default(); peaks.len()];
        for (cell, sum) in self.sums.iter().enumerate().filter(|(_, sum)| sum.weight > 0.0) {
            if let Some(nearest) = (0..peaks.len()).min_by_key(|&peak| self.away(peaks[peak], cell)) {
                found[nearest].join(sum);
            }
        }
        found.iter().filter(|sum| sum.weight >= LEAST_POWER).map(Sum::emission).collect()
    }
}

fn is_glass([red, _, blue]: [f32; 3], alpha: f32) -> bool {
    let (red, blue) = (red / alpha, blue / alpha);
    alpha < SEE_THROUGH || (blue > 0.3 && blue - red > 0.07)
}

impl Emissions {
    pub fn of(sheet: &Rgba, frame: &AssetFrame) -> Self {
        let (mut whole, mut vivid) = (Cells::new(frame), Cells::new(frame));
        let (mut seen, mut clear) = (0_u32, 0_u32);
        let (x0, width) = (usize::from(frame.x) * 4, usize::from(frame.w) * 4);
        for y in 0..usize::from(frame.h) {
            let start = (usize::from(frame.y) + y) * sheet.width as usize * 4 + x0;
            let Some(row) = sheet.pixels.get(start..start + width) else { break };
            for (x, px) in row.as_chunks::<4>().0.iter().enumerate().filter(|(_, px)| px[3] > 0) {
                let color = [px[0], px[1], px[2]].map(|channel| f32::from(channel) / 255.0);
                seen += 1;
                clear += u32::from(is_glass(color, f32::from(px[3]) / 255.0));
                let level = color[0].max(color[1]).max(color[2]);
                whole.add((x, y), color, level);
                let over = ((level - DIM) / (1.0 - DIM)).max(0.0);
                let richness = 1.0 - color[0].min(color[1]).min(color[2]) / level.max(f32::MIN_POSITIVE);
                vivid.add((x, y), color, over * over * (PALE + (1.0 - PALE) * richness));
            }
        }
        Self { whole: whole.weigh().points(), vivid: vivid.weigh().points(), glass: clear as f32 / seen.max(1) as f32 }
    }
}

pub fn measure(library: &Library, sheet: &Rgba) -> AHashMap<(u16, u16), Emissions> {
    let own = library.assets.iter().filter(|(name, _)| !library.borrowed.contains(*name));
    own.map(|(_, frame)| ((frame.x, frame.y), Emissions::of(sheet, frame))).filter(|(_, found)| !found.whole.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u16, height: u16, paint: impl Fn(i32, i32) -> [u8; 3]) -> Emissions {
        let pixels = (0..i32::from(height)).flat_map(|y| (0..i32::from(width)).map(move |x| (x, y))).flat_map(|(x, y)| {
            let [r, g, b] = paint(x, y);
            [r, g, b, 255]
        });
        let sheet = Rgba { width: width.into(), height: height.into(), pixels: pixels.collect() };
        Emissions::of(&sheet, &AssetFrame { w: width, h: height, ..Default::default() })
    }

    #[test]
    fn a_soft_halo_is_one_light_in_its_middle() {
        let halo = |x: i32, y: i32| {
            let away = f64::from((x - 45).pow(2) + (y - 60).pow(2)).sqrt();
            [(255.0 - away * 5.0).max(0.0) as u8, (120.0 - away * 3.0).max(0.0) as u8, 0]
        };
        let found = picture(90, 120, halo);
        let [light] = &*found.whole else { panic!("{:?}", found.whole) };
        assert!((light.at[0] - 45.5).abs() < 1.0 && (light.at[1] - 60.5).abs() < 1.0, "{light:?}");
        assert!(light.color[0] == 1.0 && light.color[1] < 0.6, "{light:?}");
    }

    #[test]
    fn a_wide_faint_glow_is_less_intense_than_a_small_bright_one() {
        let faint = picture(120, 96, |_, _| [60, 50, 0]);
        let lamp = picture(24, 24, |_, _| [250, 220, 120]);
        let light = |found: &Emissions| (found.whole[0].power, found.whole[0].intensity);
        let ((wide, dim), (small, clear)) = (light(&faint), light(&lamp));
        assert!(wide > small * 4.0 && dim < 0.3 && clear > 0.9, "{wide} {dim} {small} {clear}");
    }

    #[test]
    fn a_garland_has_a_light_in_every_bulb() {
        let bulbs = [(8, 8), (60, 14), (110, 8)];
        let garland =
            |x: i32, y: i32| if bulbs.iter().any(|&(bx, by)| (x - bx).abs() < 4 && (y - by).abs() < 4) { [0, 255, 40] } else { [0; 3] };
        let mut lights: Vec<i32> = picture(120, 24, garland).whole.iter().map(|light| light.at[0].round() as i32).collect();
        lights.sort_unstable();
        assert!(picture(120, 24, garland).whole.iter().all(|light| light.intensity > 0.9), "a bulb is small and bright");
        assert!(lights.iter().zip(bulbs).all(|(at, (x, _))| (at - x).abs() <= 1) && lights.len() == 3, "{lights:?}");
    }

    #[test]
    fn a_coloured_ball_is_more_vivid_than_snow() {
        let found = picture(60, 24, |x, y| match (x, y) {
            (2..12, 2..12) => [255, 30, 30],
            (40..50, 2..12) => [255, 255, 255],
            _ => [20, 60, 30],
        });
        assert_eq!(found.vivid.first().map(|light| light.at[0].round() as i32), Some(7), "{:?}", found.vivid);
        assert!(found.vivid.iter().skip(1).all(|light| light.power < found.vivid[0].power * 0.3));
    }

    #[test]
    fn a_dim_picture_has_nothing_vivid() {
        let found = picture(24, 24, |_, _| [90, 90, 90]);
        assert!(found.vivid.is_empty() && found.whole.len() == 1, "{found:?}");
        assert_eq!(picture(24, 24, |_, _| [0; 3]), Emissions::default());
        let window = picture(20, 20, |x, _| if x % 4 == 0 { [120, 120, 120] } else { [80, 140, 150] });
        assert!((window.glass - 0.75).abs() < 0.01 && found.glass == 0.0);
    }
}
