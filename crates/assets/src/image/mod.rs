mod jpeg;

pub use jpeg::JpegError;

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("png: {0}")]
    Png(#[from] png::DecodingError),
    #[error("gif: {0}")]
    Gif(#[from] gif::DecodingError),
    #[error("jpeg: {0}")]
    Jpeg(#[from] JpegError),
    #[error("gif has no frames")]
    EmptyGif,
    #[error("unsupported png layout")]
    Layout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

const NO_AVERAGE: u32 = 0xFF_FF_FF;

pub fn average_color(image: &Rgba) -> u32 {
    let (mut sums, mut count) = ([0u64; 3], 0u64);
    for px in image.pixels.as_chunks::<4>().0.iter().filter(|px| px[3] > 0) {
        for (sum, &channel) in sums.iter_mut().zip(&px[..3]) {
            *sum += u64::from(channel) * u64::from(u8::MAX) / u64::from(px[3]);
        }
        count += 1;
    }
    match count {
        0 => NO_AVERAGE,
        _ => sums.iter().fold(0, |color, sum| (color << 8) | (sum / count) as u32),
    }
}

const GIF_SIGNATURE: &[u8] = b"GIF8";

pub fn half_nearest(src: &Rgba) -> Rgba {
    let (width, height) = (src.width / 2, src.height / 2);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let row = ((2 * y + 1) * src.width) as usize * 4;
        for x in 0..width {
            let at = row + (2 * x + 1) as usize * 4;
            pixels.extend_from_slice(&src.pixels[at..at + 4]);
        }
    }
    Rgba { width, height, pixels }
}

/// Makes a picture several whole times smaller: each pixel is the mean of a square of the picture.
pub fn averaged(src: &Rgba, times: u32) -> Rgba {
    let times = times.max(1);
    let (width, height) = (src.width / times, src.height / times);
    let area = times * times;
    let line = src.width as usize * 4;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let rows = src.pixels.chunks_exact(line).skip((y * times) as usize).take(times as usize);
        for x in 0..width {
            let start = (x * times) as usize * 4;
            let square = rows.clone().flat_map(|row| row[start..start + times as usize * 4].as_chunks::<4>().0);
            let sums = square.fold([0u32; 4], |sums, pixel| std::array::from_fn(|at| sums[at] + u32::from(pixel[at])));
            pixels.extend(sums.map(|sum| ((sum + area / 2) / area) as u8));
        }
    }
    Rgba { width, height, pixels }
}

pub fn decode_premultiplied(bytes: &[u8]) -> Result<Rgba, ImageError> {
    match bytes {
        _ if bytes.starts_with(GIF_SIGNATURE) => decode_gif_premultiplied(bytes),
        _ if jpeg::is_jpeg(bytes) => jpeg::decode(bytes),
        _ => decode_png_premultiplied(bytes),
    }
}

fn decode_gif_premultiplied(bytes: &[u8]) -> Result<Rgba, ImageError> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(std::io::Cursor::new(bytes))?;
    let (width, height) = (decoder.width() as u32, decoder.height() as u32);
    let frame = decoder.read_next_frame()?.ok_or(ImageError::EmptyGif)?;
    let mut pixels = vec![0; width as usize * height as usize * 4];
    let (left, top, w) = (frame.left as usize, frame.top as usize, frame.width as usize);
    for (row, line) in frame.buffer.chunks_exact(w * 4).enumerate() {
        let y = top + row;
        if y >= height as usize {
            break;
        }
        let start = (y * width as usize + left) * 4;
        let end = (start + line.len()).min((y + 1) * width as usize * 4);
        pixels[start..end].copy_from_slice(&line[..end - start]);
    }
    let mut out = Rgba { width, height, pixels };
    premultiply(&mut out.pixels);
    Ok(out)
}

pub fn decode_png_premultiplied(bytes: &[u8]) -> Result<Rgba, ImageError> {
    let mut out = decode_png(bytes)?;
    premultiply(&mut out.pixels);
    Ok(out)
}

pub fn decode_png(bytes: &[u8]) -> Result<Rgba, ImageError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or(ImageError::Layout)?];
    let info = reader.next_frame(&mut buf)?;
    buf.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(ImageError::Layout),
    };
    Ok(Rgba { width: info.width, height: info.height, pixels })
}

pub fn premultiply(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages_only_count_visible_pixels() {
        let image = Rgba { width: 3, height: 1, pixels: vec![200, 0, 100, 255, 50, 0, 25, 128, 9, 9, 9, 0] };
        assert_eq!(average_color(&image), 0x95_00_4A);
        assert_eq!(average_color(&Rgba { width: 1, height: 1, pixels: vec![0; 4] }), NO_AVERAGE);
    }

    #[test]
    fn a_smaller_picture_is_the_mean_of_each_square() {
        let pixels = [0u8, 10, 99, 20, 30, 99].iter().flat_map(|&red| [red, 0, 0, 255]).collect();
        let image = Rgba { width: 3, height: 2, pixels };
        assert_eq!(averaged(&image, 2), Rgba { width: 1, height: 1, pixels: vec![15, 0, 0, 255] });
        assert_eq!(averaged(&image, 1), image);
        assert!(averaged(&image, 3).pixels.is_empty());
    }

    #[test]
    fn halving_samples_the_pixel_under_each_target_centre() {
        let pixels = (0..5 * 3).flat_map(|i| [i as u8, 0, 0, 255]).collect();
        let half = half_nearest(&Rgba { width: 5, height: 3, pixels });
        assert_eq!((half.width, half.height), (2, 1));
        assert_eq!(half.pixels.chunks(4).map(|p| p[0]).collect::<Vec<_>>(), vec![6, 8]);
    }
}
