use super::ROW_PREFIX;

const TILE_PREFIX: &str = "tile_";
const TRAY_PREFIX: &str = "tray_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    AllSets,
    Owned,
    Favourites,
}

impl Tab {
    pub(super) fn node(self) -> &'static str {
        match self {
            Self::AllSets => "tab_all_sets",
            Self::Owned => "tab_owned",
            Self::Favourites => "tab_favourited",
        }
    }

    fn from_node(name: &str) -> Option<Self> {
        [Self::AllSets, Self::Owned, Self::Favourites].into_iter().find(|t| t.node() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TileRef {
    Set(usize),
    Tray(usize, usize),
}

impl TileRef {
    pub(super) fn name(self) -> String {
        match self {
            Self::Set(i) => format!("{TILE_PREFIX}{i}"),
            Self::Tray(g, i) => format!("{TRAY_PREFIX}{g}_{i}"),
        }
    }

    fn parse(name: &str) -> Option<Self> {
        if let Some(i) = name.strip_prefix(TILE_PREFIX) {
            return i.parse().ok().map(Self::Set);
        }
        let (g, i) = name.strip_prefix(TRAY_PREFIX)?.split_once('_')?;
        Some(Self::Tray(g.parse().ok()?, i.parse().ok()?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hover {
    Tile(TileRef),
    Row(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Click {
    Close,
    Tab(Tab),
    Row(i32),
    Tile(TileRef),
    PopupAction,
    PopupBuy,
    RewardClaim,
    RewardBuy,
}

pub(super) fn classify(path: &[String]) -> Option<Click> {
    for name in path.iter().rev() {
        let name = name.as_str();
        let click = match name {
            "header_button_close" => Some(Click::Close),
            "habbicon_popup_action_button" => Some(Click::PopupAction),
            "habbicon_popup_buy_button" => Some(Click::PopupBuy),
            "reward_action_button" => Some(Click::RewardClaim),
            "reward_buy_button" => Some(Click::RewardBuy),
            _ => Tab::from_node(name)
                .map(Click::Tab)
                .or_else(|| TileRef::parse(name).map(Click::Tile))
                .or_else(|| name.strip_prefix(ROW_PREFIX).and_then(|id| id.parse().ok()).map(Click::Row)),
        };
        if click.is_some() {
            return click;
        }
    }
    None
}

pub(super) fn hover_of(path: &[String]) -> Option<Hover> {
    path.iter().rev().find_map(|n| {
        TileRef::parse(n).map(Hover::Tile).or_else(|| n.strip_prefix(ROW_PREFIX).and_then(|id| id.parse().ok()).map(Hover::Row))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_map_tiles_rows_and_tabs() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["HabbiconHub", "set_grid", "tile_3", "tile_3_bitmap"])), Some(Click::Tile(TileRef::Set(3))));
        assert_eq!(classify(&path(&["x", "group_1", "tray_1_4"])), Some(Click::Tile(TileRef::Tray(1, 4))));
        assert_eq!(classify(&path(&["x", "set_rail_list", "set_row_12", "set_row_title"])), Some(Click::Row(12)));
        assert_eq!(classify(&path(&["x", "tab_context", "tab_owned"])), Some(Click::Tab(Tab::Owned)));
        assert_eq!(classify(&path(&["x", "habbicon_popup_bottom_bar", "habbicon_popup_buy_button"])), Some(Click::PopupBuy));
        assert_eq!(classify(&path(&["x", "set_icon_3"])), None);
    }
}
