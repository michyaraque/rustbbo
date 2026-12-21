use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use assets::gamedata::Furnidata;
use proto::messages::{CameraPublishStatus, CompetitionStatus, InitCamera, ThumbnailStatus, inflate_picture};
use proto::wire::Reader;

use super::room::{DemoRoom, Sink};

pub const HANDLED: [&str; 6] =
    ["RequestCameraConfiguration", "RenderRoom", "RenderRoomThumbnail", "PurchasePhoto", "PublishPhoto", "PhotoCompetition"];
pub const PHOTO_CLASS: &str = "external_image_wallitem_poster_small";
const PRICES: InitCamera = InitCamera { credit_price: 2, ducket_price: 1, publish_ducket_price: 10 };
const PUBLISH_WAIT_SECONDS: i32 = 90;
const PHOTO_SIZE: u32 = 320;
const SMALL_SIZE: u32 = 90;
const SMALL_SUFFIX: &str = "_small.png";
const PHOTOS: &str = "/photos/";
const PHOTO_DATA: &str = "/photodata/";
const TAKEN_MS: i64 = 1_767_225_600_000;
const SKY: [[u8; 3]; 3] = [[0x5B, 0xA7, 0xE0], [0xE8, 0x9A, 0x4C], [0x7A, 0x5C, 0xC0]];
const WALL: [(&str, &str); 3] = [
    (":w=8,0 l=8,30 r", r#"{"w":"beach-0","n":"Alma","s":2,"u":"u0","t":1767225600000,"m":"A day at the beach"}"#),
    (":w=9,0 l=8,30 r", r#"{"id":"sunset-1"}"#),
    (":w=10,0 l=8,30 r", r#"{"id":"hidden-2"}"#),
];
const REJECTED_ID: &str = "hidden-2";

pub fn wall(furnidata: &Furnidata) -> impl Iterator<Item = (i32, String, String)> + '_ {
    let photos = furnidata.find_wall(PHOTO_CLASS).map(|kind| kind.id);
    photos.into_iter().flat_map(|type_id| WALL.iter().map(move |&(at, data)| (type_id, at.to_string(), data.to_string())))
}

pub fn photo_data(item: i32) -> String {
    format!(r#"{{"w":"demo-{item}","n":"Demo","s":1,"u":"u{item}","t":{TAKEN_MS},"m":"Photo {item}"}}"#)
}

#[derive(Default)]
pub struct DemoCamera {
    rendered: u32,
    published: bool,
}

fn describe(r: &mut Reader) -> Option<serde_json::Value> {
    let size = usize::try_from(r.int().ok()?).ok()?;
    let text = inflate_picture(r.bytes(size).ok()?).ok()?;
    let picture: serde_json::Value = serde_json::from_str(&text).map_err(|e| log::warn!("demo camera: {e}")).ok()?;
    let count = |key: &str| picture.get(key).and_then(serde_json::Value::as_array).map_or(0, Vec::len);
    log::info!("demo camera: {} planes, {} sprites, {} filters", count("planes"), count("sprites"), count("filters"));
    log::debug!("demo camera: {text}");
    Some(picture)
}

impl DemoCamera {
    pub fn handle(
        &mut self,
        out: &mut impl Sink,
        room: &mut DemoRoom,
        name: &str,
        r: &mut Reader,
    ) -> Result<(), String> {
        match name {
            "RequestCameraConfiguration" => out.send("InitCamera", |w| PRICES.write(w)),
            "RenderRoom" => {
                let url = match describe(r) {
                    Some(_) => {
                        self.rendered += 1;
                        self.published = false;
                        format!("demo-{}.png", self.rendered)
                    }
                    None => String::new(),
                };
                out.send("CameraStorageUrl", |w| {
                    w.str(&url);
                })
            }
            "RenderRoomThumbnail" => {
                let status = if describe(r).is_some() { ThumbnailStatus::Saved } else { ThumbnailStatus::RenderLimitHit };
                out.send("ThumbnailStatus", |w| status.write(w))
            }
            "PurchasePhoto" => {
                if let Some(kind) = room.photo.clone() {
                    room.receive(out, &kind, true, 1)?;
                }
                out.send("CameraPurchaseOK", |_| {})
            }
            "PhotoCompetition" => out.send("CompetitionStatus", |w| CompetitionStatus::Submitted.write(w)),
            "PublishPhoto" => {
                let status = if std::mem::replace(&mut self.published, true) {
                    CameraPublishStatus::Wait { seconds: PUBLISH_WAIT_SECONDS }
                } else {
                    CameraPublishStatus::Published { extra_data_id: Some(format!("demo-{}", self.rendered)) }
                };
                out.send("CameraPublishStatus", |w| status.write(w))
            }
            _ => Ok(()),
        }
    }
}

fn image(name: &str, size: u32) -> Vec<u8> {
    let seed = name.bytes().map(usize::from).sum::<usize>();
    let [r, g, b] = SKY[seed % SKY.len()];
    let sun = (size * 2 / 3, size / 4, size / 9);
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x.abs_diff(sun.0), y.abs_diff(sun.1));
            let hill = size * 2 / 3 + x.abs_diff(size / 3) / 4;
            let px = if dx * dx + dy * dy < sun.2 * sun.2 {
                [0xFF, 0xF2, 0xB0]
            } else if y > hill {
                [0x4C, 0x8C, 0x4A]
            } else {
                [r, g, b]
            };
            pixels.extend_from_slice(&[px[0], px[1], px[2], 0xFF]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let written = encoder.write_header().and_then(|mut writer| writer.write_image_data(&pixels));
    if let Err(e) = written {
        log::warn!("demo photo: {e}");
    }
    out
}

fn photo_answer(method: &str, path: &str, body: &str) -> Option<(&'static str, Vec<u8>)> {
    if let Some(name) = path.split_once(PHOTOS).map(|(_, name)| name) {
        let size = if name.ends_with(SMALL_SUFFIX) { SMALL_SIZE } else { PHOTO_SIZE };
        return Some(("image/png", image(name.trim_end_matches(SMALL_SUFFIX).trim_end_matches(".png"), size)));
    }
    let id = path.split_once(PHOTO_DATA)?.1;
    let answer = if method == "POST" {
        let ids: Vec<String> = serde_json::from_str(body).ok()?;
        let entry = |id: String| match id.as_str() {
            REJECTED_ID => serde_json::json!({ "id": id, "status": "REJECTED" }),
            _ => serde_json::json!({ "id": id, "url": format!("{id}.png") }),
        };
        ids.into_iter().map(entry).collect::<Vec<_>>().into()
    } else {
        (id != REJECTED_ID).then(|| {
            serde_json::json!({ "w": id, "creator_name": "Ruth", "creator_id": 3, "unique_id": id, "time": TAKEN_MS, "caption": "Sunset" })
        })?
    };
    Some(("application/json", answer.to_string().into_bytes()))
}

fn respond(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let (mut request, mut length) = (String::new(), 0);
    reader.read_line(&mut request)?;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? <= 2 {
            break;
        }
        if let Some((name, value)) = header.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("content-length")) {
            log::trace!("demo photos: {name}{value}");
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let mut words = request.split_whitespace();
    let (method, path) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
    match photo_answer(method, path, &String::from_utf8_lossy(&body)) {
        Some((kind, answer)) => {
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len())?;
            stream.write_all(&answer)
        }
        None => stream.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    }
}

pub fn serve() -> std::io::Result<Vec<String>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let root = format!("http://{}", listener.local_addr()?);
    std::thread::Builder::new().name("demo-photos".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                if let Err(e) = respond(stream) {
                    log::debug!("demo photos: {e}");
                }
            });
        }
    })?;
    Ok(vec![format!("stories.image_url_base={root}{PHOTOS}"), format!("extra_data_service_url={root}{PHOTO_DATA}")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_service_answers_pictures_batches_and_rejections() {
        let (kind, small) = photo_answer("GET", "/photos/beach-0_small.png", "").unwrap();
        let decoded = assets::image::decode_png(&small).unwrap();
        assert_eq!((kind, decoded.width), ("image/png", SMALL_SIZE));
        let (_, batch) = photo_answer("POST", PHOTO_DATA, r#"["sunset-1","hidden-2"]"#).unwrap();
        let batch = String::from_utf8(batch).unwrap();
        assert!(batch.contains("sunset-1.png") && batch.contains("REJECTED"), "{batch}");
        assert!(photo_answer("GET", "/photodata/hidden-2", "").is_none());
    }
}
