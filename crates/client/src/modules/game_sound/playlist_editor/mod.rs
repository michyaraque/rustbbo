mod disks;
mod row;
mod songs;
mod splash;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{AddJukeboxDisk, RemoveJukeboxDisk};
use proto::wire::Reader;

use self::disks::Preview;
use self::row::index_in;
use self::window::EditorWindow;
use super::{MusicEvent, SongPriority, SongRequest, SoundRequest, song_info};
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Frame};
use crate::modules::game_furni::actions;
use crate::modules::game_furni::widget::FurniWidget;
use crate::windows::panel;

const NAME: &str = "game_sound_playlist_editor";
const DISK_SHOP: &str = "trax_songs";
const ROOM_CONTROLLER: i32 = 1;
const MODERATOR: i32 = 5;
const OPEN_FOR_OWNER: i32 = -2;
const FIRST_FRAGMENT: i32 = 0;
const NO_SONG: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    TogglePlaying,
    StopPreview,
    OpenShop,
    AddDisk,
    TogglePreview,
    Disk(usize),
    RemoveSong,
    Song(usize),
}

fn classify(path: &[String]) -> Option<Click> {
    if panel::is_close(path) {
        return Some(Click::Close);
    }
    let button = path.iter().rev().find_map(|name| match name.as_str() {
        "play_now_button" | "button_pause" => Some(Click::TogglePlaying),
        "stop_preview_button" => Some(Click::StopPreview),
        "open_catalog_button" => Some(Click::OpenShop),
        "button_to_playlist" => Some(Click::AddDisk),
        "button_play_pause" => Some(Click::TogglePreview),
        "button_remove_from_playlist" => Some(Click::RemoveSong),
        _ => None,
    });
    button.or_else(|| index_in(path, disks::PREFIX).map(Click::Disk)).or_else(|| index_in(path, songs::PREFIX).map(Click::Song))
}

fn doubled(click: Click) -> Option<Click> {
    match click {
        Click::AddDisk | Click::TogglePreview | Click::Disk(_) => Some(Click::AddDisk),
        Click::RemoveSong | Click::Song(_) => Some(Click::RemoveSong),
        Click::Close | Click::TogglePlaying | Click::StopPreview | Click::OpenShop => None,
    }
}

#[derive(Default)]
pub struct PlaylistEditor {
    furni_id: i32,
    editor: Option<EditorWindow>,
    clicked: Option<Click>,
}

impl ModuleDef<Client> for PlaylistEditor {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Editing the playlist of a jukebox with the owned song disks")
        .deps(&["game_sound", "game_furni"])
        .packets(&["FurniList"])
        .autoload(41)
        .layer(98);
}

fn stop_preview(ctx: &mut Ctx) {
    ctx.emit(Event::Sound(SoundRequest::StopSong(SongPriority::SongPlay)));
}

fn play_preview(ctx: &mut Ctx, song_id: i32) {
    ctx.emit(Event::Sound(SoundRequest::ForceNoFadeout(SongPriority::RoomPlaylist)));
    let request = SongRequest { song_id, priority: SongPriority::SongPlay, start: 0.0, play_length: 0.0, fade_in: 0.0, fade_out: 0.0 };
    ctx.emit(Event::Sound(SoundRequest::PlaySong(request)));
}

fn request_music(ctx: &mut Ctx) {
    ctx.emit(Event::Sound(SoundRequest::RequestUserSongDisks));
    ctx.emit(Event::Sound(SoundRequest::RequestPlayList));
}

fn controls_room(ctx: &Ctx) -> bool {
    let state = &*ctx.state;
    let owner = state.room.as_ref().is_some_and(|room| room.rights.owner);
    owner || state.controller_level() >= ROOM_CONTROLLER || state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR)
}

impl PlaylistEditor {
    fn request(&mut self, ctx: &mut Ctx, furni_id: i32) {
        if actions::is_owner(ctx.state, furni_id) {
            self.show(ctx, furni_id);
        } else if controls_room(ctx) {
            ctx.send("UseFurniture", |w| {
                w.int(furni_id).int(OPEN_FOR_OWNER);
            });
        }
    }

    fn show(&mut self, ctx: &mut Ctx, furni_id: i32) {
        self.furni_id = furni_id;
        if self.editor.is_none() {
            self.editor = EditorWindow::build(ctx.state);
        }
        let Some(editor) = self.editor.as_mut().filter(|editor| !editor.is_open()) else { return };
        request_music(ctx);
        editor.open(ctx.state);
        request_music(ctx);
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        if let Some(editor) = self.editor.as_mut().filter(|editor| editor.is_open()) {
            editor.hide();
            stop_preview(ctx);
        }
    }

    fn dispose(&mut self, ctx: &mut Ctx) {
        self.clicked = None;
        if self.editor.take().is_some() {
            stop_preview(ctx);
        }
    }

    fn act(&mut self, ctx: &mut Ctx, click: Click) {
        let Some(editor) = self.editor.as_mut() else { return };
        match click {
            Click::Close => self.hide(ctx),
            Click::TogglePlaying => {
                let (furni_id, position) = (self.furni_id, editor.songs.selected().unwrap_or(0));
                ctx.send("UseFurniture", |w| {
                    w.int(furni_id).int(position as i32);
                });
            }
            Click::StopPreview => stop_preview(ctx),
            Click::OpenShop => ctx.emit(Event::OpenCatalogPage(DISK_SHOP.into())),
            Click::AddDisk => {
                let Some(disk_id) = editor.take_disk() else { return };
                stop_preview(ctx);
                if ctx.state.sound.room_playlist.is_some() {
                    ctx.post(&AddJukeboxDisk { disk_id, slot: ctx.state.sound.playlist.len() as i32 });
                }
            }
            Click::TogglePreview => match editor.disks.selected() {
                Some(disk) if disk.preview == Preview::Stopped => {
                    editor.set_preview(Preview::Loading);
                    play_preview(ctx, disk.song_id);
                }
                _ => {
                    editor.set_preview(Preview::Stopped);
                    stop_preview(ctx);
                }
            },
            Click::Disk(index) => {
                if editor.select_disk(index) {
                    editor.set_preview(Preview::Stopped);
                    stop_preview(ctx);
                }
            }
            Click::RemoveSong => {
                if let Some(slot) = editor.take_song() {
                    ctx.post(&RemoveJukeboxDisk { slot: slot as i32 });
                }
            }
            Click::Song(index) => editor.select_song(index),
        }
    }

    fn music(&mut self, ctx: &mut Ctx, event: MusicEvent) {
        match event {
            MusicEvent::PlaylistFull => {
                let (title, summary) = ("${playlist.editor.alert.playlist.full.title}", "${playlist.editor.alert.playlist.full}");
                ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
            }
            MusicEvent::JukeboxRemoved => self.hide(ctx),
            _ => {}
        }
        let Some(editor) = self.editor.as_mut() else { return };
        match event {
            MusicEvent::DisksReceived => editor.refresh_disks(ctx.state),
            MusicEvent::PlaylistUpdated => {
                editor.refresh_songs(ctx.state);
                if let Some(playlist) = ctx.state.sound.room_playlist.filter(|playlist| playlist.song_id != NO_SONG) {
                    editor.show_now_playing(song_info(ctx, playlist.song_id).as_deref());
                }
            }
            MusicEvent::NowPlaying { song_id, position } => {
                editor.show_song_status(ctx.state);
                editor.set_playing(position);
                if song_id != NO_SONG {
                    editor.show_now_playing(song_info(ctx, song_id).as_deref());
                }
            }
            MusicEvent::SongStarted { song_id } => {
                editor.set_preview(Preview::Playing);
                editor.show_previewed(song_info(ctx, song_id).as_deref());
                editor.show_disk_status(ctx.state);
            }
            MusicEvent::SongStopped { .. } => {
                editor.set_preview(Preview::Stopped);
                editor.show_disk_status(ctx.state);
            }
            MusicEvent::SongInfoReceived { .. } | MusicEvent::PlaylistFull | MusicEvent::JukeboxRemoved => {}
        }
    }
}

impl Module<Client> for PlaylistEditor {
    fn packet(&mut self, ctx: &mut Ctx, _name: &str, r: &mut Reader) {
        let fragment = r.int().and_then(|_| r.int());
        if fragment == Ok(FIRST_FRAGMENT) && self.editor.as_ref().is_some_and(EditorWindow::is_open) {
            ctx.emit(Event::Sound(SoundRequest::RequestUserSongDisks));
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::Jukebox } => self.request(ctx, furni_id),
            Event::Music(event) => self.music(ctx, event),
            Event::RoomEntered { .. } | Event::RoomLeft => self.dispose(ctx),
            _ => {
                let Some(editor) = self.editor.as_mut().filter(|editor| editor.is_open()) else { return };
                match *event {
                    Event::DoubleClick { .. } => self.clicked = self.clicked.take().and_then(doubled),
                    Event::Wheel { steps, x, y } if editor.dialog.window.accepts(&ctx.state.ui, x as i32, y as i32) => {
                        panel::wheel(&mut editor.dialog.window, steps, x as i32, y as i32);
                    }
                    _ => {
                        if let Some(path) = editor.dialog.handle(&ctx.state.ui, event) {
                            self.clicked = classify(&path);
                        }
                    }
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(click) = self.clicked.take() {
            self.act(ctx, click);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(editor) = self.editor.as_mut() {
            editor.draw(ctx.state, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    #[test]
    fn clicks_find_the_button_before_the_row_that_holds_it() {
        let disk = path(&["playlist.editor", "music_inventory_itemgrid", "music_disk_4"]);
        assert_eq!(classify(&disk), Some(Click::Disk(4)));
        let play = [disk, path(&["action_buttons", "button_play_pause"])].concat();
        assert_eq!(classify(&play), Some(Click::TogglePreview));
        assert_eq!(classify(&path(&["playlist_editor_itemlist", "playlist_song_2"])), Some(Click::Song(2)));
        assert_eq!(classify(&path(&["now_playing_container", "button_pause"])), Some(Click::TogglePlaying));
        assert_eq!(classify(&path(&["playlist.editor"])), None);
    }

    #[test]
    fn double_clicking_a_row_moves_it_to_the_other_side() {
        assert_eq!(doubled(Click::Disk(1)), Some(Click::AddDisk));
        assert_eq!(doubled(Click::TogglePreview), Some(Click::AddDisk));
        assert_eq!(doubled(Click::Song(3)), Some(Click::RemoveSong));
        assert_eq!(doubled(Click::OpenShop), None);
    }
}
