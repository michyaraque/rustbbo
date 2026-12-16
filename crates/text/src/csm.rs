use crate::num::fr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorType {
    Dark,
    Light,
}

impl ColorType {
    pub fn of(rgb: u32) -> Self {
        let [_, r, g, b] = rgb.to_be_bytes();
        if 30 * r as u32 + 59 * g as u32 + 11 * b as u32 > 20000 { ColorType::Light } else { ColorType::Dark }
    }
}

#[derive(Debug, Clone, Copy)]
struct Record {
    pixel_size: f64,
    outside: f64,
    inside: f64,
}

const fn r(pixel_size: f64, outside: f64, inside: f64) -> Record {
    Record { pixel_size, outside, inside }
}

const TABLES: [[&[Record]; 2]; 3] = [
    [
        &[
            r(8.0, -0.5299999713897705, 0.25),
            r(12.0, -0.4399999976158142, 0.20000000298023224),
            r(13.333333969116211, -0.43799999356269836, 0.23800000548362732),
            r(26.666667938232422, -0.6000000238418579, 0.4000000059604645),
        ],
        &[
            r(8.0, -0.824999988079071, 0.07500000298023224),
            r(12.0, -0.824999988079071, 0.02500000037252903),
            r(16.0, -0.8199999928474426, 0.11999999731779099),
            r(26.666667938232422, -0.8600000143051147, 0.3400000035762787),
        ],
    ],
    [
        &[
            r(8.0, -0.4399999976158142, 0.4359999895095825),
            r(10.666666984558105, -0.4300000071525574, 0.49399998784065247),
            r(12.0, -0.41999998688697815, 0.5600000023841858),
            r(17.33333396911621, -0.41999998688697815, 0.5600000023841858),
            r(26.666667938232422, -0.4699999988079071, 0.6100000143051147),
        ],
        &[
            r(8.0, -0.675000011920929, 0.07500000298023224),
            r(12.0, -0.5450000166893005, 0.3050000071525574),
            r(16.0, -0.5, 0.4399999976158142),
            r(26.666667938232422, -0.550000011920929, 0.6499999761581421),
        ],
    ],
    [
        &[
            r(8.0, -0.41999998688697815, 0.5600000023841858),
            r(16.0, -0.41999998688697815, 0.5600000023841858),
            r(26.666667938232422, -0.4699999988079071, 0.6100000143051147),
        ],
        &[
            r(8.0, -0.574999988079071, 0.17499999701976776),
            r(12.0, -0.39500001072883606, 0.45500001311302185),
            r(16.0, -0.41999998688697815, 0.5199999809265137),
            r(26.666667938232422, -0.550000011920929, 0.6499999761581421),
        ],
    ],
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutoffs {
    pub outside: f64,
    pub inside: f64,
}

fn interpolate(pixel_size: f64, table: &[Record]) -> (f64, f64) {
    let size = fr(pixel_size);
    let (first, last) = (table[0], table[table.len() - 1]);
    if size <= first.pixel_size {
        return (first.outside, first.inside);
    }
    if size >= last.pixel_size {
        return (last.outside, last.inside);
    }
    for pair in table.windows(2) {
        let (d, o) = (pair[0], pair[1]);
        if size <= o.pixel_size {
            let c = fr((size - d.pixel_size) / (o.pixel_size - d.pixel_size));
            return (fr(d.outside + (o.outside - d.outside) * c), fr(d.inside + (o.inside - d.inside) * c));
        }
    }
    (last.outside, last.inside)
}

pub fn text_field_cutoffs(pixel_size: f64, thickness: f64, sharpness: f64, color: ColorType, table: usize) -> Cutoffs {
    let records = TABLES[table.min(TABLES.len() - 1)][color as usize];
    let (outside, inside) = interpolate(pixel_size, records);
    let a = sharpness.clamp(-400.0, 400.0) / 1e4;
    let s = thickness.clamp(-200.0, 200.0) / 1e4;
    Cutoffs { outside: outside + pixel_size * (a / 2.0 - s), inside: inside - pixel_size * (a / 2.0 + s) }
}
