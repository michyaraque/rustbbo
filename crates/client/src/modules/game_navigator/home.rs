use assets::gamedata::Variables;

use crate::session::hotel::HotelStatus;

const DEFAULT_TAB: &str = "navigator.default_tab";
const NEW_IDENTITY_TAB: &str = "new.identity.navigator.default_tab";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tracking {
    pub category: &'static str,
    pub action: &'static str,
}

fn selected_tab(variables: &Variables, hotel: &HotelStatus) -> String {
    variables.get(if hotel.is_new_identity(variables) { NEW_IDENTITY_TAB } else { DEFAULT_TAB }).unwrap_or_default()
}

pub fn tracking(variables: &Variables, hotel: &HotelStatus) -> Option<Tracking> {
    let (category, action) = match selected_tab(variables, hotel).as_str() {
        "official" => ("", "go.official"),
        "me" => ("", "go.me"),
        "events" => ("Events", "go.events"),
        "search" => ("Search", "go.search"),
        "categories" => return None,
        _ => ("", "go.rooms"),
    };
    Some(Tracking { category, action })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_tracking_follows_the_legacy_default_tab() {
        let action = |vars: &str| tracking(&Variables::parse(vars), &HotelStatus::default()).map(|t| (t.category, t.action));
        assert_eq!(action(""), Some(("", "go.rooms")));
        assert_eq!(action("navigator.default_tab=official\n"), Some(("", "go.official")));
        assert_eq!(action("navigator.default_tab=events\n"), Some(("Events", "go.events")));
        assert_eq!(action("navigator.default_tab=categories\n"), None);
        assert_eq!(
            action("navigator.default_tab=me\nnew.identity=1\nnew.identity.navigator.default_tab=search\n"),
            Some(("Search", "go.search"))
        );
    }
}
