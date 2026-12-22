use std::sync::Arc;

use proto::messages::{JukeboxSongDisks, NowPlaying, PlayList, PlayListEntry, SongInfo};
use sound::decode::Pcm;
use sound::output::Output;
use sound::trax::SAMPLES_PER_BAR;

use super::*;
use crate::modules::game_sound::status::{PlaylistStatus, SongPriority};

const PREVIEW: i32 = 3;
const JUKEBOX: i32 = 900;
const MACHINE: i32 = 901;
const OTHER_MACHINE: i32 = 902;

fn request(song_id: i32, priority: SongPriority, fade_out: f64) -> SongRequest {
    SongRequest { song_id, priority, start: 0.0, play_length: 0.0, fade_in: 0.0, fade_out }
}

fn info(id: i32, data: &str) -> SongInfo {
    SongInfo { id, code: String::new(), name: format!("song {id}"), data: data.into(), length: 30000, creator: "maker".into() }
}

fn bar() -> Arc<Pcm> {
    Arc::new(Pcm::mono(vec![0.1; SAMPLES_PER_BAR as usize]))
}

fn tick(music: &mut Music, audio: &mut Output, seconds: f64) {
    let mut finished = Vec::new();
    music.update(seconds * 1000.0, audio);
    audio.update(seconds, &mut finished);
    for voice in finished {
        music.voice_finished(voice, audio);
    }
}

fn deliver_samples(music: &mut Music, audio: &mut Output) {
    for id in music.sample_requests() {
        music.sample_arrived(id, Some(bar()));
    }
    tick(music, audio, 0.0);
}

fn ready_song(music: &mut Music, audio: &mut Output, id: i32, data: &str) {
    music.add_song_info_request(id);
    music.on_song_info(vec![info(id, data)], audio);
    deliver_samples(music, audio);
}

fn play_list(furni_id: Option<i32>, sync_count: i32, songs: &[i32]) -> PlayList {
    let entry = |&id: &i32| PlayListEntry { id, length: 2000, name: String::new(), creator: String::new() };
    PlayList { sync_count, entries: songs.iter().map(entry).collect(), furni_id }
}

#[test]
fn a_requested_song_loads_its_samples_then_plays_and_finishes() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    assert!(!music.play_song(request(40, SongPriority::RoomPlaylist, 0.0), &mut audio));
    tick(&mut music, &mut audio, 1.0);
    assert_eq!(music.outgoing, vec![Query::SongInfo(vec![40])]);
    music.on_song_info(vec![info(40, "1:7,2")], &mut audio);
    assert_eq!(music.playing(), None);
    assert_eq!(music.sample_requests(), vec![7]);
    music.sample_arrived(7, Some(bar()));
    tick(&mut music, &mut audio, 0.0);
    assert_eq!(music.playing(), Some((0, 40)));
    tick(&mut music, &mut audio, 4.1);
    assert_eq!(music.playing(), None);
}

#[test]
fn a_failed_sample_clears_the_loading_song() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    music.add_song_info_request(41);
    music.on_song_info(vec![info(41, "1:9,1")], &mut audio);
    assert!(music.loading.is_some());
    music.sample_requests();
    music.sample_arrived(9, None);
    assert!(music.loading.is_none());
}

#[test]
fn a_preview_interrupts_the_room_song_which_resumes_afterwards() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    ready_song(&mut music, &mut audio, 1, "1:7,8");
    ready_song(&mut music, &mut audio, 2, "1:7,1");
    assert!(music.play_song(request(1, SongPriority::RoomPlaylist, 0.0), &mut audio));
    assert_eq!(music.playing(), Some((0, 1)));
    assert!(music.play_song(request(2, SongPriority::PurchasePreview, 0.0), &mut audio));
    assert_eq!(music.playing(), Some((PREVIEW, 2)));
    tick(&mut music, &mut audio, 2.5);
    assert_eq!(music.playing(), Some((0, 1)));
}

#[test]
fn stopping_with_a_fade_out_completes_after_the_fade() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    ready_song(&mut music, &mut audio, 3, "1:7,8");
    music.play_song(request(3, SongPriority::RoomPlaylist, 1.0), &mut audio);
    music.stop(0, &mut audio);
    assert_eq!(music.playing(), Some((0, 3)));
    tick(&mut music, &mut audio, 0.5);
    assert_eq!(music.playing(), Some((0, 3)));
    tick(&mut music, &mut audio, 0.6);
    assert_eq!(music.playing(), None);
}

#[test]
fn jukebox_follows_now_playing() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    music.on_jukebox_init(JUKEBOX);
    assert_eq!(music.outgoing, vec![Query::NowPlaying]);
    ready_song(&mut music, &mut audio, 5, "1:7,8");
    music.on_now_playing(
        NowPlaying { current_song_id: 5, current_position: 2, next_song_id: 6, next_position: 3, sync_count: 1500 },
        &mut audio,
    );
    assert_eq!(music.playing(), Some((0, 5)));
    assert_eq!(music.playlists.status(), Some(PlaylistStatus { playing: true, song_id: 5, position: 2 }));
    music.on_now_playing(
        NowPlaying { current_song_id: -1, current_position: -1, next_song_id: -1, next_position: -1, sync_count: 0 },
        &mut audio,
    );
    assert_eq!(music.playlists.status(), Some(PlaylistStatus { playing: false, song_id: -1, position: -1 }));
}

#[test]
fn sound_machine_requests_its_playlist_then_cycles_songs() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    ready_song(&mut music, &mut audio, 10, "1:7,1");
    ready_song(&mut music, &mut audio, 11, "1:7,1");
    music.on_machine_init(MACHINE);
    music.on_machine_start(MACHINE, &mut audio);
    assert_eq!(music.outgoing.last(), Some(&Query::SoundMachinePlayList));
    music.on_play_list(play_list(None, 2500, &[10, 11]), &mut audio);
    assert_eq!(music.playing(), Some((0, 11)));
    tick(&mut music, &mut audio, 2.5);
    assert_eq!(music.playing(), Some((0, 10)));
    music.on_machine_stop(MACHINE, &mut audio);
    assert_eq!(music.playing(), None);
}

#[test]
fn disk_inventory_requests_unknown_songs_without_samples() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    music.on_song_disk_inventory(vec![SongDisk { disk_id: 70, song_id: 12 }]);
    tick(&mut music, &mut audio, 1.0);
    assert_eq!(music.outgoing, vec![Query::SongInfo(vec![12])]);
    music.on_song_info(vec![info(12, "1:7,1")], &mut audio);
    assert!(music.sample_requests().is_empty());
    assert!(music.pending_disk_songs.is_empty());
}

#[test]
fn the_jukebox_announces_its_playlist_once_every_song_is_known() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    music.on_jukebox_init(JUKEBOX);
    let disks = vec![SongDisk { disk_id: 1, song_id: 30 }, SongDisk { disk_id: 2, song_id: 31 }];
    music.on_jukebox_song_disks(JukeboxSongDisks { max_length: 8, disks });
    assert!(music.events.is_empty());
    music.on_song_info(vec![info(30, "1:7,1")], &mut audio);
    assert_eq!(music.events, [MusicEvent::SongInfoReceived { song_id: 30 }]);
    music.on_song_info(vec![info(31, "1:7,1")], &mut audio);
    assert_eq!(music.events[1..], [MusicEvent::SongInfoReceived { song_id: 31 }, MusicEvent::PlaylistUpdated]);
    assert_eq!(music.playlists.entries().iter().map(|song| song.card.name.as_str()).collect::<Vec<_>>(), ["song 30", "song 31"]);
}

#[test]
fn owned_disks_are_reported_after_their_songs_arrive() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    music.on_song_disk_inventory(vec![SongDisk { disk_id: 70, song_id: 12 }]);
    assert!(music.events.is_empty());
    music.on_song_info(vec![info(12, "1:7,1")], &mut audio);
    assert_eq!(music.events, [MusicEvent::SongInfoReceived { song_id: 12 }, MusicEvent::DisksReceived]);
    music.events.clear();
    music.on_song_disk_inventory(Vec::new());
    assert_eq!(music.events, [MusicEvent::DisksReceived]);
}

#[test]
fn only_songs_the_user_asked_for_report_when_they_start_and_stop() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    ready_song(&mut music, &mut audio, 3, "1:7,8");
    ready_song(&mut music, &mut audio, 4, "1:7,8");
    music.events.clear();
    music.play_song(request(3, SongPriority::RoomPlaylist, 0.0), &mut audio);
    assert!(music.events.is_empty() && music.announced.take().is_some_and(|song| song.name == "song 3"));
    music.play_song(request(4, SongPriority::SongPlay, 0.0), &mut audio);
    music.stop(SongPriority::SongPlay.level(), &mut audio);
    assert_eq!(music.events, [MusicEvent::SongStarted { song_id: 4 }, MusicEvent::SongStopped { song_id: 4 }]);
}

#[test]
fn the_jukebox_list_goes_before_the_sound_machine_until_its_last_furni_leaves() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    music.on_machine_init(MACHINE);
    music.on_machine_start(MACHINE, &mut audio);
    music.on_play_list(play_list(None, 0, &[10]), &mut audio);
    assert_eq!(music.playlists.entries().len(), 1);
    music.on_jukebox_init(JUKEBOX);
    music.on_jukebox_init(JUKEBOX + 100);
    assert!(music.playlists.entries().is_empty());
    music.outgoing.clear();
    music.request_play_list();
    assert_eq!(music.outgoing, [Query::JukeboxPlayList]);
    music.on_jukebox_dispose(JUKEBOX, &mut audio);
    assert!(music.playlists.entries().is_empty());
    music.on_jukebox_dispose(JUKEBOX + 100, &mut audio);
    assert_eq!(music.playlists.status(), Some(PlaylistStatus { playing: true, song_id: 10, position: -1 }));
    music.on_machine_dispose(MACHINE, &mut audio);
    assert_eq!(music.playlists.status(), None);
}

#[test]
fn a_sound_machine_ignores_the_lists_of_others() {
    let (mut music, mut audio) = (Music::default(), Output::headless());
    music.on_machine_init(MACHINE);
    music.on_machine_init(OTHER_MACHINE);
    music.on_machine_start(MACHINE, &mut audio);
    music.on_play_list(play_list(Some(OTHER_MACHINE), 0, &[10]), &mut audio);
    assert!(music.playlists.entries().is_empty());
    music.on_play_list(play_list(Some(MACHINE), 0, &[10]), &mut audio);
    assert_eq!(music.playlists.entries().len(), 1);
    music.on_machine_start(OTHER_MACHINE, &mut audio);
    assert!(music.playlists.entries().is_empty());
    music.on_machine_stop(MACHINE, &mut audio);
    assert_eq!(music.playlists.status().map(|status| status.playing), Some(true));
    music.on_machine_stop(OTHER_MACHINE, &mut audio);
    assert_eq!(music.playlists.status().map(|status| status.playing), Some(false));
}
