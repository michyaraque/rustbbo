use serde_json::Value;

use super::num;

#[derive(Debug, Clone, PartialEq)]
pub struct Planet {
    pub parent: Option<usize>,
    pub radius: f64,
    pub arc_speed: f64,
    pub arc_offset: f64,
    pub height: f64,
}

pub(super) fn planets(logic: Option<&Value>) -> Vec<Planet> {
    let listed = logic.and_then(|l| l.get("planetSystems")).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let text = |planet: &Value, key: &str| planet.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    let names: Vec<String> = listed.iter().map(|planet| text(planet, "name")).collect();
    listed
        .iter()
        .enumerate()
        .map(|(index, planet)| {
            let parent = text(planet, "parent");
            let number = |key: &str| num(planet.get(key)).unwrap_or(0.0);
            Planet {
                parent: names[..index].iter().position(|name| *name == parent),
                radius: number("radius"),
                arc_speed: number("arcSpeed"),
                arc_offset: number("arcOffset"),
                height: number("height"),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planets_circle_the_parent_listed_before_them() {
        let logic = serde_json::json!({"planetSystems": [
            {"id": 0, "name": "sun", "radius": 0, "height": 3},
            {"id": 1, "name": "earth", "parent": "sun", "radius": 0.5, "arcSpeed": 45, "height": 0},
            {"id": 2, "name": "moon", "parent": "earth", "radius": 0.25, "arcSpeed": 180, "arcOffset": 90},
            {"id": 3, "name": "comet", "parent": "nowhere"}
        ]});
        let planets = planets(Some(&logic));
        assert_eq!(planets.iter().map(|p| p.parent).collect::<Vec<_>>(), [None, Some(0), Some(1), None]);
        assert_eq!((planets[2].arc_speed, planets[2].arc_offset, planets[2].height), (180.0, 90.0, 0.0));
        assert!(super::planets(None).is_empty());
    }
}
