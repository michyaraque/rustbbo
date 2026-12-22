use std::io;

use assets::image::Rgba;
use jiff::ZonedDateTime;

pub fn photo_name(taken: &ZonedDateTime) -> String {
    taken.strftime("Habbo_%Y-%m-%d_%H-%M-%S.png").to_string()
}

pub fn encode(image: &Rgba) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image.pixels)?;
    Ok(out)
}

pub fn save(name: &str, image: &Rgba) -> io::Result<String> {
    platform::files::save_download(name, &encode(image)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_photos_carry_their_date_and_pixels() {
        let taken = "2026-03-04T05:06:07[UTC]".parse::<ZonedDateTime>().unwrap();
        let name = photo_name(&taken);
        assert_eq!(name, "Habbo_2026-03-04_05-06-07.png");
        let image = Rgba { width: 1, height: 2, pixels: vec![1, 2, 3, 255, 4, 5, 6, 255] };
        assert_eq!(assets::image::decode_png(&encode(&image).unwrap()).unwrap(), image);
    }
}
