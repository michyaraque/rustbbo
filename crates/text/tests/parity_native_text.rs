use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;

use serde_json::Value;
use text::{Align, Antialias, Font, Options, Quality};

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference/html5/src/assets/window-manager-com")
}

fn golden() -> Vec<Value> {
    let packed = include_bytes!("golden/text.json.gz");
    let mut json = String::new();
    flate2::read::GzDecoder::new(&packed[..]).read_to_string(&mut json).unwrap();
    serde_json::from_str(&json).unwrap()
}

fn decode(text: &str) -> Vec<u8> {
    let sextet = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    } as u32;
    let digits = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::new();
    for chunk in digits.chunks(4) {
        let word = chunk.iter().enumerate().fold(0u32, |w, (i, &c)| w | sextet(c) << (18 - 6 * i));
        out.extend_from_slice(&word.to_be_bytes()[1..chunk.len()]);
    }
    out
}

fn options(case: &Value) -> Options {
    let antialias = match case["antiAliasType"].as_str().unwrap() {
        "normal" => Antialias::Normal,
        _ => Antialias::Advanced { sharpness: case["sharpness"].as_f64().unwrap(), thickness: case["thickness"].as_f64().unwrap() },
    };
    Options {
        color: case["color"].as_u64().unwrap() as u32,
        align: match case["textAlign"].as_str().unwrap() {
            "center" => Align::Center,
            "right" => Align::Right,
            _ => Align::Left,
        },
        quality: if case["stageQuality"] == "low" { Quality::Low } else { Quality::High },
        underline: case["underline"].as_bool().unwrap(),
        ..Options::new(case["size"].as_u64().unwrap() as u32, antialias)
    }
}

#[test]
fn native_text_matches_the_legacy_renderer() {
    let dir = fonts_dir();
    if !dir.exists() {
        eprintln!("reference fonts missing, skipping native text parity");
        return;
    }
    let mut fonts: HashMap<String, Font> = HashMap::new();
    let mut failures = Vec::new();
    let cases = golden();
    for case in &cases {
        let asset = case["asset"].as_str().unwrap();
        let font = fonts
            .entry(asset.to_string())
            .or_insert_with(|| Font::parse(&std::fs::read(dir.join(format!("{asset}_air51.bin"))).unwrap()).unwrap());
        let text = case["text"].as_str().unwrap();
        let label = format!("{asset} {} {:?} {}", case["size"], text, case["antiAliasType"]);
        let options = options(case);
        let bitmap = match text::render(font, text, &options) {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{label}: {e}"));
                continue;
            }
        };
        let expected = decode(case["pixels"].as_str().unwrap());
        let metrics = text::field_metrics(font, &options);
        let shape = (bitmap.width as u64, bitmap.height as u64, bitmap.baseline(), bitmap.layout.text_width, bitmap.layout.field_width);
        let wanted = (
            case["width"].as_u64().unwrap(),
            case["height"].as_u64().unwrap(),
            case["baseline"].as_f64().unwrap(),
            case["textWidth"].as_f64().unwrap(),
            case["fieldWidth"].as_f64().unwrap(),
        );
        if shape != wanted || metrics.ascent != case["ascent"].as_f64().unwrap() {
            failures.push(format!("{label}: shape {shape:?}, legacy {wanted:?}"));
            continue;
        }
        let differing = bitmap.pixels.iter().zip(&expected).filter(|(a, b)| a != b).count();
        if differing != 0 {
            failures.push(format!("{label}: {differing} of {} bytes differ", expected.len()));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}
