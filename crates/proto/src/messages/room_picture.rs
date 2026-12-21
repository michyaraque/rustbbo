use std::io::{self, Read, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde::Serialize;

use super::Outgoing;
use crate::wire::Writer;

const SMALLEST_PLAIN: f64 = 1e-6;
const LARGEST_PLAIN: f64 = 1e21;
const TICK_MS: i64 = 100;
const STATUS_CYCLE: i64 = 23;
const SEED_FACTOR: i64 = 17;
const SEED_MODULUS: i64 = 1493;
const CHECKSUM_REST: i64 = 13;
const CHECKSUM_SEED: i64 = 29;
const FLETCHER_MODULUS: i64 = 255;
const FLETCHER_RESULT: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PicturePoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PictureMask {
    pub name: String,
    pub location: PicturePoint,
    pub flip_h: bool,
    pub flip_v: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PictureColumn {
    pub asset_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PicturePlane {
    pub z: f64,
    pub corner_points: [PicturePoint; 4],
    pub color: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<PictureMask>,
    pub bottom_aligned: bool,
    pub tex_cols: Vec<PictureColumn>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PictureSprite {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub z: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette_source_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flip_h: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skew: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend_mode: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posture: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PictureFilter {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<i32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PictureZoom {
    #[default]
    Normal,
    Double,
}

struct ScriptNumbers;

impl serde_json::ser::Formatter for ScriptNumbers {
    fn write_f64<W: ?Sized + Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        let magnitude = value.abs();
        if value == 0.0 {
            writer.write_all(b"0")
        } else if (SMALLEST_PLAIN..LARGEST_PLAIN).contains(&magnitude) {
            write!(writer, "{value}")
        } else {
            write!(writer, "{value:e}")
        }
    }
}

fn json(value: &impl Serialize) -> serde_json::Result<String> {
    let mut out = Vec::new();
    value.serialize(&mut serde_json::Serializer::with_formatter(&mut out, ScriptNumbers))?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn fletcher(text: &str, seed: i64, room_id: i32) -> i64 {
    let (low, high) = text.encode_utf16().fold((seed, i64::from(room_id)), |(low, high), unit| {
        let low = (low + i64::from(unit & 0xFF)) % FLETCHER_MODULUS;
        (low, (high + low) % FLETCHER_MODULUS)
    });
    (low + high) % FLETCHER_RESULT
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomPicture {
    planes: String,
    sprites: String,
    filters: String,
    zoom: PictureZoom,
    room_id: i32,
    security_level: i32,
    timestamp_ms: i64,
}

impl RoomPicture {
    pub fn new(
        planes: &[PicturePlane],
        sprites: &[PictureSprite],
        room_id: i32,
        security_level: i32,
        timestamp_ms: i64,
    ) -> serde_json::Result<Self> {
        Ok(Self {
            planes: json(&planes)?,
            sprites: json(&sprites)?,
            filters: "[]".into(),
            zoom: PictureZoom::Normal,
            room_id,
            security_level,
            timestamp_ms,
        })
    }

    fn text(&self) -> String {
        let mut text = format!(
            "{{ \"planes\" : {},\"sprites\" : {},\"modifiers\" : {{}},\"filters\" : {},\"roomid\" : {}",
            self.planes, self.sprites, self.filters, self.room_id
        );
        if self.zoom == PictureZoom::Double {
            text.push_str(",\"zoom\" : 2");
        }
        let rest = self.timestamp_ms % TICK_MS;
        let start = self.timestamp_ms - rest;
        let ticks = start / TICK_MS;
        text.push_str(&format!(",\"status\" : {}", ticks % STATUS_CYCLE + i64::from(self.security_level)));
        let length = text.encode_utf16().count() as i64;
        let seed = (length + ticks * SEED_FACTOR) % SEED_MODULUS;
        let stamp = start + fletcher(&text, seed, self.room_id);
        let checksum = (rest + CHECKSUM_REST) * (seed + CHECKSUM_SEED);
        text.push_str(&format!(",\"timestamp\" : {stamp},\"checksum\" : {checksum} }}"));
        text
    }

    fn compressed(&self) -> io::Result<Vec<u8>> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(self.text().as_bytes())?;
        encoder.finish()
    }

    pub fn thumbnail(&self) -> io::Result<RenderRoomThumbnail> {
        self.compressed().map(RenderRoomThumbnail)
    }

    pub fn photo(&self, filters: &[PictureFilter], zoom: PictureZoom) -> io::Result<RenderRoom> {
        let photo = Self { filters: json(&filters)?, zoom, timestamp_ms: self.timestamp_ms - self.timestamp_ms % TICK_MS, ..self.clone() };
        photo.compressed().map(RenderRoom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderRoom(Vec<u8>);

impl Outgoing for RenderRoom {
    const NAME: &'static str = "RenderRoom";
    fn write(&self, w: &mut Writer) {
        w.blob(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderRoomThumbnail(Vec<u8>);

impl Outgoing for RenderRoomThumbnail {
    const NAME: &'static str = "RenderRoomThumbnail";
    fn write(&self, w: &mut Writer) {
        w.blob(&self.0);
    }
}

pub fn inflate_picture(data: &[u8]) -> io::Result<String> {
    let mut text = String::new();
    ZlibDecoder::new(data).read_to_string(&mut text)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: i64 = 1_767_225_612_345;
    const FIRST: &str = concat!(
        r#"{ "planes" : [{"z":1234.5678,"cornerPoints":[{"x":320,"y":0},{"x":0,"y":0},{"x":320,"y":320},{"x":0,"y":320}],"#,
        r#""color":0,"bottomAligned":false,"texCols":[]},{"z":1000.1,"cornerPoints":[{"x":1,"y":2},{"x":3,"y":4},{"x":5,""#,
        r#"y":6},{"x":7,"y":8}],"color":10066329,"masks":[{"name":"door_64","location":{"x":4,"y":10},"flipH":false,"flip"#,
        r#"V":false}],"bottomAligned":false,"texCols":[{"assetNames":["wall_a",""]}]}],"sprites" : [{"name":"chair_64_a_2"#,
        r#"_0","x":10,"y":-4,"z":3.7e-11,"color":16777215},{"name":"h_std_hd_1_2_0","x":1,"y":2,"z":-0.0001,"alpha":50,"f"#,
        r#"lipH":true,"blendMode":"add"}],"modifiers" : {},"filters" : [],"roomid" : 42,"status" : 20,"timestamp" : 17672"#,
        r#"25612314,"checksum" : 4988 }"#,
    );
    const EDITED: &str = concat!(
        r#"{ "planes" : [{"z":1234.5678,"cornerPoints":[{"x":320,"y":0},{"x":0,"y":0},{"x":320,"y":320},{"x":0,"y":320}],"#,
        r#""color":0,"bottomAligned":false,"texCols":[]},{"z":1000.1,"cornerPoints":[{"x":1,"y":2},{"x":3,"y":4},{"x":5,""#,
        r#"y":6},{"x":7,"y":8}],"color":10066329,"masks":[{"name":"door_64","location":{"x":4,"y":10},"flipH":false,"flip"#,
        r#"V":false}],"bottomAligned":false,"texCols":[{"assetNames":["wall_a",""]}]}],"sprites" : [{"name":"chair_64_a_2"#,
        r#"_0","x":10,"y":-4,"z":3.7e-11,"color":16777215},{"name":"h_std_hd_1_2_0","x":1,"y":2,"z":-0.0001,"alpha":50,"f"#,
        r#"lipH":true,"blendMode":"add"}],"modifiers" : {},"filters" : [{"name":"dark_sepia","alpha":127},{"name":"frame_"#,
        r#"gold"}],"roomid" : 42,"zoom" : 2,"status" : 20,"timestamp" : 1767225612335,"checksum" : 1976 }"#,
    );

    fn picture() -> RoomPicture {
        let corner = |x, y| PicturePoint { x, y };
        let background = PicturePlane {
            z: 1234.5678,
            corner_points: [corner(320, 0), corner(0, 0), corner(320, 320), corner(0, 320)],
            color: 0,
            masks: Vec::new(),
            bottom_aligned: false,
            tex_cols: Vec::new(),
        };
        let wall = PicturePlane {
            z: 1000.1,
            corner_points: [corner(1, 2), corner(3, 4), corner(5, 6), corner(7, 8)],
            color: 0x99_99_99,
            masks: vec![PictureMask { name: "door_64".into(), location: corner(4, 10), flip_h: false, flip_v: false }],
            bottom_aligned: false,
            tex_cols: vec![PictureColumn { asset_names: vec!["wall_a".into(), String::new()] }],
        };
        let chair =
            PictureSprite { name: "chair_64_a_2_0".into(), x: 10, y: -4, z: 3.7e-11, color: Some(0xFF_FF_FF), ..Default::default() };
        let head = PictureSprite {
            name: "h_std_hd_1_2_0".into(),
            x: 1,
            y: 2,
            z: -0.0001,
            alpha: Some(50),
            flip_h: Some(true),
            blend_mode: Some("add"),
            ..Default::default()
        };
        RoomPicture::new(&[background, wall], &[chair, head], 42, 0, TIME).unwrap()
    }

    #[test]
    fn the_thumbnail_text_matches_the_reference_encoder() {
        let thumbnail = picture().thumbnail().unwrap();
        assert_eq!(inflate_picture(&thumbnail.0).unwrap(), FIRST);
    }

    #[test]
    fn effects_and_zoom_are_added_with_a_whole_timestamp() {
        let filters =
            [PictureFilter { name: "dark_sepia".into(), alpha: Some(127) }, PictureFilter { name: "frame_gold".into(), alpha: None }];
        let photo = picture().photo(&filters, PictureZoom::Double).unwrap();
        assert_eq!(inflate_picture(&photo.0).unwrap(), EDITED);
    }

    #[test]
    fn pictures_are_sent_as_a_sized_block() {
        let photo = picture().photo(&[], PictureZoom::Normal).unwrap();
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        photo.write(&mut w);
        w.finish();
        assert_eq!(out[6..10], (photo.0.len() as i32).to_be_bytes());
        assert_eq!(out[10..], photo.0);
    }
}
