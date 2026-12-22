use std::rc::Rc;

use ahash::AHashSet;
use proto::messages::{JukeboxSongDisks, NowPlaying, PlayList, PlayListEntry};
use sound::output::Output;

use super::{Music, PRIORITY_ROOM_PLAYLIST, Query, SongEntry};
use crate::modules::game_sound::song_card::SongCard;
use crate::modules::game_sound::status::{MusicEvent, PlaylistStatus, SongPriority, SongRequest};

const SYNC_PER_SECOND: f64 = 1000.0;
const JUKEBOX_FADE: f64 = 1.0;
const MACHINE_FADE: f64 = 0.0;

fn room_song(song_id: i32, start: f64, fade: f64) -> SongRequest {
    SongRequest { song_id, priority: SongPriority::RoomPlaylist, start, play_length: 0.0, fade_in: fade, fade_out: fade }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistSong {
    pub id: i32,
    pub card: Rc<SongCard>,
    pub disk_id: i32,
    start_play_head: f64,
}

impl PlaylistSong {
    fn placeholder(id: i32) -> Self {
        let card = SongCard::without_data(String::new(), String::new(), -1);
        Self { id, card: Rc::new(card), disk_id: -1, start_play_head: 0.0 }
    }

    fn from_entry(entry: &SongEntry) -> Self {
        Self { id: entry.id, card: entry.card.clone(), disk_id: -1, start_play_head: 0.0 }
    }

    fn from_wire(entry: PlayListEntry) -> Self {
        let card = SongCard::without_data(entry.name, entry.creator, entry.length);
        Self { id: entry.id, card: Rc::new(card), disk_id: -1, start_play_head: 0.0 }
    }
}

#[derive(Debug, Clone)]
pub struct Jukebox {
    pub is_playing: bool,
    pub entries: Vec<PlaylistSong>,
    pub now_playing: i32,
    pub play_position: i32,
    missing: Vec<i32>,
}

impl Default for Jukebox {
    fn default() -> Self {
        Self { is_playing: false, entries: Vec::new(), now_playing: -1, play_position: -1, missing: Vec::new() }
    }
}

#[derive(Debug, Clone)]
pub struct Machine {
    pub is_playing: bool,
    pub entries: Vec<PlaylistSong>,
    pub now_playing: i32,
    source: Option<i32>,
}

impl Default for Machine {
    fn default() -> Self {
        Self { is_playing: false, entries: Vec::new(), now_playing: -1, source: None }
    }
}

impl Machine {
    fn next_entry(&self) -> Option<&PlaylistSong> {
        if self.entries.is_empty() {
            return None;
        }
        let mut next = 0;
        for (i, e) in self.entries.iter().enumerate() {
            if e.id == self.now_playing {
                next = i + 1;
            }
        }
        if next >= self.entries.len() {
            next = 0;
        }
        self.entries.get(next)
    }
}

#[derive(Debug, Default)]
pub struct RoomPlaylists {
    jukebox: Option<Jukebox>,
    machine: Option<Machine>,
    jukeboxes: AHashSet<i32>,
    machines: AHashSet<i32>,
}

impl RoomPlaylists {
    pub fn entries(&self) -> &[PlaylistSong] {
        match (&self.jukebox, &self.machine) {
            (Some(jukebox), _) => &jukebox.entries,
            (None, Some(machine)) => &machine.entries,
            (None, None) => &[],
        }
    }

    pub fn status(&self) -> Option<PlaylistStatus> {
        match (&self.jukebox, &self.machine) {
            (Some(j), _) => Some(PlaylistStatus { playing: j.is_playing, song_id: j.now_playing, position: j.play_position }),
            (None, Some(m)) => Some(PlaylistStatus { playing: m.is_playing, song_id: m.now_playing, position: -1 }),
            (None, None) => None,
        }
    }
}

impl Music {
    pub fn dispose_room_playlists(&mut self, audio: &mut Output) {
        self.dispose_jukebox(audio);
        self.dispose_machine(audio);
        self.playlists.jukeboxes.clear();
        self.playlists.machines.clear();
    }

    fn dispose_jukebox(&mut self, audio: &mut Output) {
        if self.playlists.jukebox.as_ref().is_some_and(|j| j.is_playing) {
            self.jukebox_stop_playing(audio);
        }
        self.playlists.jukebox = None;
    }

    fn dispose_machine(&mut self, audio: &mut Output) {
        if self.playlists.machine.as_ref().is_some_and(|m| m.is_playing) {
            self.machine_stop_playing(audio);
        }
        self.playlists.machine = None;
    }

    pub fn on_jukebox_init(&mut self, object: i32) {
        self.playlists.jukeboxes.insert(object);
        self.playlists.jukebox.get_or_insert_default();
        self.outgoing.push(Query::NowPlaying);
    }

    pub fn on_jukebox_dispose(&mut self, object: i32, audio: &mut Output) {
        if self.playlists.jukeboxes.remove(&object) && self.playlists.jukeboxes.is_empty() {
            self.dispose_jukebox(audio);
        }
    }

    pub fn on_machine_init(&mut self, object: i32) {
        self.playlists.machines.insert(object);
        self.playlists.machine.get_or_insert_default();
    }

    pub fn on_machine_dispose(&mut self, object: i32, audio: &mut Output) {
        if self.playlists.machines.remove(&object) && self.playlists.machines.is_empty() {
            self.dispose_machine(audio);
        }
        self.on_machine_stop(object, audio);
    }

    pub fn request_play_list(&mut self) {
        match (&self.playlists.jukebox, &self.playlists.machine) {
            (Some(_), _) => self.outgoing.push(Query::JukeboxPlayList),
            (None, Some(_)) => self.outgoing.push(Query::SoundMachinePlayList),
            (None, None) => {}
        }
    }

    fn jukebox_stop_playing(&mut self, audio: &mut Output) {
        self.stop(PRIORITY_ROOM_PLAYLIST, audio);
        if let Some(j) = self.playlists.jukebox.as_mut() {
            j.now_playing = -1;
            j.play_position = -1;
            j.is_playing = false;
        }
    }

    pub fn on_now_playing(&mut self, msg: NowPlaying, audio: &mut Output) {
        let Some(j) = self.playlists.jukebox.as_mut() else { return };
        let playing = j.is_playing;
        if msg.current_song_id >= 0 {
            j.is_playing = true;
            let start = msg.sync_count as f64 / SYNC_PER_SECOND;
            self.play_song(room_song(msg.current_song_id, start, JUKEBOX_FADE), audio);
            if let Some(j) = self.playlists.jukebox.as_mut() {
                j.now_playing = msg.current_song_id;
            }
        } else if playing {
            self.jukebox_stop_playing(audio);
        }
        if msg.next_song_id >= 0 {
            self.add_song_info_request(msg.next_song_id);
        }
        if let Some(j) = self.playlists.jukebox.as_mut() {
            j.play_position = msg.current_position;
        }
        self.events.push(MusicEvent::NowPlaying { song_id: msg.current_song_id, position: msg.current_position });
    }

    pub fn on_jukebox_song_disks(&mut self, msg: JukeboxSongDisks) {
        if self.playlists.jukebox.as_ref().is_none() {
            return;
        }
        let mut entries = Vec::with_capacity(msg.disks.len());
        for disk in msg.disks {
            let mut song = match self.song_info(disk.song_id).map(PlaylistSong::from_entry) {
                Some(song) => song,
                None => {
                    let known = self.playlists.jukebox.as_ref().is_some_and(|j| j.missing.contains(&disk.song_id));
                    if !known {
                        if let Some(j) = self.playlists.jukebox.as_mut() {
                            j.missing.push(disk.song_id);
                        }
                        self.request_song_info_without_samples(disk.song_id);
                    }
                    PlaylistSong::placeholder(disk.song_id)
                }
            };
            song.disk_id = disk.disk_id;
            entries.push(song);
        }
        if let Some(j) = self.playlists.jukebox.as_mut() {
            j.entries = entries;
        }
        self.jukebox_updated();
    }

    fn jukebox_updated(&mut self) {
        if self.playlists.jukebox.as_ref().is_some_and(|j| j.missing.is_empty()) {
            self.events.push(MusicEvent::PlaylistUpdated);
        }
    }

    pub fn on_jukebox_full(&mut self) {
        if self.playlists.jukebox.as_ref().is_some() {
            self.events.push(MusicEvent::PlaylistFull);
        }
    }

    fn jukebox_song_info_received(&mut self, song: i32) {
        self.fill_jukebox_song(song);
        if let Some(j) = self.playlists.jukebox.as_mut() {
            j.missing.retain(|&m| m != song);
        }
        self.jukebox_updated();
    }

    fn fill_jukebox_song(&mut self, song: i32) {
        let Some(index) = self.playlists.jukebox.as_ref().and_then(|j| j.entries.iter().position(|e| e.id == song)) else { return };
        if let Some(mut fresh) = self.song_info(song).map(PlaylistSong::from_entry)
            && let Some(j) = self.playlists.jukebox.as_mut()
        {
            fresh.disk_id = j.entries[index].disk_id;
            j.entries[index] = fresh;
        }
    }

    pub fn on_machine_start(&mut self, object: i32, audio: &mut Output) {
        let Some(m) = self.playlists.machine.as_ref().filter(|m| m.source != Some(object)) else { return };
        if m.is_playing {
            self.machine_stop_playing(audio);
        }
        if let Some(m) = self.playlists.machine.as_mut() {
            m.source = Some(object);
            m.entries.clear();
            m.is_playing = true;
            self.outgoing.push(Query::SoundMachinePlayList);
        }
    }

    pub fn on_machine_stop(&mut self, object: i32, audio: &mut Output) {
        if self.playlists.machine.as_ref().is_some_and(|m| m.source == Some(object)) {
            self.machine_stop_playing(audio);
        }
    }

    fn machine_check_song_play_state(&mut self, song: i32, audio: &mut Output) {
        let Some(now) = self.playlists.machine.as_ref().map(|m| m.now_playing) else { return };
        if now != song {
            return;
        }
        self.machine_play_current_song(now, audio);
        if let Some(next) = self.playlists.machine.as_ref().and_then(|m| m.next_entry().map(|e| e.id)) {
            self.add_song_info_request(next);
        }
    }

    fn machine_stop_playing(&mut self, audio: &mut Output) {
        let Some(m) = self.playlists.machine.as_mut() else { return };
        m.source = None;
        m.now_playing = -1;
        m.is_playing = false;
        self.stop(PRIORITY_ROOM_PLAYLIST, audio);
    }

    pub(super) fn playlist_song_finished(&mut self, song: i32, audio: &mut Output) {
        if self.playlists.machine.as_ref().is_some_and(|m| m.now_playing == song) {
            self.machine_play_next_song(audio);
        }
    }

    pub(super) fn playlist_song_info_received(&mut self, song: i32) {
        if self.playlists.jukebox.is_some() {
            self.jukebox_song_info_received(song);
        }
        let Some(index) = self.playlists.machine.as_ref().and_then(|m| m.entries.iter().position(|e| e.id == song)) else { return };
        if let Some(fresh) = self.song_info(song).map(PlaylistSong::from_entry)
            && let Some(m) = self.playlists.machine.as_mut()
        {
            m.entries[index] = fresh;
        }
    }

    fn machine_play_next_song(&mut self, audio: &mut Output) {
        let Some(next) = self.playlists.machine.as_ref().and_then(|m| m.next_entry().map(|e| e.id)) else { return };
        if let Some(m) = self.playlists.machine.as_mut() {
            m.now_playing = next;
        }
        self.machine_play_current_song(next, audio);
    }

    fn machine_play_current_song(&mut self, song: i32, audio: &mut Output) {
        let Some(entry) = self.playlists.machine.as_mut().and_then(|m| m.entries.iter_mut().find(|e| e.id == song)) else { return };
        let start = entry.start_play_head;
        entry.start_play_head = 0.0;
        self.play_song(room_song(song, start, MACHINE_FADE), audio);
    }

    pub fn on_play_list(&mut self, msg: PlayList, audio: &mut Output) {
        let Some(m) = self.playlists.machine.as_mut() else { return };
        if msg.furni_id.is_some() && msg.furni_id != m.source {
            return;
        }
        let entries: Vec<PlaylistSong> = msg.entries.into_iter().map(PlaylistSong::from_wire).collect();
        if entries.is_empty() {
            return;
        }
        m.entries = entries;
        let total: i64 = m.entries.iter().map(|e| i64::from(e.card.length)).sum();
        let mut sync = (msg.sync_count as i64).max(0);
        sync = if total != 0 { sync % total } else { 0 };
        let mut current = None;
        for e in m.entries.iter_mut() {
            let length = i64::from(e.card.length);
            if sync > length {
                sync -= length;
            } else {
                e.start_play_head = sync as f64 / SYNC_PER_SECOND;
                current = Some(e.id);
                break;
            }
        }
        if let Some(id) = current {
            m.now_playing = id;
        }
        let playing = m.is_playing;
        self.events.push(MusicEvent::PlaylistUpdated);
        if let Some(id) = current
            && playing
        {
            self.machine_play_current_song(id, audio);
        }
    }

    pub fn on_play_list_song_added(&mut self, entry: PlayListEntry, audio: &mut Output) {
        let Some(m) = self.playlists.machine.as_mut() else { return };
        let song = PlaylistSong::from_wire(entry);
        let id = song.id;
        m.entries.push(song);
        let (playing, only) = (m.is_playing, m.entries.len() == 1);
        self.events.push(MusicEvent::PlaylistUpdated);
        if !playing {
            return;
        }
        if only {
            self.machine_play_current_song(id, audio);
        } else {
            self.machine_check_song_play_state(id, audio);
        }
    }
}
