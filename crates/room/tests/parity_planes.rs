use glam::DVec3;
use room::heightmap::FloorMap;
use room::planes::PlaneKind;
use serde_json::Value;

fn vec3(v: &Value) -> DVec3 {
    let a = v.as_array().expect("vector");
    DVec3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}

fn kind_code(kind: PlaneKind) -> i64 {
    match kind {
        PlaneKind::Floor => 1,
        PlaneKind::Wall => 2,
        PlaneKind::Landscape => 3,
    }
}

fn close(a: DVec3, b: DVec3) -> bool {
    (a - b).abs().max_element() < 1e-9
}

#[test]
fn planes_match_the_legacy_parser() {
    let golden: Value = serde_json::from_str(include_str!("golden/planes.json")).unwrap();
    let mut failures = Vec::new();
    for (name, case) in golden.as_object().unwrap() {
        let map = case["map"].as_str().unwrap();
        let fixed = case["fixed"].as_i64().unwrap() as i32;
        let planes = FloorMap::parse(map, false, fixed).planes(1.0, 1.0).planes;
        let expected = case["planes"].as_array().unwrap();
        if planes.len() != expected.len() {
            failures.push(format!("{name}: {} planes, legacy has {}", planes.len(), expected.len()));
            continue;
        }
        for (i, (p, e)) in planes.iter().zip(expected).enumerate() {
            let secondary: Vec<DVec3> = e["secondary"].as_array().unwrap().iter().map(vec3).collect();
            let same = kind_code(p.kind) == e["kind"].as_i64().unwrap()
                && close(p.loc, vec3(&e["loc"]))
                && close(p.left, vec3(&e["left"]))
                && close(p.right, vec3(&e["right"]))
                && p.secondary.len() == secondary.len()
                && p.secondary.iter().zip(&secondary).all(|(a, b)| close(*a, *b));
            if !same {
                failures.push(format!(
                    "{name} plane {i}: rust {:?} {:?} {:?} {:?} {:?}, legacy {}",
                    p.kind, p.loc, p.left, p.right, p.secondary, e
                ));
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
