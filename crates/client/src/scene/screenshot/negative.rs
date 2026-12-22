use assets::image::Rgba;

const OPAQUE: u8 = 255;
const CHANNELS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Reduction {
    pub(super) step: f32,
    pub(super) size: (u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trim {
    Whole,
    Cropped { fill: Option<u32> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Negative {
    pub(super) image: Rgba,
    pub(super) reduction: Option<Reduction>,
    pub(super) trim: Trim,
}

fn pixel(image: &Rgba, x: usize, y: usize) -> [u8; CHANNELS] {
    let at = (y * image.width as usize + x) * CHANNELS;
    [image.pixels[at], image.pixels[at + 1], image.pixels[at + 2], image.pixels[at + 3]]
}

fn reduced(image: &Rgba, Reduction { step, size }: Reduction) -> Rgba {
    let last = [image.width.saturating_sub(1) as usize, image.height.saturating_sub(1) as usize];
    let between = |at: u32, axis: usize| {
        let centre = (at as f32 + 0.5) * step - 0.5;
        let near = centre.floor().max(0.0);
        let first = (near as usize).min(last[axis]);
        (first, (first + 1).min(last[axis]), (centre - near).clamp(0.0, 1.0))
    };
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    let mut pixels = Vec::with_capacity(size.0 as usize * size.1 as usize * CHANNELS);
    for y in 0..size.1 {
        let (top, bottom, down) = between(y, 1);
        for x in 0..size.0 {
            let (left, right, across) = between(x, 0);
            let corners = [pixel(image, left, top), pixel(image, right, top), pixel(image, left, bottom), pixel(image, right, bottom)];
            pixels.extend([0, 1, 2, 3].map(|channel| {
                let [a, b, c, d] = corners.map(|corner| f32::from(corner[channel]));
                mix(mix(a, b, across), mix(c, d, across), down).round() as u8
            }));
        }
    }
    Rgba { width: size.0, height: size.1, pixels }
}

fn cropped(image: &Rgba) -> Rgba {
    let (width, height) = (image.width as usize, image.height as usize);
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    for y in 0..height {
        for x in (0..width).filter(|&x| pixel(image, x, y)[3] != 0) {
            (left, right) = (left.min(x), right.max(x + 1));
            (top, bottom) = (top.min(y), y + 1);
        }
    }
    if left >= right {
        return Rgba { width: 1, height: 1, pixels: vec![0; CHANNELS] };
    }
    let row = |y: usize| &image.pixels[(y * width + left) * CHANNELS..(y * width + right) * CHANNELS];
    Rgba { width: (right - left) as u32, height: (bottom - top) as u32, pixels: (top..bottom).flat_map(row).copied().collect() }
}

fn divided(value: u32, by: u32) -> u8 {
    ((value + by / 2) / by).min(u32::from(OPAQUE)) as u8
}

fn fill_behind(image: &mut Rgba, rgb: u32) {
    let behind = [rgb >> 16, rgb >> 8, rgb].map(|channel| channel & 0xFF);
    for texel in image.pixels.as_chunks_mut::<CHANNELS>().0 {
        let gap = u32::from(OPAQUE - texel[3]);
        for (channel, behind) in texel.iter_mut().zip(behind) {
            *channel = channel.saturating_add(divided(behind * gap, u32::from(OPAQUE)));
        }
        texel[3] = OPAQUE;
    }
}

fn unpremultiply(image: &mut Rgba) {
    for texel in image.pixels.as_chunks_mut::<CHANNELS>().0.iter_mut().filter(|texel| !matches!(texel[3], 0 | OPAQUE)) {
        let alpha = u32::from(texel[3]);
        for channel in &mut texel[..3] {
            *channel = divided(u32::from(*channel) * u32::from(OPAQUE), alpha);
        }
    }
}

impl Negative {
    pub fn develop(self) -> Rgba {
        let mut image = match self.reduction {
            Some(reduction) => reduced(&self.image, reduction),
            None => self.image,
        };
        if let Trim::Cropped { fill } = self.trim {
            image = cropped(&image);
            if let Some(rgb) = fill {
                fill_behind(&mut image, rgb);
            }
        }
        unpremultiply(&mut image);
        image
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn negative(width: u32, pixels: &[[u8; 4]], reduction: Option<Reduction>, trim: Trim) -> Negative {
        let height = pixels.len() as u32 / width;
        Negative { image: Rgba { width, height, pixels: pixels.concat() }, reduction, trim }
    }

    #[test]
    fn a_cropped_picture_ends_where_its_pixels_do() {
        let (empty, red) = ([0; 4], [128, 0, 0, 128]);
        let pixels = [empty, empty, empty, empty, red, red, empty, empty, red];
        let picture = negative(3, &pixels, None, Trim::Cropped { fill: None }).develop();
        assert_eq!((picture.width, picture.height), (2, 2));
        let red = [255, 0, 0, 128];
        assert_eq!(picture.pixels, [red, red, empty, red].concat());
    }

    #[test]
    fn the_background_is_put_behind_a_picture_already_cropped() {
        let pixels = [[0; 4], [128, 0, 0, 128]];
        let picture = negative(2, &pixels, None, Trim::Cropped { fill: Some(0x00_00_FF) }).develop();
        assert_eq!((picture.width, picture.pixels), (1, vec![128, 0, 127, 255]));
    }

    #[test]
    fn a_picture_without_pixels_crops_to_a_single_one() {
        let picture = negative(2, &[[0; 4], [0; 4]], None, Trim::Cropped { fill: None }).develop();
        assert_eq!((picture.width, picture.height, picture.pixels), (1, 1, vec![0; 4]));
    }

    #[test]
    fn a_far_view_is_reduced_by_averaging_its_blocks() {
        let (white, black) = ([255; 4], [0, 0, 0, 255]);
        let half = Reduction { step: 2.0, size: (1, 1) };
        let picture = negative(2, &[white, black, black, white], Some(half), Trim::Whole).develop();
        assert_eq!((picture.width, picture.height, picture.pixels), (1, 1, vec![128, 128, 128, 255]));
    }
}
