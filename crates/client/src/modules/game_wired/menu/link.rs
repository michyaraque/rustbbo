use proto::messages::{INSPECTION_TYPE_FURNI, INSPECTION_TYPE_USER};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabId {
    Monitor,
    Overview,
    Inspection,
    Chests,
    Settings,
    Info,
}

impl TabId {
    pub const ALL: [TabId; 6] = [Self::Monitor, Self::Overview, Self::Inspection, Self::Chests, Self::Settings, Self::Info];

    pub fn key(self) -> &'static str {
        match self {
            Self::Monitor => "monitor",
            Self::Overview => "variable_overview",
            Self::Inspection => "inspection",
            Self::Chests => "chests",
            Self::Settings => "settings",
            Self::Info => "info",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }

    pub fn enabled(self) -> bool {
        self != Self::Info
    }

    pub fn button(self) -> String {
        format!("top_view_{}_button", self.key())
    }

    pub fn container(self) -> String {
        format!("{}_container", self.key())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    InspectFurni(i32),
    InspectUser(i32),
    Variable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuLink {
    Toggle,
    SwitchPlayTest,
    Open { tab: Option<String>, route: Option<Route> },
    Logs,
}

const PREFIX: &str = "wiredmenu/";

impl MenuLink {
    pub fn parse(link: &str) -> Option<Self> {
        if !link.starts_with(PREFIX) {
            return None;
        }
        let parts: Vec<&str> = link.split('/').collect();
        match parts.get(1).copied() {
            Some("open") => {
                let tab = parts.get(2).map(|t| t.to_string());
                let route = match parts.get(2).and_then(|t| TabId::from_key(t)) {
                    Some(TabId::Inspection) if parts.len() >= 5 => {
                        let id = js_parse_int(parts[4]);
                        match parts[3] {
                            t if t == INSPECTION_TYPE_FURNI.to_string() => Some(Route::InspectFurni(id)),
                            t if t == INSPECTION_TYPE_USER.to_string() => Some(Route::InspectUser(id)),
                            _ => None,
                        }
                    }
                    Some(TabId::Overview) if parts.len() >= 4 => Some(Route::Variable(parts[3].to_string())),
                    _ => None,
                };
                Some(Self::Open { tab, route })
            }
            Some("logs") => Some(Self::Logs),
            _ => None,
        }
    }
}

fn js_parse_int(text: &str) -> i32 {
    let t = text.trim_start();
    let (sign, digits) = match t.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, t.strip_prefix('+').unwrap_or(t)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse::<i64>().map_or(0, |n| (sign * n) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_route_to_tabs_objects_and_variables() {
        assert_eq!(MenuLink::parse("wiredmenu/open"), Some(MenuLink::Open { tab: None, route: None }));
        assert_eq!(
            MenuLink::parse("wiredmenu/open/inspection/0/12"),
            Some(MenuLink::Open { tab: Some("inspection".into()), route: Some(Route::InspectFurni(12)) })
        );
        assert_eq!(
            MenuLink::parse("wiredmenu/open/inspection/1/3"),
            Some(MenuLink::Open { tab: Some("inspection".into()), route: Some(Route::InspectUser(3)) })
        );
        assert_eq!(
            MenuLink::parse("wiredmenu/open/variable_overview/@event.reason"),
            Some(MenuLink::Open { tab: Some("variable_overview".into()), route: Some(Route::Variable("@event.reason".into())) })
        );
        assert_eq!(MenuLink::parse("wiredmenu/logs"), Some(MenuLink::Logs));
        assert_eq!(MenuLink::parse("wiredmenu/other"), None);
        assert_eq!(MenuLink::parse("navigator/open"), None);
    }

    #[test]
    fn tab_names_follow_the_layout() {
        assert_eq!(TabId::Overview.button(), "top_view_variable_overview_button");
        assert_eq!(TabId::Chests.container(), "chests_container");
        assert_eq!(TabId::from_key("settings"), Some(TabId::Settings));
    }
}
