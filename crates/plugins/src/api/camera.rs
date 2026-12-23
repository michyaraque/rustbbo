use crate::objects::Tile;

choices! {
    /// How close the room is seen. In all of them every pixel is sharp.
    Zoom {
        /// Half the usual size.
        Half,
        /// The usual size.
        Normal,
        /// Two times the usual size.
        Double,
        /// Four times the usual size.
        Four,
        /// Eight times the usual size.
        Eight,
        /// Sixteen times the usual size.
        Sixteen,
    }
}

choices! {
    /// Something the whole room does for a moment.
    RoomShow {
        /// It turns.
        Spin,
        /// It shakes.
        Shake,
        /// The lights of a disco.
        Disco,
    }
}

impl RoomShow {
    /// Does it now, only for you.
    #[track_caller]
    pub fn play(self) {
        Camera.play(self);
    }
}

/// The view of the room.
#[plugin_macros::calls(Camera)]
pub trait CameraHost {
    /// How close the room is seen now.
    fn zoom(&mut self) -> Zoom;

    /// Moves closer or away.
    #[while_drawing]
    fn set_zoom(&mut self, zoom: Zoom);

    /// Moves to any size: 100 is the usual one, 150 is half more. The pixels are not all equal between two sizes of
    /// `Zoom`.
    #[while_drawing]
    fn set_zoom_percent(&mut self, percent: u32);

    /// Moves the room to the right and down this many pixels. With negative numbers, to the left and up.
    fn move_by(&mut self, right: i32, down: i32);

    /// Puts a tile in the middle of the screen.
    #[while_drawing]
    fn look_at(&mut self, tile: Tile);

    /// Puts it back as when you entered the room.
    #[while_drawing]
    fn reset(&mut self);

    /// Goes with a user, bot or pet of the room. `user.follow()` does the same.
    #[while_drawing]
    fn follow(&mut self, index: i32);

    /// Stops going with somebody.
    #[while_drawing]
    fn stop_following(&mut self);

    /// Turns the room as in a mirror, or back. When the plugin stops it is as it was.
    fn mirror(&mut self);

    /// Whether the room is seen as in a mirror.
    fn is_mirrored(&mut self) -> bool;

    /// Draws at most this many pictures per second while the plugin runs, to spare the computer: `Some(30)`. With nothing,
    /// as many as before. It never draws more than the player chose.
    #[while_drawing]
    fn limit_fps(&mut self, fps: Option<u32>);

    /// Moves or lights the whole room for a moment. `RoomShow::Shake.play()` does the same.
    fn play(&mut self, show: RoomShow);
}
