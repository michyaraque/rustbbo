const KICKED: i32 = 4008;
const FRIENDS_ONLY: i32 = -100_003;
const TOKEN_REQUIRED: i32 = -100_005;
const FRIENDS_ONLY_KEY: &str = "notification.room_locked";
const FRIENDS_ONLY_TEXT: &str = "This room is open only to friends of the owner.";

pub fn needs_a_room(code: i32) -> bool {
    code == KICKED
}

pub fn alert_text(code: i32, texts: impl Fn(&str) -> Option<String>) -> Option<String> {
    let key = match code {
        FRIENDS_ONLY => return Some(texts(FRIENDS_ONLY_KEY).unwrap_or_else(|| FRIENDS_ONLY_TEXT.to_owned())),
        KICKED => "room.error.kicked",
        4009 => "navigator.alert.need.to.be.vip",
        4010 => "navigator.alert.invalid_room_name",
        4011 => "navigator.alert.cannot_perm_ban",
        4013 => "navigator.alert.room_in_maintenance",
        TOKEN_REQUIRED => "notification.nft_token_required",
        _ => return None,
    };
    Some(texts(key).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn being_kicked_is_only_told_inside_a_room() {
        assert!(needs_a_room(4008) && !needs_a_room(4009));
        assert_eq!(alert_text(4008, |key| Some(key.to_owned())).as_deref(), Some("room.error.kicked"));
    }

    #[test]
    fn only_the_known_errors_are_told() {
        let echo = |key: &str| Some(key.to_owned());
        assert_eq!(alert_text(4013, echo).as_deref(), Some("navigator.alert.room_in_maintenance"));
        assert_eq!(alert_text(-100_002, echo), None);
        assert_eq!(alert_text(FRIENDS_ONLY, |_| None).as_deref(), Some(FRIENDS_ONLY_TEXT));
        assert_eq!(alert_text(FRIENDS_ONLY, echo).as_deref(), Some(FRIENDS_ONLY_KEY));
    }
}
