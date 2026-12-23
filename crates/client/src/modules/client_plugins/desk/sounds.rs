use plugins::api::{Song, Sound, SoundsHost, Volume};
use plugins::events::EventKind;

use super::{Desk, Wish};
use crate::host::Event;
use crate::modules::game_sound::{Cue, SoundRequest, SoundStatus, VolumeKind};

const LOUDEST: f32 = 100.0;

pub fn cue(sound: Sound) -> Option<Cue> {
    Some(match sound {
        Sound::CameraShutter => Cue::CameraShutter,
        Sound::CuckooClock => Cue::CuckooClock,
        Sound::GameCountdown => Cue::IgCountdown,
        Sound::GameLost => Cue::IgLosing,
        Sound::GameWon => Cue::IgWinning,
        Sound::SnowballPickedUp => Cue::SwGetSnowball,
        Sound::SnowballHit => Cue::SwHit1,
        Sound::SnowballHitAgain => Cue::SwHit2,
        Sound::SnowballHitThird => Cue::SwHit3,
        Sound::SnowballMade => Cue::SwMakeSnowball,
        Sound::SnowballMissed => Cue::SwMiss,
        Sound::SnowballThrown => Cue::SwThrow,
        Sound::StepsOnSnow => Cue::SwWalk,
        Sound::CallForHelp => Cue::CallForHelp,
        Sound::Credits => Cue::CreditBalance,
        Sound::Duckets => Cue::DucketBalance,
        Sound::GuideInvitation => Cue::GuideInvitation,
        Sound::GuideRequest => Cue::GuideRequest,
        Sound::MessageReceived => Cue::MessageReceived,
        Sound::MessageSent => Cue::MessageSent,
        Sound::Respect => Cue::Respect,
        _ => return None,
    })
}

pub fn sound(cue: Cue) -> Sound {
    match cue {
        Cue::CameraShutter => Sound::CameraShutter,
        Cue::CuckooClock => Sound::CuckooClock,
        Cue::IgCountdown => Sound::GameCountdown,
        Cue::IgLosing => Sound::GameLost,
        Cue::IgWinning => Sound::GameWon,
        Cue::SwGetSnowball => Sound::SnowballPickedUp,
        Cue::SwHit1 => Sound::SnowballHit,
        Cue::SwHit2 => Sound::SnowballHitAgain,
        Cue::SwHit3 => Sound::SnowballHitThird,
        Cue::SwMakeSnowball => Sound::SnowballMade,
        Cue::SwMiss => Sound::SnowballMissed,
        Cue::SwThrow => Sound::SnowballThrown,
        Cue::SwWalk => Sound::StepsOnSnow,
        Cue::CallForHelp => Sound::CallForHelp,
        Cue::CreditBalance => Sound::Credits,
        Cue::DucketBalance => Sound::Duckets,
        Cue::GuideInvitation => Sound::GuideInvitation,
        Cue::GuideRequest => Sound::GuideRequest,
        Cue::MessageReceived => Sound::MessageReceived,
        Cue::MessageSent => Sound::MessageSent,
        Cue::Respect => Sound::Respect,
    }
}

pub fn song(status: &SoundStatus, id: i32) -> Option<Song> {
    status.songs.get(&id).map(|card| Song { id, name: card.name.clone(), author: card.creator.clone() })
}

fn kind_of(volume: Volume) -> VolumeKind {
    match volume {
        Volume::Furni => VolumeKind::Furni,
        Volume::Music => VolumeKind::Music,
        Volume::Samples => VolumeKind::Samples,
        _ => VolumeKind::Interface,
    }
}

impl SoundsHost for Desk<'_, '_> {
    fn play(&mut self, sound: Sound) {
        if let Some(cue) = cue(sound) {
            self.wishes.push(Wish::Untold(EventKind::Sound));
            self.ctx.emit(Event::Sound(SoundRequest::Play(cue)));
        }
    }

    fn stop(&mut self, sound: Sound) {
        if let Some(cue) = cue(sound) {
            self.ctx.emit(Event::Sound(SoundRequest::Stop(cue)));
        }
    }

    fn volume(&mut self, volume: Volume) -> u32 {
        (self.ctx.state.sound.volumes.of(kind_of(volume)) * LOUDEST).round() as u32
    }

    fn set_volume(&mut self, volume: Volume, percent: u32) {
        let level = (percent as f32 / LOUDEST).min(1.0);
        self.kept.loans.hear_at(self.ctx, kind_of(volume), level);
    }

    fn song(&mut self) -> Option<Song> {
        let status = &self.ctx.state.sound;
        song(status, status.playing?.song_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_one_of_the_client() {
        for &sound in Sound::ALL {
            assert_eq!(cue(sound).map(super::sound), Some(sound));
        }
    }
}
