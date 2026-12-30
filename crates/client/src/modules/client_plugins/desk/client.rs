use plugins::api::{ClientHost, ClientSetting};

use super::Desk;
use crate::engine::options::Switch;

fn switch_of(setting: ClientSetting) -> Option<Switch> {
    Some(match setting {
        ClientSetting::VerticalSync => Switch::Vsync,
        ClientSetting::PerformancePanel => Switch::Performance,
        ClientSetting::MuteInBackground => Switch::MuteInBackground,
        ClientSetting::Translator => Switch::Translator,
        ClientSetting::TranslateReceived => Switch::Incoming,
        ClientSetting::TranslateSent => Switch::Outgoing,
        ClientSetting::FollowAvatar => Switch::CameraFollow,
        ClientSetting::ClickThroughAvatars => Switch::ClickThrough,
        _ => return None,
    })
}

impl ClientHost for Desk<'_, '_> {
    fn is_on(&mut self, setting: ClientSetting) -> bool {
        switch_of(setting).is_some_and(|switch| self.ctx.state.is_on(switch))
    }

    fn set(&mut self, setting: ClientSetting, is_on: bool) {
        if let Some(switch) = switch_of(setting) {
            self.kept.loans.set(self.ctx, switch, is_on);
        }
    }

    fn reset(&mut self, setting: ClientSetting) {
        if let Some(switch) = switch_of(setting) {
            self.kept.loans.reset(self.ctx, switch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONLY_THE_PLAYER: [Switch; 4] = [Switch::AvatarVolume, Switch::WiredWarning, Switch::Invites, Switch::KeepPrevious];

    #[test]
    fn a_plugin_reaches_every_switch_of_the_settings_but_those_only_the_player_decides() {
        let known: Vec<Switch> = ClientSetting::ALL.iter().filter_map(|&setting| switch_of(setting)).collect();
        let wanted: Vec<Switch> = Switch::ALL.into_iter().filter(|switch| !ONLY_THE_PLAYER.contains(switch)).collect();
        assert_eq!((known.len(), known), (ClientSetting::ALL.len(), wanted));
    }
}
