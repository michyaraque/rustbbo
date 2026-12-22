use assets::gamedata::Variables;
use proto::messages::GuestRoom;

pub const CAMERA_PERK: &str = "NAVIGATOR_ROOM_THUMBNAIL_CAMERA";
const URL_BASE: &str = "navigator.thumbnail.url_base";
const IMAGE_LIBRARY: &str = "image.library.url";
const OFFICIAL_IN_AMAZON: &str = "new.navigator.official.room.thumbnails.in.amazon";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThumbnailSource {
    url_base: String,
    image_library: String,
    official_in_amazon: bool,
}

impl ThumbnailSource {
    pub fn new(variables: &Variables) -> Self {
        let flag = variables.get(OFFICIAL_IN_AMAZON).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
        Self {
            url_base: variables.get(URL_BASE).unwrap_or_default(),
            image_library: variables.get(IMAGE_LIBRARY).unwrap_or_default(),
            official_in_amazon: flag,
        }
    }

    pub fn tile(&self, room: &GuestRoom) -> String {
        match &room.thumbnail {
            Some(pic) if self.official_in_amazon => format!("{}{pic}", self.url_base),
            Some(pic) => format!("{}{pic}", self.image_library),
            None => self.flat(room.id),
        }
    }

    pub fn popup(&self, room: &GuestRoom) -> String {
        match &room.thumbnail {
            Some(pic) if !self.official_in_amazon => format!("{}{pic}", self.image_library),
            _ => self.flat(room.id),
        }
    }

    pub fn of_room(&self, id: i32) -> Option<String> {
        (!self.url_base.is_empty()).then(|| self.flat(id))
    }

    fn flat(&self, id: i32) -> String {
        format!("{}{id}.png", self.url_base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: i32, thumbnail: Option<&str>) -> GuestRoom {
        let mut data = Vec::new();
        let mut w = proto::wire::Writer::begin(&mut data, 0);
        w.int(id).str("Room").int(1).str("Owner").int(0).int(0).int(10).str("").int(0).int(0).int(0).int(0).int(0);
        match thumbnail {
            Some(t) => w.int(1).str(t),
            None => w.int(0),
        };
        w.finish();
        GuestRoom::parse(&mut proto::wire::Reader::new(&data[6..])).unwrap()
    }

    #[test]
    fn thumbnail_urls_follow_the_reference() {
        let vars = Variables::parse("navigator.thumbnail.url_base=//thumbs.example/\nimage.library.url=//library.example/\n");
        let source = ThumbnailSource::new(&vars);
        assert_eq!(source.tile(&room(12, None)), "//thumbs.example/12.png");
        assert_eq!(source.tile(&room(12, Some("officialrooms/a.png"))), "//library.example/officialrooms/a.png");
        assert_eq!(source.popup(&room(12, Some("officialrooms/a.png"))), "//library.example/officialrooms/a.png");
        let amazon = ThumbnailSource::new(&Variables::parse(
            "navigator.thumbnail.url_base=//thumbs.example/\nnew.navigator.official.room.thumbnails.in.amazon=true\n",
        ));
        assert_eq!(amazon.tile(&room(12, Some("x.png"))), "//thumbs.example/x.png");
        assert_eq!(amazon.popup(&room(12, Some("x.png"))), "//thumbs.example/12.png");
    }
}
