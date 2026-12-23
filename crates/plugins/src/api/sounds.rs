use serde::{Deserialize, Serialize};

choices! {
    /// A sound of the client.
    Sound {
        /// The shutter of the camera.
        CameraShutter,
        /// The cuckoo clock of the furni.
        CuckooClock,
        /// The countdown before a game.
        GameCountdown,
        /// Losing a game.
        GameLost,
        /// Winning a game.
        GameWon,
        /// Picking up a snowball.
        SnowballPickedUp,
        /// A snowball that hits, first take.
        SnowballHit,
        /// A snowball that hits, second take.
        SnowballHitAgain,
        /// A snowball that hits, third take.
        SnowballHitThird,
        /// Making a snowball.
        SnowballMade,
        /// A snowball that misses.
        SnowballMissed,
        /// Throwing a snowball.
        SnowballThrown,
        /// Steps on the snow.
        StepsOnSnow,
        /// A new call for help, for moderators.
        CallForHelp,
        /// Credits that arrive or are spent.
        Credits,
        /// Duckets that arrive or are spent.
        Duckets,
        /// A guide invites you to their room.
        GuideInvitation,
        /// Somebody asks for a guide.
        GuideRequest,
        /// A message of a friend.
        MessageReceived,
        /// A message sent to a friend.
        MessageSent,
        /// Somebody gave you respect.
        Respect,
    }
}

impl Sound {
    /// Plays it once.
    #[track_caller]
    pub fn play(self) {
        Sounds.play(self);
    }

    /// Stops it, when it is playing.
    #[track_caller]
    pub fn stop(self) {
        Sounds.stop(self);
    }
}

choices! {
    /// What a volume is of.
    Volume {
        /// The sounds of the client.
        Client,
        /// The sounds of the furni.
        Furni,
        /// The music.
        Music,
        /// The sounds others play in the room.
        Samples,
    }
}

impl Volume {
    /// How loud it is, from 0 to 100.
    pub fn percent(self) -> u32 {
        Sounds.volume(self)
    }

    /// Makes it louder or quieter while the plugin runs, from 0 to 100. The player gets theirs back when it stops.
    #[track_caller]
    pub fn set(self, percent: u32) {
        Sounds.set_volume(self, percent);
    }
}

/// A song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    /// Its number.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// Who made it.
    pub author: String,
}

/// The sounds of the client and the music of the room.
#[plugin_macros::calls(Sounds)]
pub trait SoundsHost {
    /// Plays a sound once. `Sound::Respect.play()` does the same.
    fn play(&mut self, sound: Sound);

    /// Stops a sound. `Sound::Respect.stop()` does the same.
    #[while_drawing]
    fn stop(&mut self, sound: Sound);

    /// How loud something is, from 0 to 100. `Volume::Music.percent()` does the same.
    fn volume(&mut self, volume: Volume) -> u32;

    /// Changes how loud something is while the plugin runs, from 0 to 100. `Volume::Music.set(50)` does the same.
    #[while_drawing]
    fn set_volume(&mut self, volume: Volume, percent: u32);

    /// The song that plays in the room.
    fn song(&mut self) -> Option<Song>;
}
