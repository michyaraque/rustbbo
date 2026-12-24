use ahash::AHashMap;
use assets::gamedata::Furnidata;
use proto::messages::{AddSpamWallPostIt, ItemDataUpdate, PlacePostIt, PostItPlaced, SetItemData, StickieData};
use proto::wire::Reader;

use super::room::{DemoRoom, Sink};

pub const HANDLED: [&str; 5] = ["GetItemData", "SetItemData", "RemoveItem", "PlacePostIt", "AddSpamWallPostIt"];
pub const FIRST_WALL_ID: i32 = 2000;
pub const REMOVED: i32 = -1;
const NEW_NOTE_COLOR: &str = "FFFF33";

const NOTES: &[(&str, &str, &str, &str)] = &[
    (
        "post_it",
        ":w=5,0 l=12,34 r",
        "FFFF33",
        "Demo note\r\rDouble-click a note to read it. Room owners can recolour, edit or remove it.",
    ),
    ("post_it", ":w=6,0 l=8,40 r", "9CCEFF", "Shopping list\r- wallpaper\r- two plants\r- a bigger rug\rSeen at https://example.com/rugs"),
];

pub fn wall(furnidata: &Furnidata) -> impl Iterator<Item = (i32, String, String)> + '_ {
    NOTES.iter().filter_map(|&(class, at, color, _)| furnidata.find_wall(class).map(|f| (f.id, at.to_string(), color.to_string())))
}

#[derive(Clone, Default)]
pub struct DemoStickies {
    texts: AHashMap<i32, String>,
}

fn wall_id(index: usize) -> i32 {
    FIRST_WALL_ID + index as i32
}

impl DemoStickies {
    pub fn new(room: &DemoRoom) -> Self {
        let texts = room
            .wall
            .iter()
            .enumerate()
            .filter_map(|(i, (_, at, _))| NOTES.iter().find(|n| n.1 == at).map(|n| (wall_id(i), n.3.to_string())))
            .collect();
        Self { texts }
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetItemData" => {
                let id = r.int().unwrap_or(0);
                let (Some(text), Some(entry)) = (self.texts.get(&id), room.wall.get((id - FIRST_WALL_ID).max(0) as usize)) else {
                    return Ok(());
                };
                let data = StickieData { color_hex: entry.2.clone(), text: text.clone() };
                let update = ItemDataUpdate { id, item_data: data.to_item_data() };
                out.send("ItemDataUpdate", |w| update.write(w))
            }
            "SetItemData" => {
                let Ok(m) = SetItemData::parse(r) else { return Ok(()) };
                let Some(entry) = room.wall.get_mut((m.id - FIRST_WALL_ID).max(0) as usize).filter(|_| self.texts.contains_key(&m.id))
                else {
                    return Ok(());
                };
                entry.2 = m.color_hex;
                self.texts.insert(m.id, m.text);
                let (type_id, at, color) = entry.clone();
                out.send("ItemUpdate", |w| {
                    w.str(&m.id.to_string()).int(type_id).str(&at).str(&color).int(-1).int(2).int(1);
                })
            }
            "RemoveItem" => {
                let id = r.int().unwrap_or(0);
                let Some(entry) = room.wall.get_mut((id - FIRST_WALL_ID).max(0) as usize).filter(|_| self.texts.contains_key(&id)) else {
                    return Ok(());
                };
                entry.0 = REMOVED;
                self.texts.remove(&id);
                out.send("ItemRemove", |w| {
                    w.str(&id.to_string()).int(1).bool(false);
                })
            }
            "PlacePostIt" => {
                let Ok(m) = PlacePostIt::parse(r) else { return Ok(()) };
                let Some(id) = room.hang_note(out, m.item_id, &m.location, NEW_NOTE_COLOR)? else { return Ok(()) };
                self.texts.insert(id, String::new());
                let placed = PostItPlaced { id: m.item_id, items_left: 0 };
                out.send("PostItPlaced", |w| placed.write(w))
            }
            "AddSpamWallPostIt" => {
                let Ok(m) = AddSpamWallPostIt::parse(r) else { return Ok(()) };
                let Some(id) = room.hang_note(out, m.item_id, &m.location, &m.color_hex)? else { return Ok(()) };
                self.texts.insert(id, m.message);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
