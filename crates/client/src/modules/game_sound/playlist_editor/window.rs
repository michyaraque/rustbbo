use ui::layout::Node;
use ui::window::Window;

use super::disks::{self, Disks, Preview};
use super::row::{COMPOSER_ICON, DISC_ICON, set_picture, set_text};
use super::songs::{self, Songs};
use super::splash::Splashes;
use crate::host::{Frame, State};
use crate::modules::game_sound::{SongCard, SongPriority};
use crate::windows::WindowPainter;
use crate::windows::dialog::Dialog;

const POSITION: (i32, i32) = (80, 0);
const WINDOW: &str = "playlisteditor_main_window";
const DISK: &str = "playlisteditor_music_inventory_item";
const SONG: &str = "playlisteditor_playlist_item";
const DISK_GRID: &str = "music_inventory_itemgrid";
const DISK_SCROLLBAR: &str = "music_inventory_scrollbar";
const SONG_LIST: &str = "playlist_editor_itemlist";
const SONG_SCROLLBAR: &str = "playlist_scrollbar";
const DISK_STATUS: &str = "preview_play_container";
const SONG_STATUS: &str = "now_playing_container";
const DISKS_WITHOUT_SCROLLBAR: usize = 9;
const SONGS_WITHOUT_SCROLLBAR: usize = 5;
const FEW_DISKS: usize = 6;

const DISK_STATUS_VIEWS: [&str; 2] =
    ["playlisteditor_inventory_subwindow_play_preview", "playlisteditor_inventory_subwindow_get_more_music"];
const SONG_STATUS_VIEWS: [&str; 3] = [
    "playlisteditor_playlist_subwindow_add_songs",
    "playlisteditor_playlist_subwindow_play_now",
    "playlisteditor_playlist_subwindow_nowplaying",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiskStatus {
    Previewing,
    GetMoreMusic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SongStatus {
    AddSongs,
    PlayNow,
    NowPlaying,
}

pub struct EditorWindow {
    pub dialog: Dialog,
    pub disks: Disks,
    pub songs: Songs,
    disk_row: Node,
    song_row: Node,
    song_status: Option<SongStatus>,
    splashes: Splashes,
    relayout: bool,
}

fn show_only(container: &mut Node, shown: Option<usize>) {
    for (index, view) in container.children.iter_mut().enumerate() {
        view.visible = Some(index) == shown;
    }
}

fn rows<'w>(window: &'w mut Window, list: &str) -> &'w mut [Node] {
    window.node_mut(list).map_or(&mut [], |list| &mut list.children)
}

impl EditorWindow {
    pub fn build(state: &mut State) -> Option<Self> {
        let boot = state.boot.clone()?;
        let (ui, texts) = (&boot.content.ui, &boot.gamedata.texts);
        let mut view = |name: &str| state.views.root(name, ui, texts, &mut state.text, &[]);
        let mut root = view(WINDOW)?;
        let disk_row = disks::template(view(DISK)?);
        let song_row = songs::template(view(SONG)?);
        let disk_status: Option<Vec<Node>> = DISK_STATUS_VIEWS.into_iter().map(&mut view).collect();
        let song_status: Option<Vec<Node>> = SONG_STATUS_VIEWS.into_iter().map(&mut view).collect();
        for (name, views) in [(DISK_STATUS, disk_status?), (SONG_STATUS, song_status?)] {
            let container = root.find_mut(name)?;
            container.children = views;
            set_picture(container, "song_name_icon_bitmap", DISC_ICON);
            set_picture(container, "author_name_icon_bitmap", COMPOSER_ICON);
            show_only(container, None);
        }
        set_picture(&mut root, "pause_image", "icon_pause_large");
        let mut window = Window::new(root);
        window.show(DISK_STATUS, false);
        window.visible = false;
        let variables = &boot.gamedata.variables;
        let splashes = Splashes::request(&mut state.assets, |key| variables.get(key), |url| ui.url(url));
        Some(Self {
            dialog: Dialog::at(window, POSITION, &mut state.ui),
            disks: Disks::default(),
            songs: Songs::default(),
            disk_row,
            song_row,
            song_status: None,
            splashes,
            relayout: true,
        })
    }

    pub fn is_open(&self) -> bool {
        self.dialog.window.visible
    }

    pub fn open(&mut self, state: &mut State) {
        self.show_song_status(state);
        self.dialog.window.visible = true;
        state.ui.activate(self.dialog.window.id());
    }

    pub fn hide(&mut self) {
        self.dialog.release();
        self.dialog.window.visible = false;
    }

    pub fn refresh_disks(&mut self, state: &State) {
        self.disks.replace(&state.sound.disks);
        let rows = self.disks.rows(&self.disk_row, &state.sound.songs);
        let window = &mut self.dialog.window;
        if let Some(grid) = window.node_mut(DISK_GRID) {
            grid.children = rows;
        }
        window.show(DISK_SCROLLBAR, self.disks.len() > DISKS_WITHOUT_SCROLLBAR);
        self.show_disk_status(state);
        self.relayout = true;
    }

    pub fn refresh_songs(&mut self, state: &State) {
        let Some(playlist) = state.sound.room_playlist else { return };
        let rows = self.songs.rows(&self.song_row, &state.sound.playlist, playlist.position);
        let window = &mut self.dialog.window;
        window.show(SONG_SCROLLBAR, rows.len() > SONGS_WITHOUT_SCROLLBAR);
        if let Some(list) = window.node_mut(SONG_LIST) {
            list.children = rows;
        }
        self.show_song_status(state);
        self.relayout = true;
    }

    pub fn show_disk_status(&mut self, state: &State) {
        let previewing = state.sound.song_playing_at(SongPriority::SongPlay).is_some();
        let status = match previewing {
            true => Some(DiskStatus::Previewing),
            false => (state.sound.disks.len() <= FEW_DISKS).then_some(DiskStatus::GetMoreMusic),
        };
        if let Some(container) = self.dialog.window.node_mut(DISK_STATUS) {
            container.visible = status.is_some();
            if let Some(status) = status {
                show_only(container, Some(status as usize));
            }
        }
    }

    pub fn show_song_status(&mut self, state: &State) {
        let Some(playlist) = state.sound.room_playlist else { return };
        let status = match (playlist.playing, state.sound.playlist.is_empty()) {
            (true, _) => SongStatus::NowPlaying,
            (false, false) => SongStatus::PlayNow,
            (false, true) => SongStatus::AddSongs,
        };
        self.song_status = Some(status);
        if let Some(container) = self.dialog.window.node_mut(SONG_STATUS) {
            show_only(container, Some(status as usize));
        }
    }

    pub fn show_now_playing(&mut self, song: Option<&SongCard>) {
        if self.song_status == Some(SongStatus::NowPlaying) {
            self.name_song("now_playing_track_name", "now_playing_author_name", song);
        }
    }

    pub fn show_previewed(&mut self, song: Option<&SongCard>) {
        self.name_song("preview_play_track_name", "preview_play_author_name", song);
    }

    fn name_song(&mut self, track: &str, author: &str, song: Option<&SongCard>) {
        let root = &mut self.dialog.window.root;
        set_text(root, track, song.map_or("", |song| &song.name));
        set_text(root, author, song.map_or("", |song| &song.creator));
        self.relayout = true;
    }

    pub fn set_playing(&mut self, position: i32) {
        self.songs.set_playing(rows(&mut self.dialog.window, SONG_LIST), position);
    }

    pub fn set_preview(&mut self, preview: Preview) {
        self.disks.set_preview(rows(&mut self.dialog.window, DISK_GRID), preview);
    }

    pub fn select_disk(&mut self, index: usize) -> bool {
        self.songs.deselect(rows(&mut self.dialog.window, SONG_LIST));
        self.disks.select(rows(&mut self.dialog.window, DISK_GRID), index)
    }

    pub fn take_disk(&mut self) -> Option<i32> {
        self.set_preview(Preview::Stopped);
        self.disks.deselect(rows(&mut self.dialog.window, DISK_GRID)).map(|disk| disk.id)
    }

    pub fn select_song(&mut self, index: usize) {
        self.disks.deselect(rows(&mut self.dialog.window, DISK_GRID));
        self.songs.select(rows(&mut self.dialog.window, SONG_LIST), index);
    }

    pub fn take_song(&mut self) -> Option<usize> {
        self.songs.deselect(rows(&mut self.dialog.window, SONG_LIST))
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame) {
        let Some(boot) = state.boot.as_ref().filter(|_| self.is_open()) else { return };
        let window = &mut self.dialog.window;
        self.splashes.place(window, &state.assets);
        if std::mem::take(&mut self.relayout) {
            crate::windows::autosize(window, &boot.content.ui, &mut state.text);
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
