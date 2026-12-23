use std::rc::Rc;

use ahash::AHashMap;
use proto::messages::SongDisk;

use super::song_card::SongCard;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cue {
    CameraShutter,
    CuckooClock,
    IgCountdown,
    IgLosing,
    IgWinning,
    SwGetSnowball,
    SwHit1,
    SwHit2,
    SwHit3,
    SwMakeSnowball,
    SwMiss,
    SwThrow,
    SwWalk,
    CallForHelp,
    CreditBalance,
    DucketBalance,
    GuideInvitation,
    GuideRequest,
    MessageReceived,
    MessageSent,
    Respect,
}

impl Cue {
    pub fn asset(self) -> &'static str {
        match self {
            Self::CallForHelp => "sound_call_for_help",
            Self::GuideInvitation => "sound_guide_received_invitation",
            Self::GuideRequest => "sound_guide_help_requested",
            Self::MessageReceived => "sound_console_new_message",
            Self::MessageSent => "sound_console_message_sent",
            Self::DucketBalance => "sound_catalogue_duckets",
            Self::CreditBalance => "sound_catalogue_cash",
            Self::Respect => "sound_respect_received",
            Self::CameraShutter => "sound_camera_shutter",
            Self::SwGetSnowball => "HBSTG_snowwar_get_snowball",
            Self::SwHit1 => "HBSTG_snowwar_hit1",
            Self::SwHit2 => "HBSTG_snowwar_hit2",
            Self::SwHit3 => "HBSTG_snowwar_hit3",
            Self::SwMakeSnowball => "HBSTG_snowwar_make_snowball",
            Self::SwMiss => "HBSTG_snowwar_miss",
            Self::SwThrow => "HBSTG_snowwar_throw",
            Self::SwWalk => "HBSTG_snowwar_walk",
            Self::IgCountdown => "HBSTG_ig_countdown",
            Self::IgWinning => "HBSTG_ig_winning",
            Self::IgLosing => "HBSTG_ig_losing",
            Self::CuckooClock => "FURNITURE_cuckoo_clock",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volumes {
    pub generic: f32,
    pub furni: f32,
    pub trax: f32,
    pub samples: f32,
}

impl Default for Volumes {
    fn default() -> Self {
        Self { generic: 0.0, furni: 1.0, trax: 1.0, samples: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeKind {
    Interface,
    Furni,
    Music,
    Samples,
}

impl VolumeKind {
    pub const ALL: [Self; 4] = [Self::Interface, Self::Furni, Self::Music, Self::Samples];
}

impl Volumes {
    pub fn of(&self, kind: VolumeKind) -> f32 {
        match kind {
            VolumeKind::Interface => self.generic,
            VolumeKind::Furni => self.furni,
            VolumeKind::Music => self.trax,
            VolumeKind::Samples => self.samples,
        }
    }

    pub fn of_mut(&mut self, kind: VolumeKind) -> &mut f32 {
        match kind {
            VolumeKind::Interface => &mut self.generic,
            VolumeKind::Furni => &mut self.furni,
            VolumeKind::Music => &mut self.trax,
            VolumeKind::Samples => &mut self.samples,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongPriority {
    RoomPlaylist,
    UserPlaylist,
    SongPlay,
    PurchasePreview,
}

impl SongPriority {
    pub fn level(self) -> i32 {
        match self {
            Self::RoomPlaylist => 0,
            Self::UserPlaylist => 1,
            Self::SongPlay => 2,
            Self::PurchasePreview => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SongRequest {
    pub song_id: i32,
    pub priority: SongPriority,
    pub start: f64,
    pub play_length: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SoundRequest {
    Play(Cue),
    Loop(Cue, u32),
    Stop(Cue),
    SetVolumes(Volumes),
    PreviewVolumes(Volumes),
    /// A volume that is only heard until it is given back: the one of the player stays as it was.
    Lend(VolumeKind, f32),
    GiveBack(VolumeKind, Option<f32>),
    Mute(bool),
    PlaySong(SongRequest),
    RequestSongInfo(i32),
    StopSong(SongPriority),
    ForceNoFadeout(SongPriority),
    RequestUserSongDisks,
    RequestPlayList,
    PreviewSample(i32),
    StopSamplePreview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicEvent {
    SongInfoReceived { song_id: i32 },
    DisksReceived,
    PlaylistUpdated,
    PlaylistFull,
    NowPlaying { song_id: i32, position: i32 },
    SongStarted { song_id: i32 },
    SongStopped { song_id: i32 },
    JukeboxRemoved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub id: i32,
    pub card: Rc<SongCard>,
    pub disk_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playing {
    pub priority: i32,
    pub song_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaylistStatus {
    pub playing: bool,
    pub song_id: i32,
    pub position: i32,
}

#[derive(Debug, Clone, Default)]
pub struct SoundStatus {
    pub volumes: Volumes,
    pub playing: Option<Playing>,
    pub room_playlist: Option<PlaylistStatus>,
    pub playlist: Vec<Song>,
    pub disks: Vec<SongDisk>,
    pub songs: AHashMap<i32, Rc<SongCard>>,
}

impl SoundStatus {
    pub fn song_playing_at(&self, priority: SongPriority) -> Option<i32> {
        self.playing.filter(|playing| playing.priority == priority.level()).map(|playing| playing.song_id)
    }
}
