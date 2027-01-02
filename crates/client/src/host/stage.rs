const INTERFACE: [&str; 30] = [
    "client_graphics_new_lights",
    "client_hints",
    "client_hud",
    "client_stats",
    "client_toolbar",
    "client_update",
    "client_update_entrance",
    "game_campaign",
    "game_club_gift_notification",
    "game_club_promotions",
    "game_friend_bar",
    "game_friend_room_request",
    "game_group_info",
    "game_help_pending",
    "game_help_report_status",
    "game_help_sanctions",
    "game_help_tour",
    "game_help_welcome",
    "game_notifications",
    "game_notifications_new_feature",
    "game_notifications_safety_lock",
    "game_offers",
    "game_offers_rewards",
    "game_purse",
    "game_quests",
    "game_quests_room_competition",
    "game_room_event",
    "game_room_tools",
    "game_talent_citizenship",
    "game_talent_promo",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Whole,
    WithoutInterface,
}

impl Stage {
    pub fn shows(self, module: &str) -> bool {
        self == Self::Whole || !INTERFACE.contains(&module)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum News {
    #[default]
    Told,
    Kept,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;

    #[test]
    fn what_is_left_out_of_a_clean_picture_are_modules_that_exist() {
        let engine = Engine::new(Settings::default(), crate::modules::register);
        let known: Vec<&str> = engine.modules.names().collect();
        let strange: Vec<&str> = INTERFACE.into_iter().filter(|name| !known.contains(name)).collect();
        assert_eq!(strange, [""; 0]);
    }

    #[test]
    fn the_room_and_the_plugins_are_in_a_clean_picture() {
        for module in ["game_room", "game_furni", "game_avatar", "game_chat", "game_infostand", "client_plugins"] {
            assert!(Stage::WithoutInterface.shows(module), "{module}");
        }
        assert!(Stage::Whole.shows("game_purse") && !Stage::WithoutInterface.shows("game_purse"));
    }
}
