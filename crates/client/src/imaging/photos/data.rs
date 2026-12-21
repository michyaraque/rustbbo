use assets::gamedata::Variables;
use serde_json::{Map, Value};

const IMAGE_URL_BASE: &str = "stories.image_url_base";
const EXTRA_DATA_URL: &str = "extra_data_service_url";
const BATCHES: &str = "extra_data_batches_enabled";
const DISABLED: &str = "disabled";
const POSTER_CLASS: &str = "external_image_wallitem_poster";
const SMALL_POSTER_CLASS: &str = "external_image_wallitem_poster_small";
const SELFIE_CLASS: &str = "external_image_wallitem";
const SELFIE_FOLDER: &str = "postcards/selfie/";
const PNG: &str = ".png";
const SMALL_PNG: &str = "_small.png";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoKind {
    Poster,
    Selfie,
    Legacy,
}

impl PhotoKind {
    pub fn of(class: &str) -> Self {
        match class {
            POSTER_CLASS | SMALL_POSTER_CLASS => Self::Poster,
            SELFIE_CLASS => Self::Selfie,
            _ => Self::Legacy,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PhotoSource {
    pub image_base: Option<String>,
    pub extra_data: String,
    pub batches: bool,
}

impl PhotoSource {
    pub fn configured(variables: &Variables) -> Self {
        let base = variables.get(IMAGE_URL_BASE).unwrap_or_default();
        Self {
            image_base: (base != DISABLED).then_some(base),
            extra_data: variables.get(EXTRA_DATA_URL).unwrap_or_default(),
            batches: variables.get(BATCHES).as_deref() == Some("true"),
        }
    }

    pub fn image_url(&self, photo: &PhotoData, kind: PhotoKind) -> Option<String> {
        let base = self.image_base.as_deref()?;
        let name = photo.text("w", Some("url"));
        if name.starts_with("http") {
            return Some(name);
        }
        let folder = if kind == PhotoKind::Poster { "" } else { SELFIE_FOLDER };
        let extension = if name.ends_with(PNG) { "" } else { PNG };
        Some(format!("{base}{folder}{name}{extension}"))
    }

    pub fn thumbnail_url(&self, name: &str, class: &str) -> Option<String> {
        let base = self.image_base.as_deref().filter(|_| !name.is_empty())?;
        let folder = if class.contains(POSTER_CLASS) { "" } else { SELFIE_FOLDER };
        let url = if name.starts_with("http") { name.to_string() } else { format!("{base}{folder}{name}") };
        let small = url.replacen(PNG, SMALL_PNG, 1);
        Some(if small.contains(PNG) { small } else { small + SMALL_PNG })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhotoData(Map<String, Value>);

impl PhotoData {
    pub fn parse(json: &str) -> Option<Self> {
        match serde_json::from_str(json).ok()? {
            Value::Object(fields) => Some(Self(fields)),
            _ => None,
        }
    }

    fn field(&self, key: &str) -> String {
        match self.0.get(key) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Bool(flag)) => flag.to_string(),
            _ => String::new(),
        }
    }

    pub fn text(&self, key: &str, fallback: Option<&str>) -> String {
        let value = self.field(key);
        if value.is_empty() { fallback.map(|key| self.field(key)).unwrap_or_default() } else { value }
    }

    pub fn external_id(&self) -> Option<&str> {
        self.0.get("id")?.as_str().filter(|id| !id.is_empty())
    }

    pub fn image_name(&self) -> Option<&str> {
        ["w", "url"].iter().filter_map(|key| self.0.get(*key)?.as_str()).find(|name| !name.is_empty())
    }

    pub fn creator_name(&self) -> String {
        self.text("n", Some("creator_name"))
    }

    pub fn creator_id(&self) -> i32 {
        self.text("s", Some("creator_id")).parse().unwrap_or_default()
    }

    pub fn taken_ms(&self) -> Option<i64> {
        self.text("t", Some("time")).parse::<f64>().ok().map(|time| time as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> PhotoSource {
        PhotoSource { image_base: Some("https://photos.example/".into()), extra_data: String::new(), batches: true }
    }

    #[test]
    fn image_urls_follow_the_furni_kind() {
        let photo = PhotoData::parse(r#"{"w":"photos/a1","n":"Demo","s":7,"t":1700000000000}"#).unwrap();
        assert_eq!(source().image_url(&photo, PhotoKind::Poster).unwrap(), "https://photos.example/photos/a1.png");
        assert_eq!(source().image_url(&photo, PhotoKind::Selfie).unwrap(), "https://photos.example/postcards/selfie/photos/a1.png");
        assert_eq!((photo.creator_name().as_str(), photo.creator_id(), photo.taken_ms()), ("Demo", 7, Some(1_700_000_000_000)));
        let direct = PhotoData::parse(r#"{"w":"","url":"https://elsewhere.example/b.png"}"#).unwrap();
        assert_eq!(source().image_url(&direct, PhotoKind::Poster).unwrap(), "https://elsewhere.example/b.png");
    }

    #[test]
    fn thumbnails_use_the_small_picture() {
        let small = |name: &str, class: &str| source().thumbnail_url(name, class);
        assert_eq!(small("a1", POSTER_CLASS).unwrap(), "https://photos.example/a1_small.png");
        assert_eq!(small("a1.png", SMALL_POSTER_CLASS).unwrap(), "https://photos.example/a1_small.png");
        assert_eq!(small("a1.png", SELFIE_CLASS).unwrap(), "https://photos.example/postcards/selfie/a1_small.png");
        assert_eq!(small("", POSTER_CLASS), None);
        assert_eq!(PhotoSource { image_base: None, ..source() }.thumbnail_url("a1", POSTER_CLASS), None);
    }

    #[test]
    fn only_text_ids_ask_the_photo_service() {
        assert_eq!(PhotoData::parse(r#"{"id":"abc"}"#).unwrap().external_id(), Some("abc"));
        assert_eq!(PhotoData::parse(r#"{"id":4}"#).unwrap().external_id(), None);
        assert_eq!(PhotoData::parse("[]"), None);
    }
}
