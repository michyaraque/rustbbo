use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDataUpdate {
    pub id: i32,
    pub item_data: String,
}

impl ItemDataUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.str()?.trim().parse().unwrap_or(0), item_data: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.id.to_string()).str(&self.item_data);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostItPlaced {
    pub id: i32,
    pub items_left: i32,
}

impl PostItPlaced {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, items_left: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.items_left);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestSpamWallPostIt {
    pub item_id: i32,
    pub location: String,
}

impl RequestSpamWallPostIt {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { item_id: r.int()?, location: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.item_id).str(&self.location);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacePostIt {
    pub item_id: i32,
    pub location: String,
}

impl PlacePostIt {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { item_id: r.int()?, location: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.item_id).str(&self.location);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddSpamWallPostIt {
    pub item_id: i32,
    pub location: String,
    pub color_hex: String,
    pub message: String,
}

impl AddSpamWallPostIt {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { item_id: r.int()?, location: r.string()?, color_hex: r.string()?, message: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.item_id).str(&self.location).str(&self.color_hex).str(&self.message);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetItemData {
    pub id: i32,
    pub color_hex: String,
    pub text: String,
}

impl SetItemData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, color_hex: r.string()?, text: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.color_hex).str(&self.text);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickieData {
    pub color_hex: String,
    pub text: String,
}

const STICKIE_COLOR_LENGTH: usize = 6;

impl StickieData {
    pub fn from_item_data(item_data: &str) -> Option<Self> {
        if item_data.chars().count() < STICKIE_COLOR_LENGTH {
            return None;
        }
        let (color_hex, text) = match item_data.find(' ') {
            Some(space) if space > 0 => (&item_data[..space], &item_data[space + 1..]),
            _ => (item_data, ""),
        };
        Some(Self { color_hex: color_hex.into(), text: text.into() })
    }

    pub fn to_item_data(&self) -> String {
        format!("{} {}", self.color_hex, self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round<T>(write: impl FnOnce(&mut Writer), parse: impl FnOnce(&mut Reader) -> WireResult<T>) -> T {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        write(&mut w);
        w.finish();
        let mut r = Reader::new(&buf[6..]);
        let value = parse(&mut r).unwrap();
        assert_eq!(r.remaining(), 0);
        value
    }

    #[test]
    fn item_data_update_reads_the_id_from_a_string() {
        let m = ItemDataUpdate { id: 4012, item_data: "9CFF9C remember the plants".into() };
        assert_eq!(round(|w| m.write(w), ItemDataUpdate::parse), m);
    }

    #[test]
    fn post_it_messages_round_trip() {
        let placed = PostItPlaced { id: 77, items_left: 3 };
        assert_eq!(round(|w| placed.write(w), PostItPlaced::parse), placed);
        let request = RequestSpamWallPostIt { item_id: 12, location: ":w=3,1 l=10,20 r".into() };
        assert_eq!(round(|w| request.write(w), RequestSpamWallPostIt::parse), request);
        let place = PlacePostIt { item_id: 12, location: ":w=2,0 l=4,30 l".into() };
        assert_eq!(round(|w| place.write(w), PlacePostIt::parse), place);
        let add = AddSpamWallPostIt { item_id: 12, location: ":w=3,1 l=10,20 r".into(), color_hex: "FFFF33".into(), message: "hi".into() };
        assert_eq!(round(|w| add.write(w), AddSpamWallPostIt::parse), add);
        let set = SetItemData { id: 9, color_hex: "FF9CFF".into(), text: "line one\rline two".into() };
        assert_eq!(round(|w| set.write(w), SetItemData::parse), set);
    }

    #[test]
    fn stickie_item_data_splits_colour_and_text() {
        let data = StickieData::from_item_data("FFFF33 buy milk and bread").unwrap();
        assert_eq!((data.color_hex.as_str(), data.text.as_str()), ("FFFF33", "buy milk and bread"));
        assert_eq!(StickieData::from_item_data("9CCEFF").map(|d| d.text), Some(String::new()));
        assert_eq!(StickieData::from_item_data("FFF"), None);
        assert_eq!(StickieData::from_item_data("9CFFFF ").unwrap().to_item_data(), "9CFFFF ");
    }
}
