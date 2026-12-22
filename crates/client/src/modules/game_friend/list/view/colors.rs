use super::super::model::TabId;

pub(super) const SELECTED_BG: u32 = 4290306812 & 0xFF_FFFF;
pub(super) const FRIEND_TEXT: u32 = 4278190080 & 0xFF_FFFF;

pub(super) fn row_shading(tab: TabId, odd: bool) -> u32 {
    let argb: u32 = match (tab, odd) {
        (TabId::Friends | TabId::Requests, true) => 4294967295,
        (TabId::Friends | TabId::Requests, false) => 4293848814,
        (TabId::Search, true) => 4290164406,
        (TabId::Search, false) => 4288651167,
    };
    argb & 0xFF_FFFF
}

pub(super) fn tab_text_color(highlighted: bool, tab: TabId) -> u32 {
    let argb: u32 = match (highlighted, tab) {
        (true, _) => 4294967295,
        (false, TabId::Friends) => 4278190080,
        (false, TabId::Requests) => 4294375158,
        (false, TabId::Search) => 4293914607,
    };
    argb & 0xFF_FFFF
}

pub(super) fn tab_background(tab: TabId) -> u32 {
    let argb: u32 = match tab {
        TabId::Friends | TabId::Requests => 4294967295,
        TabId::Search => 4290164406,
    };
    argb & 0xFF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_come_from_the_look_and_feel() {
        assert_eq!(SELECTED_BG, 0xB8_E2_FC);
        assert_eq!(row_shading(TabId::Friends, false), 0xEE_EE_EE);
        assert_eq!(tab_text_color(false, TabId::Requests), 0xF6_F6_F6);
    }
}
