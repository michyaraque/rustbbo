use std::sync::Arc;

use ahash::AHashMap;
use quick_xml::events::Event;

use super::{attr, int};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomAsset {
    pub source: Arc<str>,
    pub flip: bool,
    pub registration: (i32, i32),
}

impl RoomAsset {
    pub fn plain(name: &Arc<str>) -> Self {
        Self { source: name.clone(), flip: false, registration: (0, 0) }
    }

    pub fn offset(&self, (width, _): (i32, i32)) -> (i32, i32) {
        let (x, y) = self.registration;
        (if self.flip { x - width } else { -x }, -y)
    }
}

#[derive(Debug, Default)]
pub struct RoomAssets(AHashMap<Box<str>, RoomAsset>);

impl RoomAssets {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut assets = AHashMap::new();
        loop {
            match reader.read_event()? {
                Event::Eof => break,
                Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "asset" => {
                    let Some(name) = attr(&e, "name") else { continue };
                    let number = |key: &str| attr(&e, key).and_then(|value| int(&value)).unwrap_or(0) as i32;
                    let source = attr(&e, "source").filter(|source| !source.is_empty());
                    let flip = source.is_some() && number("flipH") == 1;
                    let source = source.unwrap_or_else(|| name.clone()).into();
                    assets.insert(name.into(), RoomAsset { source, flip, registration: (number("x"), number("y")) });
                }
                _ => {}
            }
        }
        Ok(Self(assets))
    }

    pub fn get(&self, name: &str) -> Option<&RoomAsset> {
        self.0.get(name)
    }

    pub(super) fn resolve(&self, name: &Arc<str>) -> RoomAsset {
        self.get(name).cloned().unwrap_or_else(|| RoomAsset::plain(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_assets_borrow_their_source_and_keep_their_registration() {
        let xml =
            r#"<assets><asset name="window" x="7" y="26"/><asset name="window_flipH" source="window" flipH="1" x="7" y="26"/></assets>"#;
        let assets = RoomAssets::parse(xml).unwrap();
        let mirrored = assets.get("window_flipH").unwrap();
        assert_eq!((&*mirrored.source, mirrored.flip, mirrored.offset((13, 53))), ("window", true, (-6, -26)));
        assert_eq!(assets.get("window").unwrap().offset((13, 53)), (-7, -26));
        assert_eq!(assets.get("door"), None);
    }
}
