use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::http::Found;
use crate::protocol::ProtocolFile;

pub const VERSIONS: &str = "versions.json";
pub const OVERRIDES: &str = "overrides.json";

pub fn format_json<T: Serialize>(value: &T) -> Result<String, Error> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    value.serialize(&mut serializer)?;
    bytes.push(b'\n');
    String::from_utf8(bytes).map_err(|_| Error::msg("JSON output is not UTF-8"))
}

pub fn write_if_changed(path: &Path, text: &str) -> Result<bool, Error> {
    match fs::read_to_string(path) {
        Ok(existing) if existing == text => return Ok(false),
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)?;
    Ok(true)
}

pub fn write_json_if_changed<T: Serialize>(path: &Path, value: &T) -> Result<bool, Error> {
    write_if_changed(path, &format_json(value)?)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, Error> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn read_protocols(dir: &Path) -> Result<BTreeMap<String, ProtocolFile>, Error> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.into()),
    };
    let mut protocols = BTreeMap::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(major) = name.strip_suffix(".json") else {
            continue;
        };
        if major.is_empty() || !major.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let data: ProtocolFile = serde_json::from_str(&fs::read_to_string(&path)?)?;
        data.validate().map_err(|error| Error::msg(format!("{}: {error}", path.display())))?;
        if data.release.major.to_string() != major {
            return Err(Error::msg(format!("{}: release does not match file name", path.display())));
        }
        protocols.insert(major.to_string(), data);
    }
    Ok(protocols)
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Versions {
    #[serde(default)]
    pub hotels: BTreeMap<String, String>,
    #[serde(default)]
    pub releases: BTreeMap<String, String>,
    #[serde(default)]
    pub protocols: Vec<String>,
}

fn numeric(major: &str) -> u64 {
    major.parse::<u64>().unwrap_or(u64::MAX)
}

pub fn versions_data(hotels: &BTreeMap<String, Found>, hotel_order: &[String], protocols: &BTreeMap<String, ProtocolFile>) -> Versions {
    let mut hotel_map = BTreeMap::new();
    for hotel in hotel_order {
        if let Some(found) = hotels.get(hotel) {
            hotel_map.insert(hotel.clone(), found.major.clone());
        }
    }
    let mut majors: Vec<&String> = protocols.keys().collect();
    majors.sort_by_key(|major| numeric(major));
    let mut releases = BTreeMap::new();
    for major in &majors {
        let key = (**major).as_str();
        releases.insert(key.to_string(), protocols[key].release.build.clone());
    }
    Versions { hotels: hotel_map, releases, protocols: majors.iter().map(|major| (**major).clone()).collect() }
}
