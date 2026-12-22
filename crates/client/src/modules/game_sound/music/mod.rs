mod playlist;
mod samples;
mod sequencer;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::sync::Arc;

use ahash::AHashMap;
use proto::messages::{SongDisk, SongInfo};
use sound::decode::Pcm;
use sound::output::{Output, VoiceId};
use sound::trax::TraxData;

use super::song_card::SongCard;
use super::status::{MusicEvent, SongPriority, SongRequest};

pub use playlist::RoomPlaylists;
use samples::{Processed, TraxSamples};
use sequencer::Sequencer;

const PRIORITY_ROOM_PLAYLIST: i32 = 0;
const PRIORITY_COUNT: usize = 4;
const SKIP_POSITION_SET: f64 = -1.0;
const MAXIMUM_NOTIFY_PRIORITY: i32 = PRIORITY_ROOM_PLAYLIST;
const SONG_REQUEST_INTERVAL_MS: f64 = 1000.0;
const NOTIFY_MIN_LENGTH: i32 = 8000;
const NOTIFY_REPEAT_MS: f64 = 8000.0;
const DEFAULT_FADE_IN: f64 = 2.0;
const DEFAULT_FADE_OUT: f64 = 1.0;

type SeqId = u32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    SongInfo(Vec<i32>),
    NowPlaying,
    JukeboxPlayList,
    SoundMachinePlayList,
    UserSongDisks,
}

pub struct SongEntry {
    pub id: i32,
    pub card: Rc<SongCard>,
    data: String,
    sound: Option<SeqId>,
}

#[derive(Debug, Clone, Copy)]
struct StartRequest {
    song_id: i32,
    start: f64,
    play_length: f64,
    fade_in: f64,
    fade_out: f64,
    requested_at: f64,
}

impl StartRequest {
    fn start_pos(&self, now: f64) -> f64 {
        if self.start < 0.0 { 0.0 } else { self.start + (now - self.requested_at) / 1000.0 }
    }
}

pub struct Music {
    now: f64,
    entries: AHashMap<i32, SongEntry>,
    samples_requested: AHashMap<i32, bool>,
    pending_info: Vec<i32>,
    pub playlists: RoomPlaylists,
    requests: [Option<StartRequest>; PRIORITY_COUNT],
    request_counts: [i32; PRIORITY_COUNT],
    playing_priority: i32,
    playing_song: i32,
    playing_count: i32,
    request_timer: f64,
    disks: Vec<SongDisk>,
    pending_disk_songs: Vec<i32>,
    notified_song: i32,
    notified_at: f64,
    sequencers: AHashMap<SeqId, Sequencer>,
    next_seq: SeqId,
    loading: Option<(SeqId, i32)>,
    downloads: Vec<(i32, SeqId)>,
    samples: TraxSamples,
    pub trax_volume: f32,
    pub generic_volume: f32,
    pub outgoing: Vec<Query>,
    pub events: Vec<MusicEvent>,
    pub fresh_songs: Vec<(i32, Rc<SongCard>)>,
    pub announced: Option<Rc<SongCard>>,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            now: 0.0,
            entries: AHashMap::new(),
            samples_requested: AHashMap::new(),
            pending_info: Vec::new(),
            playlists: RoomPlaylists::default(),
            requests: [None; PRIORITY_COUNT],
            request_counts: [0; PRIORITY_COUNT],
            playing_priority: -1,
            playing_song: -1,
            playing_count: -1,
            request_timer: 0.0,
            disks: Vec::new(),
            pending_disk_songs: Vec::new(),
            notified_song: -1,
            notified_at: -1.0,
            sequencers: AHashMap::new(),
            next_seq: 0,
            loading: None,
            downloads: Vec::new(),
            samples: TraxSamples::default(),
            trax_volume: 1.0,
            generic_volume: 0.0,
            outgoing: Vec::new(),
            events: Vec::new(),
            fresh_songs: Vec::new(),
            announced: None,
        }
    }
}

fn valid(priority: i32) -> Option<usize> {
    usize::try_from(priority).ok().filter(|&p| p < PRIORITY_COUNT)
}

impl Music {
    pub fn set_memory_purge(&mut self, enabled: bool) {
        self.samples.memory_purge = enabled;
    }

    pub fn sample_requests(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.samples.requests)
    }

    pub fn disks(&self) -> &[SongDisk] {
        &self.disks
    }

    pub fn playing(&self) -> Option<(i32, i32)> {
        (self.playing_priority >= 0 && self.playing_song >= 0).then_some((self.playing_priority, self.playing_song))
    }

    pub fn update(&mut self, dt_ms: f64, audio: &mut Output) {
        self.now += dt_ms;
        if let Processed::Done = self.samples.process_loaded()
            && let Some((_, song)) = self.loading
        {
            self.trax_load_complete(song, audio);
            if self.samples.memory_purge {
                let in_use = self.sample_ids_in_use();
                let removed = self.samples.purge(&in_use);
                if !removed.is_empty() {
                    self.samples_unloaded(&removed, audio);
                }
            }
        }
        self.load_next_song(audio);
        self.request_timer += dt_ms;
        while self.request_timer >= SONG_REQUEST_INTERVAL_MS {
            self.request_timer -= SONG_REQUEST_INTERVAL_MS;
            self.send_next_song_request();
        }
    }

    pub fn sample_arrived(&mut self, id: i32, pcm: Option<Arc<Pcm>>) {
        match pcm {
            Some(pcm) => self.samples.arrived(id, pcm),
            None => {
                if self.samples.failed(id) {
                    log::warn!("trax sample {id} failed to load");
                    self.loading = None;
                }
            }
        }
    }

    pub fn voice_finished(&mut self, voice: VoiceId, audio: &mut Output) {
        let Some(seq) = self.sequencers.values_mut().find(|s| s.voice() == Some(voice)) else { return };
        if seq.voice_finished() {
            let song = seq.song_id;
            self.song_complete(song, audio);
        }
    }

    fn song_complete(&mut self, song: i32, audio: &mut Output) {
        self.on_song_finished(song, audio);
        self.playlist_song_finished(song, audio);
    }

    fn create_instance(&mut self, song: i32, data: &str, load: bool) -> SeqId {
        let seq = Sequencer::new(song, TraxData::parse(data), self.generic_volume);
        self.next_seq += 1;
        let id = self.next_seq;
        self.sequencers.insert(id, seq);
        self.validate(id, load);
        id
    }

    fn validate(&mut self, id: SeqId, load: bool) {
        let Some(seq) = self.sequencers.get(&id) else { return };
        let mut missing = false;
        for sample in seq.data.sample_ids() {
            if !self.samples.has(sample) {
                if load {
                    self.samples.load(sample);
                }
                missing = true;
            }
        }
        if let Some(seq) = self.sequencers.get_mut(&id) {
            seq.ready = !missing;
        }
    }

    fn ready(&self, id: SeqId) -> bool {
        self.sequencers.get(&id).is_some_and(|s| s.ready)
    }

    fn load_trax_song(&mut self, song: i32, data: &str) -> SeqId {
        if self.loading.is_some() {
            return self.add_for_download(song, data);
        }
        let id = self.create_instance(song, data, true);
        if !self.ready(id) {
            self.loading = Some((id, song));
        }
        id
    }

    fn add_for_download(&mut self, song: i32, data: &str) -> SeqId {
        let id = self.create_instance(song, data, false);
        if !self.ready(id) && !self.downloads.iter().any(|(s, _)| *s == song) {
            self.downloads.push((song, id));
        }
        id
    }

    fn load_next_song(&mut self, audio: &mut Output) {
        if self.loading.is_some() || self.downloads.is_empty() {
            return;
        }
        let (song, id) = self.downloads.remove(0);
        if !self.sequencers.contains_key(&id) {
            return;
        }
        self.validate(id, true);
        if self.ready(id) {
            self.trax_load_complete(song, audio);
        } else {
            self.loading = Some((id, song));
        }
    }

    fn trax_load_complete(&mut self, song: i32, audio: &mut Output) {
        let Some((id, _)) = self.loading else { return };
        if let Some(seq) = self.sequencers.get_mut(&id) {
            seq.ready = true;
        }
        self.on_song_loaded(song, audio);
        self.loading = None;
    }

    fn dispose_sequencer(&mut self, id: SeqId, audio: &mut Output) {
        if let Some(mut seq) = self.sequencers.remove(&id) {
            seq.stop_immediately(audio);
        }
        self.downloads.retain(|(_, s)| *s != id);
    }

    fn add_song_start_request(&mut self, priority: i32, song: i32, start: f64, play_length: f64, fade_in: f64, fade_out: f64) -> bool {
        let Some(p) = valid(priority) else { return false };
        self.requests[p] = Some(StartRequest { song_id: song, start, play_length, fade_in, fade_out, requested_at: self.now });
        self.request_counts[p] += 1;
        true
    }

    fn requested_at_priority(&self, priority: i32) -> i32 {
        valid(priority).and_then(|p| self.requests[p]).map_or(-1, |r| r.song_id)
    }

    fn request_count(&self, priority: i32) -> i32 {
        valid(priority).map_or(-1, |p| self.request_counts[p])
    }

    fn top_request_priority(&self) -> i32 {
        self.requests.iter().rposition(Option::is_some).map_or(-1, |p| p as i32)
    }

    fn reset_request(&mut self, priority: i32) {
        if let Some(p) = valid(priority) {
            self.requests[p] = None;
        }
    }

    fn re_request(&mut self, priority: i32) {
        if let Some(p) = valid(priority) {
            self.request_counts[p] += 1;
        }
    }

    fn process_entry_for_playing(&mut self, song: i32) -> bool {
        let Some(entry) = self.entries.get(&song) else {
            self.add_song_info_request(song);
            return false;
        };
        let id = match entry.sound {
            Some(id) => id,
            None => {
                let data = entry.data.clone();
                let id = self.load_trax_song(song, &data);
                if let Some(entry) = self.entries.get_mut(&song) {
                    entry.sound = Some(id);
                }
                id
            }
        };
        self.ready(id)
    }

    pub fn play_song(&mut self, request: SongRequest, audio: &mut Output) -> bool {
        let (song, priority) = (request.song_id, request.priority.level());
        if !self.add_song_start_request(priority, song, request.start, request.play_length, request.fade_in, request.fade_out)
            || !self.process_entry_for_playing(song)
        {
            return false;
        }
        if priority >= self.playing_priority {
            self.play_song_object(priority, song, audio);
        }
        true
    }

    pub fn force_no_fadeout(&mut self, priority: i32) {
        let song = self.song_playing_at(priority);
        if song == -1 {
            return;
        }
        if let Some(seq) = self.song_info(song).and_then(|e| e.sound).and_then(|id| self.sequencers.get_mut(&id)) {
            seq.set_fade_out(0.0);
        }
    }

    fn play_song_with_highest_priority(&mut self, audio: &mut Output) {
        self.playing_priority = -1;
        self.playing_song = -1;
        self.playing_count = -1;
        let top = self.top_request_priority();
        for p in (0..=top).rev() {
            let song = self.requested_at_priority(p);
            if song >= 0 && self.play_song_object(p, song, audio) {
                return;
            }
        }
    }

    pub fn stop(&mut self, priority: i32, audio: &mut Output) {
        let playing = priority == self.playing_priority;
        let top = self.top_request_priority() == priority;
        self.reset_request(priority);
        if playing {
            self.stop_song_at_priority(priority, audio);
        } else if top {
            self.re_request(self.playing_priority);
        }
    }

    fn stop_song_at_priority(&mut self, priority: i32, audio: &mut Output) -> bool {
        if priority == self.playing_priority && self.playing_priority >= 0 {
            let song = self.song_playing_at(priority);
            if song >= 0 {
                self.stop_song_entry(song, audio);
                return true;
            }
        }
        false
    }

    fn stop_song_entry(&mut self, song: i32, audio: &mut Output) {
        let Some(id) = self.entries.get(&song).and_then(|e| e.sound) else { return };
        let Some(seq) = self.sequencers.get_mut(&id) else { return };
        if seq.stop(audio) {
            let song = seq.song_id;
            self.song_complete(song, audio);
        }
    }

    pub fn update_volume(&mut self, volume: f32, audio: &mut Output) {
        self.trax_volume = volume;
        for p in 0..PRIORITY_COUNT as i32 {
            let song = self.song_playing_at(p);
            if song >= 0
                && let Some(id) = self.entries.get(&song).and_then(|e| e.sound)
                && let Some(seq) = self.sequencers.get_mut(&id)
            {
                seq.set_volume(volume, audio);
            }
        }
    }

    fn on_song_loaded(&mut self, song: i32, audio: &mut Output) {
        let top = self.top_request_priority();
        if top >= 0 && song == self.requested_at_priority(top) {
            self.play_song_object(top, song, audio);
        }
    }

    pub fn add_song_info_request(&mut self, song: i32) {
        self.request_song(song, true);
    }

    pub fn request_song_info_without_samples(&mut self, song: i32) {
        self.request_song(song, false);
    }

    fn request_song(&mut self, song: i32, samples: bool) {
        if !self.samples_requested.contains_key(&song) {
            self.samples_requested.insert(song, samples);
            self.pending_info.push(song);
        }
    }

    fn song_info(&mut self, song: i32) -> Option<&SongEntry> {
        if !self.entries.contains_key(&song) {
            self.request_song_info_without_samples(song);
        }
        self.entries.get(&song)
    }

    pub fn request_user_song_disks(&mut self) {
        self.outgoing.push(Query::UserSongDisks);
    }

    fn song_playing_at(&self, priority: i32) -> i32 {
        if priority != self.playing_priority { -1 } else { self.playing_song }
    }

    fn samples_unloaded(&mut self, removed: &[i32], audio: &mut Output) {
        let mut drop: Vec<(i32, SeqId)> = Vec::new();
        for entry in self.entries.values() {
            let Some(id) = entry.sound else { continue };
            let Some(seq) = self.sequencers.get(&id) else { continue };
            if entry.id != self.playing_song && seq.ready && seq.data.sample_ids().iter().any(|s| removed.contains(s)) {
                drop.push((entry.id, id));
            }
        }
        for (song, id) in drop {
            if let Some(entry) = self.entries.get_mut(&song) {
                entry.sound = None;
            }
            self.dispose_sequencer(id, audio);
        }
    }

    fn sample_ids_in_use(&self) -> Vec<i32> {
        let mut ids = Vec::new();
        for request in self.requests.iter().flatten() {
            if let Some(seq) = self.entries.get(&request.song_id).and_then(|e| e.sound).and_then(|id| self.sequencers.get(&id)) {
                ids.extend(seq.data.sample_ids());
            }
        }
        ids
    }

    fn send_next_song_request(&mut self) {
        if !self.pending_info.is_empty() {
            self.outgoing.push(Query::SongInfo(std::mem::take(&mut self.pending_info)));
        }
    }

    pub fn on_song_info(&mut self, songs: Vec<SongInfo>, audio: &mut Output) {
        for s in songs {
            if self.entries.contains_key(&s.id) {
                continue;
            }
            let requested = self.samples_requested.get(&s.id).copied().unwrap_or(false);
            let sound = requested.then(|| self.load_trax_song(s.id, &s.data));
            let card = Rc::new(SongCard::of(&s));
            self.fresh_songs.push((s.id, card.clone()));
            self.entries.insert(s.id, SongEntry { id: s.id, card, data: s.data, sound });
            let top = self.top_request_priority();
            let wanted = self.requested_at_priority(top);
            if sound.is_some_and(|id| self.ready(id)) && s.id == wanted {
                self.play_song_object(top, wanted, audio);
            }
            self.events.push(MusicEvent::SongInfoReceived { song_id: s.id });
            self.playlist_song_info_received(s.id);
            while let Some(i) = self.pending_disk_songs.iter().position(|&p| p == s.id) {
                self.pending_disk_songs.remove(i);
                if self.pending_disk_songs.is_empty() {
                    self.events.push(MusicEvent::DisksReceived);
                }
            }
        }
    }

    fn play_song_object(&mut self, priority: i32, song: i32, audio: &mut Output) -> bool {
        if song == -1 || valid(priority).is_none() {
            return false;
        }
        let stopped = self.stop_song_at_priority(self.playing_priority, audio);
        let Some(entry) = self.entries.get(&song) else { return false };
        let (length, sound) = (entry.card.length, entry.sound);
        let Some(id) = sound.filter(|&id| self.ready(id)) else { return false };
        if stopped {
            return true;
        }
        let (mut start, mut play_length, mut fade_in, mut fade_out) = (SKIP_POSITION_SET, 0.0, DEFAULT_FADE_IN, DEFAULT_FADE_OUT);
        if let Some(request) = valid(priority).and_then(|p| self.requests[p]) {
            start = request.start_pos(self.now);
            play_length = request.play_length;
            fade_in = request.fade_in;
            fade_out = request.fade_out;
        }
        if start >= length as f64 / 1000.0 {
            return false;
        }
        if start == SKIP_POSITION_SET {
            start = 0.0;
        }
        let (now, volume) = (self.now, self.trax_volume);
        let Some(seq) = self.sequencers.get_mut(&id) else { return false };
        seq.set_volume(volume, audio);
        seq.set_fade_in(fade_in);
        seq.set_fade_out(fade_out);
        seq.set_position(start);
        seq.play(play_length, &mut self.samples, now, audio);
        self.playing_priority = priority;
        self.playing_count = self.request_count(priority);
        self.playing_song = song;
        if self.playing_priority <= MAXIMUM_NOTIFY_PRIORITY {
            self.notify_song_playing(song);
        }
        if priority > PRIORITY_ROOM_PLAYLIST {
            self.events.push(MusicEvent::SongStarted { song_id: song });
        }
        true
    }

    fn notify_song_playing(&mut self, song: i32) {
        let Some(entry) = self.entries.get(&song) else { return };
        if entry.card.length >= NOTIFY_MIN_LENGTH && (self.notified_song != entry.id || self.now > self.notified_at + NOTIFY_REPEAT_MS) {
            self.announced = Some(entry.card.clone());
            self.notified_song = entry.id;
            self.notified_at = self.now;
        }
    }

    pub fn on_song_disk_inventory(&mut self, disks: Vec<SongDisk>) {
        self.disks.clear();
        for disk in disks {
            self.disks.push(disk);
            if !self.entries.contains_key(&disk.song_id) {
                self.pending_disk_songs.push(disk.song_id);
                self.request_song_info_without_samples(disk.song_id);
            }
        }
        if self.pending_disk_songs.is_empty() {
            self.events.push(MusicEvent::DisksReceived);
        }
    }

    fn on_song_finished(&mut self, song: i32, audio: &mut Output) {
        if self.song_playing_at(self.playing_priority) != song {
            return;
        }
        if self.top_request_priority() == self.playing_priority && self.request_count(self.playing_priority) == self.playing_count {
            self.reset_request(self.playing_priority);
        }
        let stopped = self.playing_priority;
        self.play_song_with_highest_priority(audio);
        if stopped >= SongPriority::SongPlay.level() {
            self.events.push(MusicEvent::SongStopped { song_id: song });
        }
    }

    pub fn dispose(&mut self, audio: &mut Output) {
        self.dispose_room_playlists(audio);
        let ids: Vec<SeqId> = self.sequencers.keys().copied().collect();
        for id in ids {
            self.dispose_sequencer(id, audio);
        }
    }
}
