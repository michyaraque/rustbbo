use platform::local::{self, Response};

const SIZE: u32 = 110;
const PALETTE: [[u8; 3]; 5] = [[0x4E, 0x9A, 0xD6], [0xE0, 0x8A, 0x3C], [0x6B, 0xB3, 0x5A], [0xB0, 0x5C, 0xC8], [0xD6, 0x4E, 0x5E]];

fn image(id: usize) -> Vec<u8> {
    let [r, g, b] = PALETTE[id % PALETTE.len()];
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let floor = y > SIZE / 2 + x.abs_diff(SIZE / 2) / 2;
            let shade = |c: u8| if floor { c / 2 } else { c };
            pixels.extend_from_slice(&[shade(r), shade(g), shade(b), 0xFF]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&pixels);
    }
    out
}

fn answer(path: &str) -> Response {
    let id = path.rsplit('/').next().and_then(|f| f.strip_suffix(".png")).and_then(|id| id.parse::<usize>().ok());
    match id.filter(|&id| super::navigator::has_thumbnail(id as i32)) {
        Some(id) => Response::ok("image/png", image(id)),
        None => Response::refused(404),
    }
}

pub fn serve() -> std::io::Result<Vec<String>> {
    let root = local::serve("demo-thumbnails", async |request| answer(&request.path))?;
    Ok(vec![format!("navigator.thumbnail.url_base={root}/navigator-thumbnail/")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_thumbnails_decode_as_room_sized_pictures() {
        let decoded = assets::image::decode_png(&image(2)).unwrap();
        assert_eq!((decoded.width, decoded.height), (SIZE, SIZE));
    }
}
