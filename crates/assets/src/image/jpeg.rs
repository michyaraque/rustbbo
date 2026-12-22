use zune_jpeg::JpegDecoder;
use zune_jpeg::errors::DecodeErrors;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use super::{ImageError, Rgba};

const SIGNATURE: &[u8] = &[0xFF, 0xD8, 0xFF];
const MAX_BYTES: usize = 8 << 20;
const MAX_SIDE: usize = 4096;

#[derive(Debug, thiserror::Error)]
pub enum JpegError {
    #[error("{0} bytes are too many")]
    TooHeavy(usize),
    #[error("{0:?}")]
    Decoder(DecodeErrors),
    #[error("no picture size")]
    Unsized,
}

pub fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(SIGNATURE)
}

pub fn decode(bytes: &[u8]) -> Result<Rgba, ImageError> {
    if bytes.len() > MAX_BYTES {
        return Err(JpegError::TooHeavy(bytes.len()).into());
    }
    let options = DecoderOptions::default().set_max_width(MAX_SIDE).set_max_height(MAX_SIDE).jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let pixels = decoder.decode().map_err(JpegError::Decoder)?;
    let (width, height) = decoder.dimensions().ok_or(JpegError::Unsized)?;
    if pixels.len() != width * height * 4 {
        return Err(ImageError::Layout);
    }
    Ok(Rgba { width: width as u32, height: height as u32, pixels })
}

#[cfg(test)]
mod tests {
    use super::super::decode_premultiplied;
    use super::*;

    const TWO_TONE: &[u8] = include_bytes!("../../tests/pictures/two_tone.jpg");
    const PROGRESSIVE: &[u8] = include_bytes!("../../tests/pictures/two_tone_progressive.jpg");
    const GRAY: &[u8] = include_bytes!("../../tests/pictures/gray.jpg");

    fn pixel(image: &Rgba, x: u32, y: u32) -> [u8; 4] {
        image.pixels.as_chunks::<4>().0[(y * image.width + x) as usize]
    }

    fn close(seen: [u8; 4], wanted: [u8; 4]) -> bool {
        seen.iter().zip(wanted).all(|(&a, b)| a.abs_diff(b) <= 8)
    }

    #[test]
    fn baseline_and_progressive_pictures_decode_to_opaque_pixels() {
        for bytes in [TWO_TONE, PROGRESSIVE] {
            let image = decode_premultiplied(bytes).unwrap();
            assert_eq!((image.width, image.height), (24, 16));
            assert!(close(pixel(&image, 2, 3), [200, 40, 40, 255]), "{:?}", pixel(&image, 2, 3));
            assert!(close(pixel(&image, 22, 12), [40, 40, 200, 255]), "{:?}", pixel(&image, 22, 12));
        }
    }

    #[test]
    fn gray_pictures_repeat_their_only_channel() {
        let [r, g, b, a] = pixel(&decode(GRAY).unwrap(), 2, 3);
        assert_eq!((r, g, a), (g, b, 255));
    }

    #[test]
    fn oversized_broken_and_cut_pictures_are_refused_or_survive() {
        let mut wide = TWO_TONE.to_vec();
        let frame = wide.windows(2).position(|marker| marker == [0xFF, 0xC0]).unwrap();
        wide[frame + 7..frame + 9].copy_from_slice(&[0xFF, 0xFF]);
        assert!(decode(&wide).is_err());
        assert!(decode(&[SIGNATURE, &[0; 40]].concat()).is_err());
        assert!(matches!(decode(&vec![0xFF; MAX_BYTES + 1]), Err(ImageError::Jpeg(JpegError::TooHeavy(_)))));
        for cut in 0..TWO_TONE.len() {
            if let Ok(image) = decode(&TWO_TONE[..cut]) {
                assert_eq!(image.pixels.len(), (image.width * image.height * 4) as usize);
            }
        }
    }
}
