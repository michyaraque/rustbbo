use assets::gamedata::Variables;
use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::pick::Target;
use crate::engine::text::TextCache;
use crate::host::{Ctx, State};
use crate::modules::game_furni::actions;
use crate::modules::game_sound::{MusicEvent, SongCard, song_info};

const JUKEBOX_LOGIC: &str = "furniture_jukebox";
const SONG_DISK_LOGIC: &str = "furniture_song_disk";
const JUKEBOX_VIEW: &str = "jukebox_view";
const SONG_DISK_VIEW: &str = "songdisk_view";
const NOW_PLAYING: &str = "infostand.jukebox.text.now.playing";
const NOT_PLAYING: &str = "infostand.jukebox.text.not.playing";
const NOW_PLAYING_LABEL: &str = "now_playing_text";
const TRACK: &str = "track_name_text";
const CREATOR: &str = "track_creator_text";
const ICONS: [(&str, &str); 2] = [("icon_disc", "jb_icon_disc"), ("icon_composer", "jb_icon_composer")];
const TEXT_SPACER: i32 = 5;
const NO_SONG: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicFurni {
    Jukebox,
    SongDisk { song_id: i32 },
}

impl MusicFurni {
    pub fn of(state: &State, target: Target) -> Option<Self> {
        let Target::Furni(id) = target else { return None };
        match actions::logic_of(state, id)? {
            JUKEBOX_LOGIC => Some(Self::Jukebox),
            SONG_DISK_LOGIC => Some(Self::SongDisk { song_id: state.furni.floor.get(&id)?.object.extra }),
            _ => None,
        }
    }

    pub fn view(self, state: &mut State) -> Option<Node> {
        let boot = state.boot.clone()?;
        let name = match self {
            Self::Jukebox => JUKEBOX_VIEW,
            Self::SongDisk { .. } => SONG_DISK_VIEW,
        };
        let mut root = state.views.root(name, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &[])?;
        for (icon, asset) in ICONS {
            if let Some(icon) = root.find_mut(icon) {
                icon.vars.insert("asset_uri".into(), asset.into());
            }
        }
        Some(root)
    }
}

#[derive(Debug, Default)]
pub struct JukeboxSong {
    heard: Option<i32>,
}

impl JukeboxSong {
    pub fn forget(&mut self) {
        self.heard = None;
    }

    pub fn follow(&mut self, state: &State) {
        if let Some(playlist) = state.sound.room_playlist.filter(|playlist| playlist.song_id != NO_SONG) {
            self.heard = Some(playlist.song_id);
        }
    }

    pub fn changes(&mut self, event: MusicEvent, shown: Option<MusicFurni>) -> bool {
        match event {
            MusicEvent::NowPlaying { song_id, .. } => {
                self.heard = Some(song_id);
                shown == Some(MusicFurni::Jukebox)
            }
            MusicEvent::SongInfoReceived { song_id } => match shown {
                Some(MusicFurni::Jukebox) => self.heard == Some(song_id),
                Some(MusicFurni::SongDisk { song_id: written }) => written == song_id,
                None => false,
            },
            _ => false,
        }
    }

    pub fn write(&self, ctx: &mut Ctx, window: &mut Window, furni: MusicFurni) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let song_id = match furni {
            MusicFurni::Jukebox => match self.heard {
                Some(song_id) => song_id,
                None => return,
            },
            MusicFurni::SongDisk { song_id } => song_id,
        };
        let song = (song_id != NO_SONG).then(|| song_info(ctx, song_id)).flatten();
        if furni == MusicFurni::Jukebox {
            window.caption(NOW_PLAYING_LABEL, playing_label(&boot.gamedata.texts, song_id));
        }
        write_song(window, song.as_deref(), &boot.content.ui, &mut ctx.state.text);
    }
}

fn playing_label(texts: &Variables, song_id: i32) -> String {
    texts.get(if song_id >= 0 { NOW_PLAYING } else { NOT_PLAYING }).unwrap_or_default()
}

fn write_song(window: &mut Window, song: Option<&SongCard>, ui: &UiContent, text: &mut TextCache) {
    let (name, creator) = song.map_or(("", ""), |song| (&song.name, &song.creator));
    for (label, value) in [(TRACK, name), (CREATOR, creator)] {
        if let Some(label) = window.node_mut(label) {
            value.clone_into(&mut label.caption);
            label.rect.h = crate::windows::text_height(ui, text, label) + TEXT_SPACER;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_changes_only_for_the_song_it_shows() {
        let mut jukebox = JukeboxSong::default();
        let disk = Some(MusicFurni::SongDisk { song_id: 7 });
        assert!(!jukebox.changes(MusicEvent::NowPlaying { song_id: 5, position: 0 }, disk));
        assert!(jukebox.changes(MusicEvent::SongInfoReceived { song_id: 5 }, Some(MusicFurni::Jukebox)));
        assert!(!jukebox.changes(MusicEvent::SongInfoReceived { song_id: 7 }, Some(MusicFurni::Jukebox)));
        assert!(jukebox.changes(MusicEvent::SongInfoReceived { song_id: 7 }, disk));
        assert!(jukebox.changes(MusicEvent::NowPlaying { song_id: -1, position: -1 }, Some(MusicFurni::Jukebox)));
        assert!(!jukebox.changes(MusicEvent::DisksReceived, disk));
    }

    #[test]
    fn a_silent_jukebox_says_so() {
        let mut texts = Variables::default();
        texts.extend("infostand.jukebox.text.now.playing=On air\ninfostand.jukebox.text.not.playing=Silence");
        assert_eq!((playing_label(&texts, 4), playing_label(&texts, -1)), ("On air".to_string(), "Silence".to_string()));
    }
}
