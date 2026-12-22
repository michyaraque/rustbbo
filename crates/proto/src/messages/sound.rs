use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongInfo {
    pub id: i32,
    pub code: String,
    pub name: String,
    pub data: String,
    pub length: i32,
    pub creator: String,
}

impl SongInfo {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.code).str(&self.name).str(&self.data).int(self.length).str(&self.creator);
    }
}

pub fn parse_song_infos(r: &mut Reader) -> WireResult<Vec<SongInfo>> {
    (0..r.int()?.max(0))
        .map(|_| {
            Ok(SongInfo { id: r.int()?, code: r.string()?, name: r.string()?, data: r.string()?, length: r.int()?, creator: r.string()? })
        })
        .collect()
}

pub fn write_song_infos(w: &mut Writer, songs: &[SongInfo]) {
    w.int(songs.len() as i32);
    for s in songs {
        s.write(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongDisk {
    pub disk_id: i32,
    pub song_id: i32,
}

fn unique_disks(r: &mut Reader) -> WireResult<Vec<SongDisk>> {
    let mut disks: Vec<SongDisk> = Vec::new();
    for _ in 0..r.int()?.max(0) {
        let disk = SongDisk { disk_id: r.int()?, song_id: r.int()? };
        if !disks.iter().any(|d| d.disk_id == disk.disk_id) {
            disks.push(disk);
        }
    }
    Ok(disks)
}

fn write_disks(w: &mut Writer, disks: &[SongDisk]) {
    w.int(disks.len() as i32);
    for d in disks {
        w.int(d.disk_id).int(d.song_id);
    }
}

pub fn parse_user_song_disks(r: &mut Reader) -> WireResult<Vec<SongDisk>> {
    unique_disks(r)
}

pub fn write_user_song_disks(w: &mut Writer, disks: &[SongDisk]) {
    write_disks(w, disks);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JukeboxSongDisks {
    pub max_length: i32,
    pub disks: Vec<SongDisk>,
}

impl JukeboxSongDisks {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { max_length: r.int()?, disks: unique_disks(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.max_length);
        write_disks(w, &self.disks);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NowPlaying {
    pub current_song_id: i32,
    pub current_position: i32,
    pub next_song_id: i32,
    pub next_position: i32,
    pub sync_count: i32,
}

impl NowPlaying {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            current_song_id: r.int()?,
            current_position: r.int()?,
            next_song_id: r.int()?,
            next_position: r.int()?,
            sync_count: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.current_song_id).int(self.current_position).int(self.next_song_id).int(self.next_position).int(self.sync_count);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayListEntry {
    pub id: i32,
    pub length: i32,
    pub name: String,
    pub creator: String,
}

impl PlayListEntry {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, length: r.int()?, name: r.string()?, creator: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.length).str(&self.name).str(&self.creator);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayList {
    pub sync_count: i32,
    pub entries: Vec<PlayListEntry>,
    pub furni_id: Option<i32>,
}

impl PlayList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let sync_count = r.int()?;
        let entries = (0..r.int()?.max(0)).map(|_| PlayListEntry::parse(r)).collect::<WireResult<_>>()?;
        let furni_id = if r.remaining() >= 4 { Some(r.int()?).filter(|&id| id != -1) } else { None };
        Ok(Self { sync_count, entries, furni_id })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.sync_count).int(self.entries.len() as i32);
        for e in &self.entries {
            e.write(w);
        }
        if let Some(id) = self.furni_id {
            w.int(id);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundSettings {
    pub trax: i32,
    pub furni: i32,
    pub ui: i32,
    pub samples: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaySoundSample {
    pub room_id: i32,
    pub sample_id: i32,
}

impl PlaySoundSample {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, sample_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.sample_id);
    }
}

impl SoundSettings {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.ui).int(self.furni).int(self.trax).int(self.samples);
    }

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (ui, furni, trax, samples) = (r.int()?, r.int()?, r.int()?, r.int()?);
        Ok(Self { trax, furni, ui, samples })
    }
}

pub fn write_song_ids(w: &mut Writer, ids: &[i32]) {
    w.int(ids.len() as i32);
    for &id in ids {
        w.int(id);
    }
}

pub fn parse_song_ids(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddJukeboxDisk {
    pub disk_id: i32,
    pub slot: i32,
}

impl AddJukeboxDisk {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { disk_id: r.int()?, slot: r.int()? })
    }
}

impl Outgoing for AddJukeboxDisk {
    const NAME: &'static str = "AddJukeboxDisk";

    fn write(&self, w: &mut Writer) {
        w.int(self.disk_id).int(self.slot);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoveJukeboxDisk {
    pub slot: i32,
}

impl RemoveJukeboxDisk {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { slot: r.int()? })
    }
}

impl Outgoing for RemoveJukeboxDisk {
    const NAME: &'static str = "RemoveJukeboxDisk";

    fn write(&self, w: &mut Writer) {
        w.int(self.slot);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetOfficialSongId {
    pub code: String,
}

impl GetOfficialSongId {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { code: r.string()? })
    }
}

impl Outgoing for GetOfficialSongId {
    const NAME: &'static str = "GetOfficialSongId";

    fn write(&self, w: &mut Writer) {
        w.str(&self.code);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficialSongId {
    pub code: String,
    pub song_id: i32,
}

impl OfficialSongId {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { code: r.string()?, song_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.code).int(self.song_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn song_info_reads_the_reference_field_order() {
        let b = body(|w| {
            w.int(1).int(40).str("code").str("Night Bus").str("1:10,4").int(16000).str("someone");
        });
        let songs = parse_song_infos(&mut Reader::new(&b)).unwrap();
        assert_eq!(songs[0].name, "Night Bus");
        assert_eq!(songs[0].data, "1:10,4");
        assert_eq!((songs[0].id, songs[0].length), (40, 16000));
        assert_eq!(songs[0].creator, "someone");
        let again = body(|w| write_song_infos(w, &songs));
        assert_eq!(again, b);
    }

    #[test]
    fn disks_keep_the_first_entry_per_disk_id() {
        let b = body(|w| {
            w.int(9).int(3).int(1).int(40).int(2).int(41).int(1).int(42);
        });
        let parsed = JukeboxSongDisks::parse(&mut Reader::new(&b)).unwrap();
        assert_eq!(parsed.max_length, 9);
        assert_eq!(parsed.disks, vec![SongDisk { disk_id: 1, song_id: 40 }, SongDisk { disk_id: 2, song_id: 41 }]);
    }

    #[test]
    fn playlist_and_now_playing_round_trip() {
        let mut list = PlayList {
            furni_id: None,
            sync_count: 1500,
            entries: vec![PlayListEntry { id: 7, length: 30000, name: "Tide".into(), creator: "maker".into() }],
        };
        let b = body(|w| list.write(w));
        assert_eq!(PlayList::parse(&mut Reader::new(&b)).unwrap(), list);
        list.furni_id = Some(12);
        let b = body(|w| list.write(w));
        assert_eq!(PlayList::parse(&mut Reader::new(&b)).unwrap(), list);
        let now = NowPlaying { current_song_id: 7, current_position: 0, next_song_id: -1, next_position: -1, sync_count: 250 };
        let b = body(|w| now.write(w));
        assert_eq!(NowPlaying::parse(&mut Reader::new(&b)).unwrap(), now);
    }

    #[test]
    fn sound_settings_are_written_ui_furni_trax() {
        let b = body(|w| SoundSettings { trax: 10, furni: 20, ui: 30, samples: 40 }.write(w));
        assert_eq!(
            b,
            body(|w| {
                w.int(30).int(20).int(10).int(40);
            })
        );
    }

    #[test]
    fn jukebox_changes_carry_the_disk_and_its_slot() {
        let add = AddJukeboxDisk { disk_id: 70, slot: 3 };
        assert_eq!(AddJukeboxDisk::parse(&mut Reader::new(&body(|w| add.write(w)))), Ok(add));
        let remove = RemoveJukeboxDisk { slot: 2 };
        assert_eq!(RemoveJukeboxDisk::parse(&mut Reader::new(&body(|w| remove.write(w)))), Ok(remove));
    }

    #[test]
    fn official_songs_are_looked_up_by_their_code() {
        let ask = GetOfficialSongId { code: "demo_tune".into() };
        assert_eq!(GetOfficialSongId::parse(&mut Reader::new(&body(|w| ask.write(w)))), Ok(ask));
        let answer = OfficialSongId { code: "demo_tune".into(), song_id: 41 };
        assert_eq!(OfficialSongId::parse(&mut Reader::new(&body(|w| answer.write(w)))), Ok(answer));
    }
}
