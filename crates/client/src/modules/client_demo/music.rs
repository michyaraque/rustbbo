use platform::clock::{Duration, Instant};

use assets::gamedata::Furnidata;
use proto::messages::{
    AddJukeboxDisk, GetOfficialSongId, JukeboxSongDisks, NowPlaying, OfficialSongId, RemoveJukeboxDisk, SongDisk, SongInfo, parse_song_ids,
    write_song_infos, write_user_song_disks,
};
use proto::wire::Reader;

use super::room::{DemoRoom, Furni, Sink};

pub const FURNI: &[(&str, i32, i32, f64, i32, &str)] =
    &[("soundblock", 10, 8, 0.0, 2, "0"), ("soundblock_breakbeat", 5, 11, 2.0, 2, "0")];

const FULL_VOLUME: i32 = 100;
const CHAT_STYLE: i32 = 1;
const ROOM_TOOLS_OPEN: i32 = 2;
const MS_PER_BAR: i32 = 1995;
const JUKEBOX_SLOTS: usize = 8;
const JUKEBOX: (&str, i32, i32) = ("jukebox*1", 9, 5);
pub const SONG_DISK: &str = "song_disk";
const PLACED_DISK: (i32, i32) = (11, 5);
const FIRST_PLAYLIST: [usize; 2] = [0, 1];
const OFFICIAL_CODE: &str = "demo_tune";
const SILENCE: i32 = -1;
pub const MUSIC: &str = "demo.music";

struct DemoSong {
    id: i32,
    disk: i32,
    name: &'static str,
    creator: &'static str,
    bars: i32,
    data: &'static str,
}

const SONGS: [DemoSong; 12] = [
    DemoSong { id: 9001, disk: 501, name: "Lobby Groove", creator: "Demo", bars: 8, data: "1:4,8:2:1,8:3:2,4;0,2;3,2:4:0,4;9,4" },
    DemoSong { id: 9002, disk: 502, name: "Night Shift", creator: "Demo", bars: 8, data: "1:6,4;8,4:2:7,8" },
    DemoSong { id: 9003, disk: 503, name: "Paper Boats", creator: "Alma", bars: 6, data: "1:5,6:2:9,2;0,4" },
    DemoSong { id: 9004, disk: 504, name: "A Rather Long Song Title", creator: "Ruth", bars: 4, data: "1:2,4:3:1,4" },
    DemoSong { id: 9005, disk: 505, name: "Rooftop", creator: "Nico", bars: 4, data: "1:9,4" },
    DemoSong { id: 9006, disk: 506, name: "Neon Rain", creator: "Vera", bars: 6, data: "1:3,2;4,4:4:8,6" },
    DemoSong { id: 9007, disk: 507, name: "Slow Train", creator: "Demo", bars: 4, data: "2:7,4" },
    DemoSong { id: 9008, disk: 508, name: "Pinball", creator: "Alma", bars: 4, data: "1:8,2;6,2" },
    DemoSong { id: 9009, disk: 509, name: "Marble Hall", creator: "Ruth", bars: 4, data: "3:4,4" },
    DemoSong { id: 9010, disk: 510, name: "Sunday", creator: "Nico", bars: 4, data: "1:1,4:2:2,4" },
    DemoSong { id: 9011, disk: 511, name: "Echo", creator: "Vera", bars: 4, data: "4:5,4" },
    DemoSong { id: 9012, disk: 512, name: "Last Bus Home", creator: "Demo", bars: 4, data: "1:7,4:4:3,4" },
];

impl DemoSong {
    fn length(&self) -> i32 {
        self.bars * MS_PER_BAR
    }

    fn info(&self) -> SongInfo {
        SongInfo {
            id: self.id,
            code: String::new(),
            name: self.name.into(),
            data: self.data.into(),
            length: self.length(),
            creator: self.creator.into(),
        }
    }

    fn disk(&self) -> SongDisk {
        SongDisk { disk_id: self.disk, song_id: self.id }
    }
}

pub fn song_of(item: i32) -> i32 {
    SONGS[item.rem_euclid(SONGS.len() as i32) as usize].id
}

pub fn disks() -> impl Iterator<Item = (&'static str, String)> {
    let numbered = SONGS.iter().take(3).map(|song| (song.name, song.id.to_string()));
    numbered.chain(std::iter::once(("Official tune", OFFICIAL_CODE.to_string())))
}

impl DemoRoom {
    pub fn with_music(mut self, furnidata: &Furnidata) -> Self {
        let (class, x, y) = JUKEBOX;
        if let Some(kind) = furnidata.find_floor(class) {
            self.furni.push(Furni::of(kind, x, y, 0.0, 2, "1"));
            self.jukebox = self.find(kind.id);
        }
        if let Some(kind) = furnidata.find_floor(SONG_DISK) {
            let mut disk = Furni::of(kind, PLACED_DISK.0, PLACED_DISK.1, 0.0, 0, "0");
            disk.extra = SONGS[2].id;
            self.furni.push(disk);
            super::stock::crowd_with(&mut self.stock, kind, 2);
        }
        self
    }
}

pub struct DemoMusic {
    started: Instant,
    playlist: Vec<usize>,
    playing: bool,
}

impl Default for DemoMusic {
    fn default() -> Self {
        Self { started: Instant::now(), playlist: FIRST_PLAYLIST.to_vec(), playing: true }
    }
}

impl DemoMusic {
    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "GetSoundSettings"
                | "GetNowPlaying"
                | "GetSongInfo"
                | "GetJukeboxPlayList"
                | "GetUserSongDisks"
                | "AddJukeboxDisk"
                | "RemoveJukeboxDisk"
                | "GetOfficialSongId"
        )
    }

    pub fn reply(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetSoundSettings" => out.send("AccountPreferences", |w| {
                w.int(FULL_VOLUME).int(FULL_VOLUME).int(FULL_VOLUME);
                w.bool(false).bool(false).bool(false).int(ROOM_TOOLS_OPEN).int(CHAT_STYLE);
                w.bool(false).bool(false).bool(false).int(0).bool(false);
            }),
            "GetNowPlaying" => out.send("NowPlaying", |w| self.now_playing().write(w)),
            "GetSongInfo" => {
                let ids = parse_song_ids(r).unwrap_or_default();
                let songs: Vec<SongInfo> = SONGS.iter().filter(|s| ids.contains(&s.id)).map(DemoSong::info).collect();
                out.send("TraxSongInfo", |w| write_song_infos(w, &songs))
            }
            "GetJukeboxPlayList" => self.send_playlist(out),
            "GetUserSongDisks" => self.send_disks(out),
            "AddJukeboxDisk" => {
                let Ok(AddJukeboxDisk { disk_id, slot }) = AddJukeboxDisk::parse(r) else { return Ok(()) };
                self.add(out, disk_id, slot)
            }
            "RemoveJukeboxDisk" => {
                let slot = RemoveJukeboxDisk::parse(r).ok().and_then(|disk| usize::try_from(disk.slot).ok());
                let Some(slot) = slot.filter(|&slot| slot < self.playlist.len()) else { return Ok(()) };
                self.playlist.remove(slot);
                self.restart(0);
                self.send_playlist(out)?;
                self.send_disks(out)?;
                out.send("NowPlaying", |w| self.now_playing().write(w))
            }
            "GetOfficialSongId" => {
                let Ok(GetOfficialSongId { code }) = GetOfficialSongId::parse(r) else { return Ok(()) };
                let song_id = if code == OFFICIAL_CODE { SONGS[3].id } else { SILENCE };
                out.send("OfficialSongId", |w| OfficialSongId { code, song_id }.write(w))
            }
            _ => Ok(()),
        }
    }

    fn add(&mut self, out: &mut impl Sink, disk_id: i32, slot: i32) -> Result<(), String> {
        if self.playlist.len() >= JUKEBOX_SLOTS {
            return out.send("JukeboxPlayListFull", |_| {});
        }
        let song = SONGS.iter().position(|song| song.disk == disk_id).filter(|song| !self.playlist.contains(song));
        let Some(song) = song else { return Ok(()) };
        let slot = usize::try_from(slot).unwrap_or(0).min(self.playlist.len());
        self.playlist.insert(slot, song);
        self.send_playlist(out)?;
        self.send_disks(out)
    }

    pub fn use_jukebox(&mut self, out: &mut impl Sink, room: &mut DemoRoom, id: i32, position: i32) -> Result<(), String> {
        let Ok(position) = usize::try_from(position) else { return Ok(()) };
        self.playing = !self.playing && !self.playlist.is_empty();
        self.restart(position);
        room.set_state(id, if self.playing { "1" } else { "0" });
        room.send_data(out, id)?;
        out.send("NowPlaying", |w| self.now_playing().write(w))
    }

    fn restart(&mut self, position: usize) {
        let before: i32 = self.playlist.iter().take(position).map(|&song| SONGS[song].length()).sum();
        let now = Instant::now();
        self.started = now.checked_sub(Duration::from_millis(before.max(0) as u64)).unwrap_or(now);
    }

    fn send_playlist(&self, out: &mut impl Sink) -> Result<(), String> {
        let disks = self.playlist.iter().map(|&song| SONGS[song].disk()).collect();
        out.send("JukeboxSongDisks", |w| JukeboxSongDisks { max_length: JUKEBOX_SLOTS as i32, disks }.write(w))
    }

    fn send_disks(&self, out: &mut impl Sink) -> Result<(), String> {
        let owned = SONGS.iter().enumerate().filter(|(index, _)| !self.playlist.contains(index));
        let disks: Vec<SongDisk> = owned.map(|(_, song)| song.disk()).collect();
        out.send("UserSongDisksInventory", |w| write_user_song_disks(w, &disks))
    }

    fn now_playing(&self) -> NowPlaying {
        let total: i32 = self.playlist.iter().map(|&song| SONGS[song].length()).sum();
        if !self.playing || total == 0 {
            return NowPlaying {
                current_song_id: SILENCE,
                current_position: SILENCE,
                next_song_id: SILENCE,
                next_position: SILENCE,
                sync_count: 0,
            };
        }
        let mut at = (self.started.elapsed().as_millis() % total as u128) as i32;
        let mut current = 0;
        while at >= SONGS[self.playlist[current]].length() {
            at -= SONGS[self.playlist[current]].length();
            current += 1;
        }
        let next = (current + 1) % self.playlist.len();
        NowPlaying {
            current_song_id: SONGS[self.playlist[current]].id,
            current_position: current as i32,
            next_song_id: SONGS[self.playlist[next]].id,
            next_position: next as i32,
            sync_count: at,
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::write_song_ids;

    use super::*;

    fn ids_request(ids: &[i32]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut w = proto::wire::Writer::begin(&mut bytes, 0);
        write_song_ids(&mut w, ids);
        w.finish();
        bytes[6..].to_vec()
    }

    #[test]
    fn now_playing_starts_with_the_first_song() {
        let music = DemoMusic::default();
        let now = music.now_playing();
        assert_eq!(now.current_song_id, SONGS[0].id);
        assert_eq!(now.next_song_id, SONGS[1].id);
        assert!(now.sync_count < SONGS[0].length());
    }

    #[test]
    fn song_info_answers_only_known_ids() {
        let bytes = ids_request(&[9002, 7]);
        let ids = parse_song_ids(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(ids, vec![9002, 7]);
        let songs: Vec<i32> = SONGS.iter().filter(|s| ids.contains(&s.id)).map(|s| s.id).collect();
        assert_eq!(songs, vec![9002]);
    }

    #[test]
    fn an_emptied_playlist_falls_silent() {
        let music = DemoMusic { playlist: Vec::new(), ..DemoMusic::default() };
        assert_eq!(music.now_playing().current_song_id, SILENCE);
    }

    #[test]
    fn playing_can_start_at_any_song() {
        let mut music = DemoMusic::default();
        music.restart(1);
        assert_eq!(music.now_playing().current_position, 1);
    }
}
