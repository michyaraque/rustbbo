use std::sync::Arc;

use glam::DVec3;
use room::materials::{Piece, PlaneTexture, RoomAssets, RoomMaterials};
use room::planes::PlaneKind;
use serde_json::Value;

const SOLID: u32 = 0xFF_FF_FF_FF;
const HASH_START: u32 = 0x81_1C_9D_C5;
const HASH_FACTOR: u32 = 0x01_00_01_93;

fn integer(value: &Value) -> i32 {
    value.as_i64().unwrap() as i32
}

struct Sheet(Vec<(String, (i32, i32))>);

impl Sheet {
    fn size(&self, name: &str) -> Option<(i32, i32)> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, size)| *size)
    }

    fn code(&self, piece: &Piece, x: i32, y: i32) -> u32 {
        let Some(texture) = &piece.texture else { return SOLID };
        let index = self.0.iter().position(|(name, _)| **name == *texture.source).unwrap() as u32;
        let (width, height) = texture.size;
        let (mut x, y) = ((piece.from.0 + x).rem_euclid(width), (piece.from.1 + y).rem_euclid(height));
        if texture.flip {
            x = width - 1 - x;
        }
        let holed = texture.source.ends_with("item") && (x + y) % 3 == 0;
        if holed { 0 } else { ((index + 1) << 16) | ((y as u32) << 8) | x as u32 }
    }
}

fn row_hashes(sheet: &Sheet, pieces: &[Piece], (width, height): (i32, i32)) -> Vec<u32> {
    let mut pixels = vec![(0u32, 0u32); (width * height) as usize];
    for piece in pieces {
        for y in 0..piece.area.height {
            for x in 0..piece.area.width {
                let code = sheet.code(piece, x, y);
                if code != 0 {
                    pixels[((piece.area.y + y) * width + piece.area.x + x) as usize] = (code, piece.color);
                }
            }
        }
    }
    let hash = |row: &[(u32, u32)]| {
        row.iter().flat_map(|&(code, tint)| [code, tint]).fold(HASH_START, |hash, value| (hash ^ value).wrapping_mul(HASH_FACTOR))
    };
    pixels.chunks(width as usize).map(hash).collect()
}

#[test]
fn landscapes_are_rasterized_like_the_legacy_classes() {
    let golden: Value = serde_json::from_str(include_str!("golden/materials.json")).unwrap();
    let materials = RoomMaterials::parse(golden["xml"].as_str().unwrap()).unwrap();
    let assets = RoomAssets::parse(golden["assets"].as_str().unwrap()).unwrap();
    let sized = |entry: &Value| (entry[0].as_str().unwrap().to_string(), (integer(&entry[1][0]), integer(&entry[1][1])));
    let sheet = Sheet(golden["sizes"].as_array().unwrap().iter().map(sized).collect());
    let mut failures = Vec::new();
    for case in golden["cases"].as_array().unwrap() {
        let size = (integer(&case["width"]), integer(&case["height"]));
        let plane = PlaneTexture {
            kind: PlaneKind::Landscape,
            type_id: case["id"].as_str().unwrap(),
            scale: 64,
            normal: DVec3::new(case["x"].as_f64().unwrap(), -0.35, -0.61),
            size,
            offset: (integer(&case["offset"]), 0),
            seed: integer(&case["seed"]),
            textured: true,
        };
        let pieces = materials.pieces(plane, &assets, |name: &Arc<str>| sheet.size(name)).unwrap();
        let expected: Vec<u32> = case["rows"].as_array().unwrap().iter().map(|row| row.as_u64().unwrap() as u32).collect();
        let rows = row_hashes(&sheet, &pieces, size);
        let wrong = rows.iter().zip(&expected).filter(|(a, b)| a != b).count();
        if rows.len() != expected.len() || wrong > 0 {
            failures.push(format!("{} {size:?}: {wrong} of {} rows differ", case["id"], expected.len()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
