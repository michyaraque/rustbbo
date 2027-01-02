mod dutch;
mod english;
mod finnish;
mod french;
mod german;
mod italian;
mod portuguese;
mod spanish;
mod turkish;

use plugin_host::Category;
use plugins::permission::Permission;

use crate::modules::game_chat::translate::engine::Language;

#[derive(Debug, PartialEq, Eq)]
pub struct Permissions {
    pub walk: &'static str,
    pub look: &'static str,
    pub speak: &'static str,
    pub chat: &'static str,
    pub users: &'static str,
    pub interact: &'static str,
    pub moderate: &'static str,
    pub room_settings: &'static str,
    pub moderator_alerts: &'static str,
    pub friends: &'static str,
    pub messages: &'static str,
    pub groups: &'static str,
    pub clipboard: &'static str,
    pub inventory: &'static str,
    pub use_inventory: &'static str,
    pub see_trade: &'static str,
    pub trade: &'static str,
    pub purse: &'static str,
    pub shop: &'static str,
    pub navigator: &'static str,
    pub progress: &'static str,
    pub quests: &'static str,
    pub read_clipboard: &'static str,
    pub floor: &'static str,
    pub variables: &'static str,
    pub wired: &'static str,
    pub web: &'static str,
    pub packets: &'static str,
    pub click: &'static str,
    pub furni: &'static str,
    pub travel: &'static str,
    pub automation: &'static str,
    pub assistant: &'static str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Categories {
    pub chat: &'static str,
    pub rooms: &'static str,
    pub building: &'static str,
    pub trading: &'static str,
    pub people: &'static str,
    pub looks: &'static str,
    pub windows: &'static str,
    pub sounds: &'static str,
    pub games: &'static str,
    pub tools: &'static str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub title: &'static str,
    pub installed: &'static str,
    pub installed_count: &'static str,
    pub discover: &'static str,
    pub discover_note: &'static str,
    pub developers: &'static str,
    pub about_title: &'static str,
    pub about_detail: &'static str,
    pub open_folder: &'static str,
    pub add_file: &'static str,
    pub folder_detail: &'static str,
    pub drop_file: &'static str,
    pub from_file: &'static str,
    pub daily: &'static str,
    pub daily_detail: &'static str,
    pub options: &'static str,
    pub developer: &'static str,
    pub developer_detail: &'static str,
    pub no_plugins: &'static str,
    pub no_plugins_detail: &'static str,
    pub see_list: &'static str,
    pub closed: &'static str,
    pub closed_detail: &'static str,
    pub closed_folder: &'static str,
    pub looking: &'static str,
    pub not_loaded: &'static str,
    pub try_again: &'static str,
    pub refresh: &'static str,
    pub nothing_found: &'static str,
    pub empty_list: &'static str,
    pub search: &'static str,
    pub network: &'static str,
    pub not_signed: &'static str,
    pub older: &'static str,
    pub damaged: &'static str,
    pub files: &'static str,
    pub install: &'static str,
    pub installing: &'static str,
    pub is_installed: &'static str,
    pub update: &'static str,
    pub remove: &'static str,
    pub remove_detail: &'static str,
    pub accept: &'static str,
    pub start_again: &'static str,
    pub from: &'static str,
    pub version: &'static str,
    pub news: &'static str,
    pub needs_client: &'static str,
    pub waiting: &'static str,
    pub broken: &'static str,
    pub too_slow: &'static str,
    pub other_version: &'static str,
    pub bad_file: &'static str,
    pub undeclared: &'static str,
    pub repeated: &'static str,
    pub can_do: &'static str,
    pub can_do_new: &'static str,
    pub can_do_nothing: &'static str,
    pub why: &'static str,
    pub internet: &'static str,
    pub web_hosts: &'static str,
    pub web_tells: &'static str,
    pub web_writes: &'static str,
    pub web_deletes: &'static str,
    pub web_signs_in: &'static str,
    pub web_does: &'static str,
    pub web_unexplained: &'static str,
    pub requests: &'static str,
    pub last_request: &'static str,
    pub refused_requests: &'static str,
    pub just_now: &'static str,
    pub minutes_ago: &'static str,
    pub hours_ago: &'static str,
    pub places: &'static str,
    pub press_key: &'static str,
    pub first_key: &'static str,
    pub also_client: &'static str,
    pub also_plugin: &'static str,
    pub lost_to_client: &'static str,
    pub lost_to_plugin: &'static str,
    pub the_client: &'static str,
    pub lost_keys: &'static str,
    pub open: &'static str,
    pub settings: &'static str,
    pub in_bar: &'static str,
    pub load: &'static str,
    pub load_detail: &'static str,
    pub load_none: &'static str,
    pub load_some: &'static str,
    pub load_much: &'static str,
    pub ask_install: &'static str,
    pub ask_update: &'static str,
    pub ask_accept: &'static str,
    pub ask_remove: &'static str,
    pub will_do: &'static str,
    pub will_do_new: &'static str,
    pub will_do_nothing: &'static str,
    pub ask_remove_detail: &'static str,
    pub cancel: &'static str,
    pub turn_on: &'static str,
    pub found_updates: &'static str,
    pub needs_folder: &'static str,
    pub saved: &'static str,
    pub also_command: &'static str,
    pub no_author: &'static str,
    pub back: &'static str,
    pub all_categories: &'static str,
    pub nothing_found_detail: &'static str,
    pub nothing_here: &'static str,
    pub change_key: &'static str,
    pub use_key: &'static str,
    pub use_command: &'static str,
    pub way_bar: &'static str,
    pub use_bar: &'static str,
    pub use_settings: &'static str,
    pub menu_user: &'static str,
    pub menu_me: &'static str,
    pub menu_bot: &'static str,
    pub menu_pet: &'static str,
    pub menu_furni: &'static str,
    pub menu_friend: &'static str,
    pub panel_user: &'static str,
    pub panel_furni: &'static str,
    pub panel_side: &'static str,
    pub panel_pet: &'static str,
    pub panel_bot: &'static str,
    pub fold_bar: &'static str,
    pub turn_bar: &'static str,
    pub panel_page: &'static str,
    pub enlarge: &'static str,
    pub picture_lost: &'static str,
    pub details: &'static str,
    pub new_in: &'static str,
    pub versions: &'static str,
    pub versions_same: &'static str,
    pub versions_older: &'static str,
    pub updated: &'static str,
    pub made_by: &'static str,
    pub signature: &'static str,
    pub visit: &'static str,
    pub ask_leave: &'static str,
    pub leaving: &'static str,
    pub ask_share: &'static str,
    pub sharing: &'static str,
    pub leave: &'static str,
    pub stopped: &'static str,
    pub categories_title: &'static str,
    pub every_plugin: &'static str,
    pub sort_by: &'static str,
    pub newest: &'static str,
    pub by_name: &'static str,
    pub see_plugin: &'static str,
    pub published: &'static str,
    pub size: &'static str,
    pub version_name: &'static str,
    pub attention: &'static str,
    pub on_list: &'static str,
    pub off_list: &'static str,
    pub updates: &'static str,
    pub update_all: &'static str,
    pub news_tab: &'static str,
    pub no_news: &'static str,
    pub clear_filters: &'static str,
    pub still_work: &'static str,
    pub see_installed: &'static str,
    pub in_shop: &'static str,
    pub got: &'static str,
    pub more: &'static str,
    pub no_details: &'static str,
    pub categories: Categories,
    pub permissions: Permissions,
}

impl Texts {
    pub fn category(&self, category: Category) -> &'static str {
        let texts = &self.categories;
        match category {
            Category::Chat => texts.chat,
            Category::Rooms => texts.rooms,
            Category::Building => texts.building,
            Category::Trading => texts.trading,
            Category::People => texts.people,
            Category::Looks => texts.looks,
            Category::Windows => texts.windows,
            Category::Sounds => texts.sounds,
            Category::Games => texts.games,
            Category::Tools => texts.tools,
        }
    }

    pub fn permission(&self, permission: Permission) -> &'static str {
        let texts = &self.permissions;
        match permission {
            Permission::Walk => texts.walk,
            Permission::Look => texts.look,
            Permission::Speak => texts.speak,
            Permission::Chat => texts.chat,
            Permission::Users => texts.users,
            Permission::Interact => texts.interact,
            Permission::Moderate => texts.moderate,
            Permission::RoomSettings => texts.room_settings,
            Permission::ModeratorAlerts => texts.moderator_alerts,
            Permission::Friends => texts.friends,
            Permission::Messages => texts.messages,
            Permission::Groups => texts.groups,
            Permission::Clipboard => texts.clipboard,
            Permission::Inventory => texts.inventory,
            Permission::UseInventory => texts.use_inventory,
            Permission::SeeTrade => texts.see_trade,
            Permission::Trade => texts.trade,
            Permission::Purse => texts.purse,
            Permission::Shop => texts.shop,
            Permission::Navigator => texts.navigator,
            Permission::Progress => texts.progress,
            Permission::Quests => texts.quests,
            Permission::ReadClipboard => texts.read_clipboard,
            Permission::Floor => texts.floor,
            Permission::Wired => texts.wired,
            Permission::ExternalVariables => texts.variables,
            Permission::Web => texts.web,
            Permission::Packets => texts.packets,
            Permission::Click => texts.click,
            Permission::Furni => texts.furni,
            Permission::Travel => texts.travel,
            Permission::Automation => texts.automation,
            Permission::Ai => texts.assistant,
            other => other.description(),
        }
    }
}

pub fn for_language(language: Language) -> &'static Texts {
    match language {
        Language::Spanish => &spanish::TEXTS,
        Language::German => &german::TEXTS,
        Language::French => &french::TEXTS,
        Language::Italian => &italian::TEXTS,
        Language::Portuguese => &portuguese::TEXTS,
        Language::Dutch => &dutch::TEXTS,
        Language::Finnish => &finnish::TEXTS,
        Language::Turkish => &turkish::TEXTS,
        Language::English | Language::Polish | Language::Russian | Language::Swedish => &english::TEXTS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGUAGES: [Language; 9] = [
        Language::English,
        Language::Spanish,
        Language::German,
        Language::French,
        Language::Italian,
        Language::Portuguese,
        Language::Dutch,
        Language::Finnish,
        Language::Turkish,
    ];

    #[test]
    fn every_hotel_reads_it_in_its_own_language() {
        for (index, &language) in LANGUAGES.iter().enumerate() {
            let texts = for_language(language);
            assert!(LANGUAGES[..index].iter().all(|&other| for_language(other) != texts), "{language:?} repeats another one");
            for (text, key) in [
                (texts.nothing_found, "%words%"),
                (texts.from, "%author%"),
                (texts.installed_count, "%on%"),
                (texts.installed_count, "%all%"),
                (texts.version, "%version%"),
                (texts.news, "%version%"),
                (texts.why, "%why%"),
                (texts.web_hosts, "%hosts%"),
                (texts.web_does, "%does%"),
                (texts.requests, "%count%"),
                (texts.last_request, "%host%"),
                (texts.last_request, "%when%"),
                (texts.refused_requests, "%count%"),
                (texts.minutes_ago, "%minutes%"),
                (texts.hours_ago, "%hours%"),
                (texts.use_key, "%key%"),
                (texts.use_command, ":%command%"),
                (texts.use_bar, "%name%"),
                (texts.use_settings, "%name%"),
                (texts.menu_user, "%name%"),
                (texts.menu_me, "%name%"),
                (texts.menu_bot, "%name%"),
                (texts.menu_pet, "%name%"),
                (texts.menu_furni, "%name%"),
                (texts.menu_friend, "%name%"),
                (texts.panel_user, "%name%"),
                (texts.panel_furni, "%name%"),
                (texts.panel_side, "%name%"),
                (texts.panel_pet, "%name%"),
                (texts.panel_bot, "%name%"),
                (texts.panel_page, "%name%"),
                (texts.new_in, "%version%"),
                (texts.leaving, "%name%"),
                (texts.sharing, "%from%"),
                (texts.sharing, "%to%"),
                (texts.stopped, "%name%"),
                (texts.also_plugin, "%name%"),
                (texts.lost_to_plugin, "%name%"),
                (texts.lost_keys, "%name%"),
                (texts.lost_keys, "%holder%"),
                (texts.lost_keys, "%keys%"),
                (texts.load_detail, "%ms%"),
                (texts.ask_install, "%name%"),
                (texts.ask_update, "%name%"),
                (texts.ask_accept, "%name%"),
                (texts.ask_remove, "%name%"),
                (texts.updates, "%count%"),
                (texts.got, "%got%"),
                (texts.got, "%all%"),
            ] {
                assert!(text.contains(key), "{language:?}: {text}");
            }
        }
    }

    #[test]
    fn it_only_uses_marks_that_the_font_draws() {
        for language in LANGUAGES {
            let text = format!("{:?}", for_language(language));
            assert!(!text.contains(['«', '»', '„', '“', '”']), "{language:?}: the font of the client has other drawings in their place");
        }
    }

    #[test]
    fn every_permission_is_told_in_every_language() {
        for &permission in Permission::ALL {
            let spanish = for_language(Language::Spanish).permission(permission);
            assert_ne!(spanish, permission.description(), "write {permission:?} in `Permissions` and in the nine languages");
        }
    }
}
