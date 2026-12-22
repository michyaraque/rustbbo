use std::rc::Rc;

use ahash::AHashMap;
use proto::messages::SongDisk;
use ui::layout::Node;

use super::row::{fit_picture, highlight, set_picture, set_text};
use crate::modules::game_sound::SongCard;

pub const PREFIX: &str = "music_disk_";
const SELECTED: u32 = 0xDE_F6BF;
const PREVIEW_PICTURE: &str = "image_button_play_pause";
const PREVIEW_SIZE: (i32, i32) = (16, 16);
const ARROW_SIZE: (i32, i32) = (22, 18);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Preview {
    #[default]
    Stopped,
    Playing,
    Loading,
}

impl Preview {
    fn asset(self) -> &'static str {
        match self {
            Self::Stopped => "icon_play",
            Self::Playing => "icon_pause",
            Self::Loading => "icon_download",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disk {
    pub id: i32,
    pub song_id: i32,
    pub preview: Preview,
}

#[derive(Debug, Default)]
pub struct Disks {
    disks: Vec<Disk>,
    selected: Option<Disk>,
}

pub fn template(mut root: Node) -> Node {
    set_picture(&mut root, "title_fader_bitmap", "title_fader");
    fit_picture(&mut root, "image_button_to_playlist", "icon_arrow", ARROW_SIZE);
    fit_picture(&mut root, PREVIEW_PICTURE, Preview::Stopped.asset(), PREVIEW_SIZE);
    root
}

impl Disks {
    pub fn len(&self) -> usize {
        self.disks.len()
    }

    pub fn selected(&self) -> Option<Disk> {
        self.selected
    }

    pub fn replace(&mut self, owned: &[SongDisk]) {
        let previous = std::mem::take(&mut self.disks);
        self.disks = owned
            .iter()
            .map(|disk| {
                let kept = previous.iter().find(|known| known.id == disk.disk_id);
                kept.copied().unwrap_or(Disk { id: disk.disk_id, song_id: disk.song_id, preview: Preview::Stopped })
            })
            .collect();
    }

    pub fn rows(&self, template: &Node, songs: &AHashMap<i32, Rc<SongCard>>) -> Vec<Node> {
        let rows = self.disks.iter().enumerate().map(|(index, disk)| {
            let mut row = template.clone();
            row.name = format!("{PREFIX}{index}").into();
            if let Some(song) = songs.get(&disk.song_id) {
                set_text(&mut row, "song_title_text", &song.name);
                set_picture(&mut row, "disk_image", "icon_cd_big");
                if let Some(picture) = row.find_mut("disk_image") {
                    picture.color = Some(song.disk_color);
                }
            }
            self.dress(&mut row, disk);
            row
        });
        rows.collect()
    }

    fn dress(&self, row: &mut Node, disk: &Disk) {
        let selected = self.selected.is_some_and(|selected| selected.id == disk.id);
        highlight(row, selected.then_some(SELECTED));
        set_picture(row, PREVIEW_PICTURE, disk.preview.asset());
    }

    fn redress(&self, rows: &mut [Node], id: i32) {
        let Some(index) = self.disks.iter().position(|disk| disk.id == id) else { return };
        if let Some(row) = rows.get_mut(index) {
            self.dress(row, &self.disks[index]);
        }
    }

    pub fn select(&mut self, rows: &mut [Node], index: usize) -> bool {
        let Some(&disk) = self.disks.get(index) else { return false };
        if self.selected.is_some_and(|selected| selected.id == disk.id) {
            return false;
        }
        self.deselect(rows);
        self.selected = Some(disk);
        self.redress(rows, disk.id);
        true
    }

    pub fn deselect(&mut self, rows: &mut [Node]) -> Option<Disk> {
        let disk = self.selected.take()?;
        self.redress(rows, disk.id);
        Some(disk)
    }

    pub fn set_preview(&mut self, rows: &mut [Node], preview: Preview) {
        let Some(selected) = self.selected.as_mut() else { return };
        selected.preview = preview;
        let id = selected.id;
        if let Some(disk) = self.disks.iter_mut().find(|disk| disk.id == id) {
            disk.preview = preview;
        }
        self.redress(rows, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(ids: &[i32]) -> Vec<SongDisk> {
        ids.iter().map(|&id| SongDisk { disk_id: id, song_id: id * 10 }).collect()
    }

    fn row() -> Node {
        let named = |name: &str| Node { name: name.into(), ..Node::default() };
        let children = ["selected", "background", "action_buttons", PREVIEW_PICTURE].map(named).into();
        Node { children, ..Node::default() }
    }

    fn shown(rows: &[Node]) -> Vec<bool> {
        rows.iter().map(|row| row.find("action_buttons").is_some_and(|buttons| buttons.visible)).collect()
    }

    #[test]
    fn one_disk_is_selected_at_a_time() {
        let mut disks = Disks::default();
        disks.replace(&owned(&[1, 2, 3]));
        let mut rows = disks.rows(&row(), &AHashMap::new());
        assert_eq!(shown(&rows), [false, false, false]);
        assert!(disks.select(&mut rows, 1));
        assert!(!disks.select(&mut rows, 1));
        assert_eq!(shown(&rows), [false, true, false]);
        assert!(disks.select(&mut rows, 2));
        assert_eq!(shown(&rows), [false, false, true]);
        assert_eq!(disks.deselect(&mut rows).map(|disk| disk.id), Some(3));
        assert_eq!(shown(&rows), [false, false, false]);
    }

    #[test]
    fn a_new_inventory_keeps_the_state_of_the_disks_still_owned() {
        let mut disks = Disks::default();
        disks.replace(&owned(&[1, 2]));
        let mut rows = disks.rows(&row(), &AHashMap::new());
        disks.select(&mut rows, 1);
        disks.set_preview(&mut rows, Preview::Playing);
        disks.replace(&owned(&[2, 5]));
        let rows = disks.rows(&row(), &AHashMap::new());
        assert_eq!(shown(&rows), [true, false]);
        assert_eq!(rows[0].find(PREVIEW_PICTURE).and_then(|picture| picture.var("asset_uri")), Some("icon_pause"));
        assert_eq!(rows[1].find(PREVIEW_PICTURE).and_then(|picture| picture.var("asset_uri")), Some("icon_play"));
    }
}
