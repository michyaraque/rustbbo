choices! {
    /// Something the player turns on and off in the settings of the client.
    ClientSetting {
        /// The pictures wait for the monitor, so that they are not cut when something moves.
        VerticalSync,
        /// The panel with the pictures each second, the times and the memory.
        PerformancePanel,
        /// The client is silent while another window is in front.
        MuteInBackground,
        /// The translator of the chat. The player is asked before a language is downloaded.
        Translator,
        /// With the translator on, what others say is translated.
        TranslateReceived,
        /// With the translator on, what you say is translated.
        TranslateSent,
        /// The camera stays on you as you walk.
        FollowAvatar,
        /// The clicks on a user reach what is behind them.
        ClickThroughAvatars,
    }
}

impl ClientSetting {
    /// Whether it is on now.
    pub fn is_on(self) -> bool {
        Client.is_on(self)
    }

    /// Turns it on while the plugin runs. The player gets their own back when it stops.
    pub fn turn_on(self) {
        Client.set(self, true);
    }

    /// Turns it off while the plugin runs. The player gets their own back when it stops.
    pub fn turn_off(self) {
        Client.set(self, false);
    }

    /// Leaves it as the player has it.
    pub fn reset(self) {
        Client.reset(self);
    }
}

/// The settings of the client. The player keeps theirs, and changing one in its window wins over the plugin.
#[plugin_macros::calls(Client)]
pub trait ClientHost {
    /// Whether a setting is on now. `ClientSetting::FollowAvatar.is_on()` does the same.
    fn is_on(&mut self, setting: ClientSetting) -> bool;

    /// Changes a setting while the plugin runs. `ClientSetting::FollowAvatar.turn_off()` does the same.
    #[while_drawing]
    fn set(&mut self, setting: ClientSetting, is_on: bool);

    /// Leaves a setting as the player has it. `ClientSetting::FollowAvatar.reset()` does the same.
    #[while_drawing]
    fn reset(&mut self, setting: ClientSetting);
}
