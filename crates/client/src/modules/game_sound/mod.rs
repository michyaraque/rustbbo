mod furni;
pub mod generic;
mod lent;
mod loader;
mod logic;
mod music;
pub mod playlist_editor;
mod song_card;
mod status;
mod trax_samples;

use std::rc::Rc;

use assets::gamedata::{Variables, base_class};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    FloorObject, JukeboxSongDisks, NowPlaying, PlayList, PlayListEntry, PlaySoundSample, SoundSettings, StuffData, parse_account_preferences,
    parse_object_data_update, parse_object_remove, parse_objects, parse_song_infos, parse_user_song_disks, write_song_ids,
};
use proto::wire::{Reader, WireResult};
use sound::output::{Output, VoiceId};

use crate::content::localization::fill;
use crate::engine::options::Switch;
use crate::host::{Client, Ctx, Event};
use crate::session::notification::{Notification, NotificationStyle};
use furni::FurniSamples;
use generic::Generic;
use lent::LentVolumes;
use loader::{Fetched, Job, Loader};
use logic::{RoomLogic, RoomSound};
use music::{Music, Query};
use trax_samples::{ANY_ROOM, Play, TraxSamples};
pub use song_card::SongCard;
pub use status::{Cue, MusicEvent, Playing, PlaylistStatus, Song, SongPriority, SongRequest, SoundRequest, SoundStatus, VolumeKind, Volumes};

const DOWNLOAD_URL: &str = "flash.dynamic.download.url";
const SAMPLES_TEMPLATE: &str = "flash.dynamic.download.samples.template";
const MEMORY_PURGE: &str = "trax.player.sample.memory.purge.enabled";
const NOW_PLAYING: &str = "soundmachine.notification.playing";
const TYPE_ID: &str = "%typeid%";
const PERCENT: f32 = 100.0;
const LEGACY_FULL_UI_VOLUME: i32 = 1;
const FULL_UI_VOLUME: i32 = 100;
const DUCKET: i32 = 0;

#[derive(Default)]
pub struct SoundManager {
    audio: Option<Output>,
    loader: Option<Loader>,
    volumes: Volumes,
    lent: LentVolumes,
    muted: bool,
    generic: Generic,
    furni: FurniSamples,
    logic: RoomLogic,
    music: Music,
    samples: TraxSamples,
    clock: f64,
    finished: Vec<VoiceId>,
    first_balance: Option<i32>,
    configured: bool,
    device: Option<String>,
    gain: Option<f32>,
    playlist_dirty: bool,
}

impl ModuleDef<Client> for SoundManager {
    const MANIFEST: Manifest = Manifest::new("game_sound").describe("Sound effects, furni samples and trax music").autoload(40).packets(&[
        "AccountPreferences",
        "TraxSongInfo",
        "UserSongDisksInventory",
        "NowPlaying",
        "JukeboxSongDisks",
        "JukeboxPlayListFull",
        "PlayList",
        "PlayListSongAdded",
        "PlaySoundSample",
        "Objects",
        "ObjectAdd",
        "ObjectUpdate",
        "ObjectDataUpdate",
        "ObjectsDataUpdate",
        "ObjectRemove",
        "ObjectRemoveMultiple",
        "CreditBalance",
        "ActivityPointNotification",
    ]);
}

pub fn sample_url(variables: &Variables, id: i32) -> Option<String> {
    let url = format!("{}{}", variables.get(DOWNLOAD_URL)?, variables.get(SAMPLES_TEMPLATE)?);
    Some(url.replacen(TYPE_ID, &id.to_string(), 1))
}

pub fn song_info(ctx: &mut Ctx, song_id: i32) -> Option<Rc<SongCard>> {
    let known = ctx.state.sound.songs.get(&song_id).cloned();
    if known.is_none() {
        ctx.emit(Event::Sound(SoundRequest::RequestSongInfo(song_id)));
    }
    known
}

fn active_room(ctx: &Ctx) -> i32 {
    ctx.state.room.as_ref().map_or(0, |r| r.room_id)
}

fn js_int(text: &str) -> Option<i32> {
    let t = text.trim_start();
    let (sign, digits) = match t.as_bytes().first() {
        Some(b'-') => (-1, &t[1..]),
        Some(b'+') => (1, &t[1..]),
        _ => (1, t),
    };
    let end = digits.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse::<i32>().ok().map(|v| sign * v)
}

impl SoundManager {
    fn class_of(ctx: &Ctx, object: &FloorObject) -> Box<str> {
        match (&object.static_class, &ctx.state.boot) {
            (Some(c), _) => c.as_str().into(),
            (None, Some(b)) => b.gamedata.furnidata.floor(object.type_id).map_or_else(|| "".into(), |f| f.classname.clone()),
            (None, None) => "".into(),
        }
    }

    fn track(&mut self, ctx: &Ctx, object: FloorObject) {
        let class = Self::class_of(ctx, &object);
        self.logic.add(object.id, class, object.z, object.data.state_number());
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "AccountPreferences" => {
                let p = parse_account_preferences(r)?;
                let ui = if p.ui_volume == LEGACY_FULL_UI_VOLUME { FULL_UI_VOLUME } else { p.ui_volume };
                self.lent.set_own(Volumes {
                    generic: ui as f32 / PERCENT,
                    furni: p.furni_volume as f32 / PERCENT,
                    trax: p.trax_volume as f32 / PERCENT,
                    samples: if p.sample_volume < 0 { self.lent.own().samples } else { (p.sample_volume as f32 / PERCENT).min(1.0) },
                });
                self.update_volume_setting(self.lent.heard());
            }
            "TraxSongInfo" => {
                let songs = parse_song_infos(r)?;
                if let Some(audio) = self.audio.as_mut() {
                    self.music.on_song_info(songs, audio);
                }
                self.playlist_dirty = true;
            }
            "UserSongDisksInventory" => {
                self.music.on_song_disk_inventory(parse_user_song_disks(r)?);
                self.playlist_dirty = true;
            }
            "NowPlaying" => {
                let msg = NowPlaying::parse(r)?;
                if let Some(audio) = self.audio.as_mut() {
                    self.music.on_now_playing(msg, audio);
                }
            }
            "JukeboxSongDisks" => {
                self.music.on_jukebox_song_disks(JukeboxSongDisks::parse(r)?);
                self.playlist_dirty = true;
            }
            "JukeboxPlayListFull" => {
                self.music.on_jukebox_full();
                self.playlist_dirty = true;
            }
            "PlayList" => {
                let msg = PlayList::parse(r)?;
                if let Some(audio) = self.audio.as_mut() {
                    self.music.on_play_list(msg, audio);
                }
                self.playlist_dirty = true;
            }
            "PlayListSongAdded" => {
                let entry = PlayListEntry::parse(r)?;
                if let Some(audio) = self.audio.as_mut() {
                    self.music.on_play_list_song_added(entry, audio);
                }
                self.playlist_dirty = true;
            }
            "PlaySoundSample" => {
                let PlaySoundSample { room_id, sample_id } = PlaySoundSample::parse(r)?;
                self.play_sample(ctx, sample_id, room_id, false);
            }
            "Objects" => {
                self.logic.clear();
                for o in parse_objects(r)? {
                    self.track(ctx, o);
                }
            }
            "ObjectAdd" => self.track(ctx, FloorObject::parse(r)?),
            "ObjectUpdate" => {
                let o = FloorObject::parse(r)?;
                self.logic.moved(o.id, o.z, o.data.state_number());
            }
            "ObjectDataUpdate" => {
                let (id, data) = parse_object_data_update(r)?;
                self.logic.data_changed(id, data.state_number());
            }
            "ObjectsDataUpdate" => {
                for _ in 0..r.int()?.max(0) {
                    let id = r.int()?;
                    let data = StuffData::parse(r)?;
                    self.logic.data_changed(id, data.state_number());
                }
            }
            "ObjectRemove" => self.logic.remove(parse_object_remove(r)?),
            "ObjectRemoveMultiple" => {
                for _ in 0..r.int()?.max(0) {
                    self.logic.remove(r.int()?);
                }
            }
            "CreditBalance" => {
                let balance = js_int(&r.str()?);
                let previous = self.first_balance.replace(balance.unwrap_or(0));
                if let Some(previous) = previous
                    && balance != Some(previous)
                {
                    self.play(Cue::CreditBalance, 0);
                }
            }
            "ActivityPointNotification" => {
                let (_amount, _change, kind) = (r.int()?, r.int()?, r.int()?);
                if kind == DUCKET {
                    self.play(Cue::DucketBalance, 0);
                }
            }
            _ => {}
        }
        self.room_sounds(ctx);
        Ok(())
    }

    fn play(&mut self, cue: Cue, loops: u32) {
        let (Some(audio), Some(loader)) = (self.audio.as_mut(), self.loader.as_mut()) else { return };
        self.generic.play(cue, loops, self.clock, self.volumes.generic, loader, audio);
    }

    fn play_sample(&mut self, ctx: &Ctx, sample: i32, room: i32, preview: bool) {
        let (Some(audio), Some(loader)) = (self.audio.as_mut(), self.loader.as_mut()) else { return };
        let variables = ctx.state.boot.as_ref().map(|b| &b.gamedata.variables);
        let play = Play { sample, room, active_room: active_room(ctx), now_ms: self.clock, preview };
        self.samples.play(play, |id| variables.and_then(|v| sample_url(v, id)), loader, audio);
    }

    fn update_volume_setting(&mut self, volumes: Volumes) {
        self.volumes = if self.muted { Volumes { generic: 0.0, furni: 0.0, trax: 0.0, samples: volumes.samples } } else { volumes };
        self.music.generic_volume = self.volumes.generic;
        if let Some(audio) = self.audio.as_mut() {
            self.music.update_volume(self.volumes.trax, audio);
            self.furni.update_volume(self.volumes.furni, audio);
            self.samples.set_volume(if self.muted { 0.0 } else { self.volumes.samples }, audio);
        }
    }

    fn choose_volumes(&mut self, chosen: Volumes) {
        self.lent.choose(chosen);
        self.update_volume_setting(self.lent.heard());
    }

    fn store_volume_setting(&self, ctx: &mut Ctx) {
        let v = self.lent.own();
        let settings = SoundSettings {
            trax: (v.trax * PERCENT).round() as i32,
            furni: (v.furni * PERCENT).round() as i32,
            ui: (v.generic * PERCENT).round() as i32,
            samples: (v.samples * PERCENT).round() as i32,
        };
        ctx.send("SetSoundSettings", |w| settings.write(w));
    }

    fn follow_options(&mut self, ctx: &Ctx) {
        let (Some(audio), options) = (self.audio.as_mut(), &ctx.state.options.audio) else { return };
        if self.device != options.device {
            self.device.clone_from(&options.device);
            audio.switch(self.device.as_deref());
        }
        let silent = ctx.state.is_on(Switch::MuteInBackground) && !ctx.state.screen.focused;
        let gain = if silent { 0.0 } else { f32::from(options.volume) / PERCENT };
        if self.gain.replace(gain) != Some(gain) {
            audio.set_gain(gain);
        }
    }

    fn request(&mut self, ctx: &mut Ctx, request: &SoundRequest) {
        match *request {
            SoundRequest::Play(cue) => self.play(cue, 0),
            SoundRequest::Loop(cue, loops) => self.play(cue, loops),
            SoundRequest::Stop(cue) => {
                if let Some(audio) = self.audio.as_mut() {
                    self.generic.stop(cue, audio);
                }
            }
            SoundRequest::SetVolumes(v) => {
                self.choose_volumes(v);
                self.store_volume_setting(ctx);
            }
            SoundRequest::PreviewVolumes(v) => self.choose_volumes(v),
            SoundRequest::Lend(kind, level) => {
                self.lent.lend(kind, level);
                self.update_volume_setting(self.lent.heard());
            }
            SoundRequest::GiveBack(kind, other) => {
                self.lent.give_back(kind, other);
                self.update_volume_setting(self.lent.heard());
            }
            SoundRequest::Mute(muted) => {
                self.muted = muted;
                self.update_volume_setting(self.lent.heard());
            }
            SoundRequest::PlaySong(s) => {
                if let Some(audio) = self.audio.as_mut() {
                    self.music.play_song(s, audio);
                }
            }
            SoundRequest::RequestSongInfo(song) => self.music.request_song_info_without_samples(song),
            SoundRequest::StopSong(priority) => {
                if let Some(audio) = self.audio.as_mut() {
                    self.music.stop(priority.level(), audio);
                }
            }
            SoundRequest::ForceNoFadeout(priority) => self.music.force_no_fadeout(priority.level()),
            SoundRequest::RequestUserSongDisks => self.music.request_user_song_disks(),
            SoundRequest::RequestPlayList => self.music.request_play_list(),
            SoundRequest::PreviewSample(sample) => self.play_sample(ctx, sample, ANY_ROOM, true),
            SoundRequest::StopSamplePreview => {
                if let Some(audio) = self.audio.as_mut() {
                    self.samples.stop_preview(audio);
                }
            }
        }
    }

    fn room_sounds(&mut self, ctx: &Ctx) {
        if self.logic.out.is_empty() {
            return;
        }
        let (Some(audio), Some(loader)) = (self.audio.as_mut(), self.loader.as_mut()) else {
            self.logic.out.clear();
            return;
        };
        let variables = ctx.state.boot.as_ref().map(|b| &b.gamedata.variables);
        for sound in std::mem::take(&mut self.logic.out) {
            match sound {
                RoomSound::SampleInitialized { object, sample, pitch } => {
                    self.furni.initialized(object, sample, pitch, |id| variables.and_then(|v| sample_url(v, id)), loader)
                }
                RoomSound::SampleDisposed { object } => self.furni.disposed(object, audio),
                RoomSound::PlaySample { object } => self.furni.play_sample(object, audio),
                RoomSound::PlayAtPitch { cue, pitch } => self.generic.play_at_pitch(cue, pitch, loader, audio),
                RoomSound::JukeboxInit { object } => self.music.on_jukebox_init(object),
                RoomSound::MachineInit { object } => self.music.on_machine_init(object),
                RoomSound::JukeboxDispose { object } => {
                    self.music.on_jukebox_dispose(object, audio);
                    self.music.events.push(MusicEvent::JukeboxRemoved);
                }
                RoomSound::MachineDispose { object } => self.music.on_machine_dispose(object, audio),
                RoomSound::MachineStart { object } => self.music.on_machine_start(object, audio),
                RoomSound::MachineStop { object } => self.music.on_machine_stop(object, audio),
                RoomSound::JukeboxStart | RoomSound::JukeboxStop => {}
            }
            self.playlist_dirty = true;
        }
    }

    fn fetched(&mut self, ctx: &Ctx) {
        let (Some(audio), Some(loader)) = (self.audio.as_mut(), self.loader.as_mut()) else { return };
        while let Some((job, result)) = loader.poll() {
            if let Err(e) = &result {
                log::warn!("sound {job:?}: {e}");
            }
            let pcm = match result {
                Ok(Fetched::Audio(pcm)) => Some(pcm),
                Err(_) => None,
            };
            match job {
                Job::Generic(name) => self.generic.loaded(&name, pcm, self.volumes.generic, audio),
                Job::Furni(id) => self.furni.sample_loaded(id, pcm.as_deref()),
                Job::Trax(id) => self.music.sample_arrived(id, pcm),
                Job::Sample(id) => self.samples.loaded(id, pcm, active_room(ctx), self.clock, audio),
            }
        }
        let variables = ctx.state.boot.as_ref().map(|b| &b.gamedata.variables);
        for id in self.music.sample_requests() {
            match variables.and_then(|v| sample_url(v, id)) {
                Some(url) => {
                    loader.request(&Job::Trax(id), &url);
                }
                None => self.music.sample_arrived(id, None),
            }
        }
    }

    fn flush(&mut self, ctx: &mut Ctx) {
        for out in std::mem::take(&mut self.music.outgoing) {
            match out {
                Query::SongInfo(ids) => ctx.send("GetSongInfo", |w| write_song_ids(w, &ids)),
                Query::NowPlaying => ctx.send("GetNowPlaying", |_| {}),
                Query::JukeboxPlayList => ctx.send("GetJukeboxPlayList", |_| {}),
                Query::SoundMachinePlayList => ctx.send("GetSoundMachinePlayList", |_| {}),
                Query::UserSongDisks => ctx.send("GetUserSongDisks", |_| {}),
            }
        }
        if let Some(song) = self.music.announced.take()
            && let Some(text) = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(NOW_PLAYING))
        {
            let text = fill(&fill(&text, "songname", &song.name), "songauthor", &song.creator);
            ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::SoundMachine)));
        }
        if !self.music.events.is_empty() {
            self.publish(&mut ctx.state.sound);
            for event in self.music.events.drain(..) {
                ctx.emit(Event::Music(event));
            }
        }
    }

    fn publish(&mut self, status: &mut SoundStatus) {
        status.volumes = self.volumes;
        status.playing = self.music.playing().map(|(priority, song_id)| Playing { priority, song_id });
        status.room_playlist = self.music.playlists.status();
        status.songs.extend(self.music.fresh_songs.drain(..));
        if !self.playlist_dirty {
            return;
        }
        self.playlist_dirty = false;
        status.playlist.clear();
        let entries = self.music.playlists.entries().iter();
        status.playlist.extend(entries.map(|e| Song { id: e.id, card: e.card.clone(), disk_id: e.disk_id }));
        status.disks.clear();
        status.disks.extend_from_slice(self.music.disks());
    }
}

impl Module<Client> for SoundManager {
    fn load(&mut self, ctx: &mut Ctx) {
        self.device.clone_from(&ctx.state.options.audio.device);
        self.audio = Some(Output::open(self.device.as_deref()));
        self.gain = None;
        self.loader = Some(Loader::new(ctx.state.assets.http.clone()));
    }

    fn unload(&mut self, _ctx: &mut Ctx) {
        if let Some(audio) = self.audio.as_mut() {
            self.music.dispose(audio);
            self.furni.clear(audio);
            self.samples.clear(audio);
        }
        self.audio = None;
        self.loader = None;
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
        self.flush(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => ctx.send("GetSoundSettings", |_| {}),
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.logic.clear();
                self.room_sounds(ctx);
                if let Some(audio) = self.audio.as_mut() {
                    self.samples.room_disposed(audio);
                }
            }
            Event::Sound(request) => self.request(ctx, request),
            _ => {}
        }
        self.flush(ctx);
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if !self.generic.is_indexed()
            && let Some(boot) = ctx.state.boot.as_ref()
        {
            self.generic.set_bundle(&boot.content.sound);
        }
        if !self.configured
            && let Some(boot) = ctx.state.boot.as_ref()
        {
            self.configured = true;
            let purge = boot.gamedata.variables.get(MEMORY_PURGE).unwrap_or_default().to_lowercase();
            self.music.set_memory_purge(purge == "1" || purge == "true");
        }
        self.follow_options(ctx);
        let dt_ms = dt as f64 * 1000.0;
        self.clock += dt_ms;
        let assets = &ctx.state.assets;
        self.logic.attach(|class| assets.peek(base_class(class)).and_then(|l| l.library.furni.as_ref()));
        self.room_sounds(ctx);
        self.fetched(ctx);
        if let Some(audio) = self.audio.as_mut() {
            self.music.update(dt_ms, audio);
            self.furni.update(dt_ms, audio);
            self.samples.update(active_room(ctx), audio);
            audio.update(dt as f64, &mut self.finished);
            for voice in std::mem::take(&mut self.finished) {
                self.music.voice_finished(voice, audio);
                self.samples.voice_finished(voice);
            }
        }
        self.fetched(ctx);
        self.flush(ctx);
        self.publish(&mut ctx.state.sound);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_urls_come_from_the_download_variables() {
        let mut variables = Variables::default();
        variables.extend("flash.dynamic.download.url=//host/dcr/\nflash.dynamic.download.samples.template=mp3/sample_%typeid%.mp3");
        assert_eq!(sample_url(&variables, 42).as_deref(), Some("//host/dcr/mp3/sample_42.mp3"));
        assert_eq!(sample_url(&Variables::default(), 42), None);
    }

    #[test]
    fn balances_parse_like_parse_int() {
        assert_eq!(js_int("125.0"), Some(125));
        assert_eq!(js_int("abc"), None);
        assert_eq!(js_int(" -4"), Some(-4));
    }
}
