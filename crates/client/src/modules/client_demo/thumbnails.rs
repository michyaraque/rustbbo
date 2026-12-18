use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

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

fn respond(mut stream: TcpStream) {
    let mut line = String::new();
    if BufReader::new(&stream).read_line(&mut line).is_err() {
        return;
    }
    let path = line.split_whitespace().nth(1).unwrap_or_default();
    let id = path.rsplit('/').next().and_then(|f| f.strip_suffix(".png")).and_then(|id| id.parse::<usize>().ok());
    let _ = match id.filter(|&id| super::navigator::has_thumbnail(id as i32)) {
        Some(id) => {
            let body = image(id);
            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(&body))
        }
        None => stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    };
}

pub fn serve() -> std::io::Result<Vec<String>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let root = format!("http://{}/navigator-thumbnail/", listener.local_addr()?);
    std::thread::Builder::new().name("demo-thumbnails".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || respond(stream));
        }
    })?;
    Ok(vec![format!("navigator.thumbnail.url_base={root}")])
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
