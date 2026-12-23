/// How many pictures of a plugin the shop shows.
pub const MOST_PICTURES: usize = 4;
/// The bytes of the largest picture.
pub const LARGEST_PICTURE: usize = 1 << 20;
/// The longest side of a picture.
const LONGEST_SIDE: u32 = 1280;

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const WIDTH: std::ops::Range<usize> = 16..20;
const HEIGHT: std::ops::Range<usize> = 20..24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    #[error("it is not a PNG picture")]
    NotPng,
    #[error("it is larger than {} KB", LARGEST_PICTURE >> 10)]
    TooHeavy,
    #[error("one of its sides has more than {LONGEST_SIDE} pixels")]
    TooLarge,
}

/// The size of a PNG, read from its header without opening it.
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let side = |at: std::ops::Range<usize>| png.get(at).and_then(|bytes| bytes.try_into().ok()).map(u32::from_be_bytes);
    side(WIDTH).zip(side(HEIGHT)).filter(|_| png.starts_with(SIGNATURE))
}

/// The size of a picture of the shop, read before it is opened.
///
/// # Errors
/// When it is not a PNG or it is too large.
pub fn picture_size(png: &[u8]) -> Result<(u32, u32), PictureError> {
    if png.len() > LARGEST_PICTURE {
        return Err(PictureError::TooHeavy);
    }
    let size = png_size(png).ok_or(PictureError::NotPng)?;
    let is_sane = |side| (1..=LONGEST_SIDE).contains(&side);
    if is_sane(size.0) && is_sane(size.1) { Ok(size) } else { Err(PictureError::TooLarge) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        [SIGNATURE, b"\0\0\0\rIHDR", &width.to_be_bytes(), &height.to_be_bytes()].concat()
    }

    #[test]
    fn a_picture_is_measured_before_it_is_opened() {
        assert_eq!(picture_size(&png(1100, 720)), Ok((1100, 720)));
        assert_eq!(picture_size(&png(60_000, 60_000)), Err(PictureError::TooLarge));
        assert_eq!(picture_size(&png(0, 9)), Err(PictureError::TooLarge));
        assert_eq!((picture_size(b"GIF89a"), picture_size(SIGNATURE)), (Err(PictureError::NotPng), Err(PictureError::NotPng)));
        assert_eq!(picture_size(&vec![0; LARGEST_PICTURE + 1]), Err(PictureError::TooHeavy));
    }
}
