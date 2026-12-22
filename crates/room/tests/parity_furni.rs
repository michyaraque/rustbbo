use assets::library::Library;
use proto::messages::StuffValues;
use room::furni::{FurniState, FurniVisualization, Layer, Spark, Strip};
use serde_json::Value;

const STEP_MS: f64 = 41.0;
const SCALE: i32 = 64;
const DEPTH_ERROR: f64 = 1e-6;
const CANVAS: &str = "canvas";
const CANVAS_LAYER: &str = "_d_";
const BADGE: &str = "badge_TEST";

fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or_default()
}

fn library(furni: &Value) -> Library {
    Library::from_parts("test", furni.to_string().as_bytes(), None).unwrap()
}

fn name_of(library: &Library, layer: &Layer) -> String {
    if layer.external {
        return CANVAS.into();
    }
    library.assets.iter().find(|(_, frame)| **frame == layer.frame).map(|(name, _)| name.to_string()).unwrap_or_default()
}

fn difference(library: &Library, layers: &[Layer], expected: &[Value]) -> Option<String> {
    if layers.len() != expected.len() {
        let names: Vec<String> = layers.iter().map(|layer| name_of(library, layer)).collect();
        return Some(format!("rust draws {names:?}, legacy {expected:?}"));
    }
    layers.iter().zip(expected).find_map(|(layer, sprite)| {
        let name = name_of(library, layer);
        let wanted = sprite[0].as_str().unwrap();
        let named = name == wanted || (name == CANVAS && wanted == BADGE);
        let same = named
            && i64::from(layer.x) == number(&sprite[1])
            && i64::from(layer.y) == number(&sprite[2])
            && (layer.relative_depth - sprite[3].as_f64().unwrap()).abs() < DEPTH_ERROR
            && i64::from(layer.alpha) == number(&sprite[4])
            && i64::from(layer.color) == number(&sprite[5]);
        (!same).then(|| format!("rust {name} {:?}, legacy {sprite}", (layer.x, layer.y, layer.relative_depth, layer.alpha, layer.color)))
    })
}

fn sparks(library: &Library, visual: &FurniVisualization) -> Vec<(String, i32, i32, u8)> {
    let canvas = visual.canvas().expect("a painted canvas");
    let named = |spark: &Spark| {
        let frame = spark.frame.expect("a spark with a frame");
        library.assets.iter().find(|(_, f)| **f == frame).map(|(name, _)| name.to_string()).unwrap_or_default()
    };
    canvas.sparks.iter().map(|spark| (named(spark), spark.x, spark.y, spark.alpha)).collect()
}

fn legacy_sparks(drawn: &Value) -> Vec<(String, i32, i32, u8)> {
    let named = drawn.as_array().unwrap().iter().filter_map(|op| Some((op["name"].as_str()?, op)));
    named
        .map(|(name, op)| {
            let alpha = (op["alpha"].as_f64().unwrap() * 255.0).round() as u8;
            (name.to_string(), number(&op["x"]) as i32, number(&op["y"]) as i32, alpha)
        })
        .collect()
}

fn check(case: &Value) -> Result<(), String> {
    let library = library(&case["furni"]);
    let kind = case["furni"]["name"].as_str().unwrap();
    let look = FurniState::new(number(&case["direction"]) as i32, 0, 0);
    let mut visual = FurniVisualization::new(look, number(&case["seed"]) as u64);
    visual.set_composed(true);
    visual.set_altitude(case["height"].as_f64().unwrap());
    let canvases = case["canvases"].as_array().unwrap();
    let (mut tick, mut ignited) = (0, false);
    for step in case["steps"].as_array().unwrap() {
        if let Some(state) = step["state"].as_i64() {
            let values = step["values"].as_array().map_or(StuffValues::Legacy, |values| {
                StuffValues::Strings(values.iter().map(|value| value.as_str().unwrap().to_string()).collect())
            });
            visual.receive(state as i32, values);
        }
        if let Some(size) = step["badge"].as_array() {
            visual.set_guild_badge_image(Some((number(&size[0]) as u32, number(&size[1]) as u32)));
        }
        for _ in 0..number(&step["ticks"]) {
            visual.update(kind, &library, SCALE, f64::from(tick) * STEP_MS);
            let mut layers = visual.layers().to_vec();
            let expected = case["frames"][tick as usize].as_array().unwrap();
            let shown = |layers: &[Layer]| layers.iter().any(|layer| layer.external);
            let mut expected = expected.clone();
            if visual.shore().is_some() && tick == 0 {
                layers.retain(|layer| !layer.external);
            }
            let painted = canvases.iter().find(|canvas| number(&canvas[0]) == i64::from(tick));
            if let Some(canvas) = painted {
                let legacy = legacy_sparks(&canvas[3]);
                ignited |= !legacy.is_empty();
                if ignited && shown(&layers) {
                    let sparks = sparks(&library, &visual);
                    if sparks != legacy {
                        let first = sparks.iter().zip(&legacy).position(|(a, b)| a != b);
                        let at = first.unwrap_or(sparks.len().min(legacy.len()));
                        let (count, expected) = (sparks.len(), legacy.len());
                        return Err(format!(
                            "tick {tick}: {count} sparks, legacy {expected}, {at}: {:?} {:?}",
                            sparks.get(at),
                            legacy.get(at)
                        ));
                    }
                } else if !legacy.is_empty() {
                    return Err(format!("tick {tick}: no canvas for {} sparks", legacy.len()));
                }
            }
            if !canvases.is_empty() {
                layers.retain(|layer| !layer.external && !name_of(&library, layer).contains(CANVAS_LAYER));
                expected.retain(|sprite| sprite[0] != CANVAS && !sprite[0].as_str().unwrap().contains(CANVAS_LAYER));
            }
            if let Some(difference) = difference(&library, &layers, &expected) {
                return Err(format!("tick {tick}: {difference}"));
            }
            tick += 1;
        }
    }
    let Some(runs) = case["shore"].as_array() else { return Ok(()) };
    let mut strips: Vec<[i64; 3]> = visual.shore().map_or(Vec::new(), |shore| {
        let rows = |strip: Strip| (strip.y..strip.y + strip.height).map(move |y| [y, strip.x, strip.width].map(i64::from));
        shore.strips.iter().copied().flat_map(rows).collect()
    });
    strips.sort_unstable();
    let runs: Vec<[i64; 3]> = runs.iter().map(|run| [0, 1, 2].map(|i| number(&run[i]))).collect();
    if strips == runs { Ok(()) } else { Err(format!("shore {strips:?}, legacy {runs:?}")) }
}

#[test]
fn special_furni_draw_what_the_legacy_classes_draw() {
    let golden: Value = serde_json::from_str(include_str!("golden/furni.json")).unwrap();
    let failures: Vec<String> = golden
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|case| check(case).err().map(|error| format!("{}: {}", case["name"], error.chars().take(900).collect::<String>())))
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
