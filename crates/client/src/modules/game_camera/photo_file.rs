use std::io;
use std::path::{Path, PathBuf};

use assets::image::Rgba;
use jiff::ZonedDateTime;

const HOME: [&str; 2] = ["USERPROFILE", "HOME"];
const DOWNLOADS: &str = "Downloads";

pub fn file_name(taken: &ZonedDateTime) -> String {
    taken.strftime("Habbo_%Y-%m-%d_%H-%M-%S.png").to_string()
}

pub fn downloads() -> Option<PathBuf> {
    HOME.iter().find_map(std::env::var_os).map(|home| Path::new(&home).join(DOWNLOADS)).filter(|folder| folder.is_dir())
}

pub fn save(folder: &Path, name: &str, image: &Rgba) -> io::Result<PathBuf> {
    let path = folder.join(name);
    let mut encoder = png::Encoder::new(io::BufWriter::new(std::fs::File::create(&path)?), image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image.pixels)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_photos_carry_their_date_and_pixels() {
        let taken = "2026-03-04T05:06:07[UTC]".parse::<ZonedDateTime>().unwrap();
        let name = file_name(&taken);
        assert_eq!(name, "Habbo_2026-03-04_05-06-07.png");
        let image = Rgba { width: 1, height: 2, pixels: vec![1, 2, 3, 255, 4, 5, 6, 255] };
        let folder = std::env::temp_dir().join(format!("photo-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = save(&folder, &name, &image).unwrap();
        assert_eq!(assets::image::decode_png(&std::fs::read(&path).unwrap()).unwrap(), image);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
