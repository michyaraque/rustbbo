use ui::layout::Node;

use super::row::{COMPOSER_ICON, DISC_ICON, fit_picture, highlight, set_picture, set_text};
use crate::modules::game_sound::Song;

pub const PREFIX: &str = "playlist_song_";
const SELECTED: u32 = 0xD9_F0FA;
const DISK_PICTURE: &str = "disk_image";
const ARROW_SIZE: (i32, i32) = (22, 18);
const NO_TINT: u32 = 0xFF_FFFF;

#[derive(Debug, Default)]
pub struct Songs {
    colors: Vec<u32>,
    selected: Option<usize>,
    playing: Option<usize>,
}

pub fn template(mut root: Node) -> Node {
    set_picture(&mut root, "song_name_icon_bitmap", DISC_ICON);
    set_picture(&mut root, "author_name_icon_bitmap", COMPOSER_ICON);
    fit_picture(&mut root, "button_remove_from_playlist_image", "icon_arrow_left", ARROW_SIZE);
    highlight(&mut root, None);
    root
}

fn show_disk(row: &mut Node, asset: &str, color: u32) {
    set_picture(row, DISK_PICTURE, asset);
    if let Some(picture) = row.find_mut(DISK_PICTURE) {
        picture.color = Some(color);
    }
}

impl Songs {
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn rows(&mut self, template: &Node, songs: &[Song], position: i32) -> Vec<Node> {
        self.colors = songs.iter().map(|song| song.card.disk_color).collect();
        self.playing = None;
        let build = |(index, song): (usize, &Song)| {
            let mut row = template.clone();
            row.name = format!("{PREFIX}{index}").into();
            set_text(&mut row, "song_title_text", &song.card.name);
            set_text(&mut row, "song_author_text", &song.card.creator);
            show_disk(&mut row, "icon_cd_small", song.card.disk_color);
            row
        };
        let mut rows: Vec<Node> = songs.iter().enumerate().map(build).collect();
        self.set_playing(&mut rows, position);
        rows
    }

    fn show_stopped(&self, rows: &mut [Node], index: usize) {
        if let (Some(row), Some(&color)) = (rows.get_mut(index), self.colors.get(index)) {
            show_disk(row, "icon_cd_small", color);
        }
    }

    pub fn set_playing(&mut self, rows: &mut [Node], position: i32) {
        let next = usize::try_from(position).ok();
        if next.is_some_and(|index| index >= rows.len()) {
            return;
        }
        if let Some(previous) = self.playing.take() {
            self.show_stopped(rows, previous);
        }
        if let Some(row) = next.and_then(|index| rows.get_mut(index)) {
            show_disk(row, "icon_notes_small", NO_TINT);
        }
        self.playing = next;
    }

    pub fn select(&mut self, rows: &mut [Node], index: usize) {
        self.deselect(rows);
        if let Some(row) = rows.get_mut(index) {
            highlight(row, Some(SELECTED));
            self.selected = Some(index);
        }
    }

    pub fn deselect(&mut self, rows: &mut [Node]) -> Option<usize> {
        let index = self.selected.take()?;
        if let Some(row) = rows.get_mut(index) {
            highlight(row, None);
        }
        Some(index)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::modules::game_sound::SongCard;

    fn song(id: i32) -> Song {
        let card = SongCard { name: format!("tune {id}"), creator: "maker".into(), length: 9000, disk_color: 0x80_9000 + id as u32 };
        Song { id, card: Rc::new(card), disk_id: id }
    }

    fn row() -> Node {
        let named = |name: &str| Node { name: name.into(), ..Node::default() };
        Node { children: ["selected", "background", "action_buttons", DISK_PICTURE].map(named).into(), ..Node::default() }
    }

    fn pictures(rows: &[Node]) -> Vec<(&str, Option<u32>)> {
        rows.iter()
            .filter_map(|row| row.find(DISK_PICTURE))
            .map(|picture| (picture.var("asset_uri").unwrap_or(""), picture.color))
            .collect()
    }

    #[test]
    fn the_playing_song_shows_notes_instead_of_its_disk() {
        let mut songs = Songs::default();
        let mut rows = songs.rows(&row(), &[song(1), song(2)], 0);
        assert_eq!(pictures(&rows), [("icon_notes_small", Some(NO_TINT)), ("icon_cd_small", Some(0x80_9002))]);
        songs.set_playing(&mut rows, 1);
        assert_eq!(pictures(&rows), [("icon_cd_small", Some(0x80_9001)), ("icon_notes_small", Some(NO_TINT))]);
        songs.set_playing(&mut rows, 7);
        assert_eq!(pictures(&rows)[1].0, "icon_notes_small");
        songs.set_playing(&mut rows, -1);
        assert_eq!(pictures(&rows)[1].0, "icon_cd_small");
    }

    #[test]
    fn the_chosen_position_outlives_a_refreshed_playlist() {
        let mut songs = Songs::default();
        let mut rows = songs.rows(&row(), &[song(1), song(2)], -1);
        songs.select(&mut rows, 1);
        assert!(rows[1].find("selected").is_some_and(|frame| frame.visible));
        let mut rows = songs.rows(&template(row()), &[song(1), song(2)], -1);
        assert_eq!(songs.selected(), Some(1));
        assert!(rows.iter().all(|row| row.find("selected").is_some_and(|frame| !frame.visible)));
        assert_eq!(songs.deselect(&mut rows), Some(1));
        assert_eq!(songs.selected(), None);
    }
}
