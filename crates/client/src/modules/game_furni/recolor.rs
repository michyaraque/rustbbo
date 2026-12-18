use proto::messages::{RecolorUpdate, StuffData, StuffValues};

fn set(map: &mut Vec<(String, String)>, key: &str, value: i16) {
    let value = value.to_string();
    match map.iter_mut().find(|(k, _)| k == key) {
        Some((_, v)) => *v = value,
        None => map.push((key.into(), value)),
    }
}

pub fn recolored(data: &StuffData, update: &RecolorUpdate) -> StuffData {
    let mut map = match &data.values {
        StuffValues::Map(map) => map.clone(),
        _ => Vec::new(),
    };
    set(&mut map, "r", update.red);
    set(&mut map, "g", update.green);
    set(&mut map, "b", update.blue);
    StuffData { values: StuffValues::Map(map), ..data.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(red: i16, green: i16, blue: i16) -> RecolorUpdate {
        RecolorUpdate { furni_ids: vec![1], red, green, blue }
    }

    #[test]
    fn channels_replace_their_keys_and_keep_the_rest_of_the_map() {
        let data = StuffData {
            state: "2".into(),
            unique_serial: Some((3, 50)),
            values: StuffValues::Map(vec![("state".into(), "2".into()), ("g".into(), "9".into())]),
            ..StuffData::default()
        };
        let out = recolored(&data, &update(10, 20, 30));
        assert_eq!((out.state.as_str(), out.unique_serial), ("2", Some((3, 50))));
        let pairs = |v: &[(&str, &str)]| v.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
        assert_eq!(out.values, StuffValues::Map(pairs(&[("state", "2"), ("g", "20"), ("r", "10"), ("b", "30")])));
    }

    #[test]
    fn data_that_is_not_a_map_starts_an_empty_one() {
        let data = StuffData { state: "1".into(), ..StuffData::default() };
        let out = recolored(&data, &update(-1, 0, 255));
        assert_eq!((out.state.as_str(), out.values.get("r"), out.values.get("b")), ("1", Some("-1"), Some("255")));
    }
}
