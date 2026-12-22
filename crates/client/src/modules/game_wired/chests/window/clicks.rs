use super::{AUTO_LOCK, CAPACITY_INPUT, ITEM_PREFIX, LOCK, SEARCH_INPUT, WITHDRAW_INPUT};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Info,
    Settings,
    Notifications,
    Upgrade,
    WithdrawAll,
    Deposit,
    Logs,
    Lock,
    AutoLock,
    Input(&'static str),
    Withdraw,
    ClearSearch,
    Item(u32),
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => Click::Close,
            "lock_info_button" => Click::Info,
            "settings_button" => Click::Settings,
            "notification_settings_button" => Click::Notifications,
            "upgrade_capacity_btn" => Click::Upgrade,
            "withdraw_all_btn" => Click::WithdrawAll,
            "start_deposit_btn" => Click::Deposit,
            "view_logs_btn" => Click::Logs,
            "withdraw_btn" => Click::Withdraw,
            "clear_search_button" => Click::ClearSearch,
            LOCK => Click::Lock,
            AUTO_LOCK => Click::AutoLock,
            CAPACITY_INPUT => Click::Input(CAPACITY_INPUT),
            WITHDRAW_INPUT => Click::Input(WITHDRAW_INPUT),
            SEARCH_INPUT => Click::Input(SEARCH_INPUT),
            other => Click::Item(other.strip_prefix(ITEM_PREFIX)?.parse().ok()?),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_resolve_to_chest_actions() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["chest", "footer", "withdraw_all_btn"])), Some(Click::WithdrawAll));
        assert_eq!(classify(&path(&["grid_items", "chest_item_12", "border"])), Some(Click::Item(12)));
        assert_eq!(classify(&path(&["footer", "splitter"])), None);
    }
}
