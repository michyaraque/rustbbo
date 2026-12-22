use ahash::AHashMap;
use proto::messages::WiredVariable;

pub(super) const MAX_HISTORY: usize = 20;

#[derive(Debug, Default)]
pub struct History {
    by_room: AHashMap<(i32, i32), Vec<String>>,
}

impl History {
    pub fn add(&mut self, room: i32, v: &WiredVariable) {
        if room == 0 {
            return;
        }
        let list = self.by_room.entry((room, v.target)).or_default();
        list.retain(|id| *id != v.id);
        list.insert(0, v.id.clone());
        list.truncate(MAX_HISTORY);
    }

    pub(super) fn get(&self, room: i32, target: i32) -> &[String] {
        self.by_room.get(&(room, target)).map_or(&[], Vec::as_slice)
    }
}
