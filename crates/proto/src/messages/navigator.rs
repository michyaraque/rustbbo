use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const THUMBNAIL: i32 = 1;
const GROUP: i32 = 2;
const ROOM_AD: i32 = 4;
const SHOW_OWNER: i32 = 8;
const ALLOW_PETS: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorMode {
    Open,
    Doorbell,
    Password,
    Invisible,
    NoobsOnly,
    FriendsOnly,
    Other(i32),
}

impl DoorMode {
    pub fn to_wire(self) -> i32 {
        match self {
            Self::Open => 0,
            Self::Doorbell => 1,
            Self::Password => 2,
            Self::Invisible => 3,
            Self::NoobsOnly => 4,
            Self::FriendsOnly => 7,
            Self::Other(v) => v,
        }
    }

    pub fn from_wire(v: i32) -> Self {
        match v {
            0 => Self::Open,
            1 => Self::Doorbell,
            2 => Self::Password,
            3 => Self::Invisible,
            4 => Self::NoobsOnly,
            7 => Self::FriendsOnly,
            other => Self::Other(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomGroup {
    pub id: i32,
    pub name: String,
    pub badge: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomAd {
    pub name: String,
    pub description: String,
    pub expires_in_min: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestRoom {
    pub id: i32,
    pub name: String,
    pub owner_id: i32,
    pub owner_name: String,
    pub door: DoorMode,
    pub users: i32,
    pub max_users: i32,
    pub description: String,
    pub trade_mode: i32,
    pub score: i32,
    pub ranking: i32,
    pub category: i32,
    pub tags: Vec<String>,
    pub thumbnail: Option<String>,
    pub group: Option<RoomGroup>,
    pub ad: Option<RoomAd>,
    pub show_owner: bool,
    pub allow_pets: bool,
}

impl GuestRoom {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, name, owner_id, owner_name) = (r.int()?, r.string()?, r.int()?, r.string()?);
        let (door, users, max_users, description) = (DoorMode::from_wire(r.int()?), r.int()?, r.int()?, r.string()?);
        let (trade_mode, score, ranking, category) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let tags = (0..r.int()?.max(0)).map(|_| r.string()).collect::<WireResult<_>>()?;
        let bits = r.int()?;
        let thumbnail = if bits & THUMBNAIL != 0 { Some(r.string()?) } else { None };
        let group = if bits & GROUP != 0 { Some(RoomGroup { id: r.int()?, name: r.string()?, badge: r.string()? }) } else { None };
        let ad =
            if bits & ROOM_AD != 0 { Some(RoomAd { name: r.string()?, description: r.string()?, expires_in_min: r.int()? }) } else { None };
        Ok(Self {
            id,
            name,
            owner_id,
            owner_name,
            door,
            users,
            max_users,
            description,
            trade_mode,
            score,
            ranking,
            category,
            tags,
            thumbnail,
            group,
            ad,
            show_owner: bits & SHOW_OWNER != 0,
            allow_pets: bits & ALLOW_PETS != 0,
        })
    }
}

impl GuestRoom {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name).int(self.owner_id).str(&self.owner_name).int(self.door.to_wire());
        w.int(self.users).int(self.max_users).str(&self.description).int(self.trade_mode).int(self.score).int(self.ranking);
        w.int(self.category).int(self.tags.len() as i32);
        for tag in &self.tags {
            w.str(tag);
        }
        let flag = |on: bool, bit: i32| if on { bit } else { 0 };
        let bits = flag(self.thumbnail.is_some(), THUMBNAIL)
            | flag(self.group.is_some(), GROUP)
            | flag(self.ad.is_some(), ROOM_AD)
            | flag(self.show_owner, SHOW_OWNER)
            | flag(self.allow_pets, ALLOW_PETS);
        w.int(bits);
        if let Some(t) = &self.thumbnail {
            w.str(t);
        }
        if let Some(g) = &self.group {
            w.int(g.id).str(&g.name).str(&g.badge);
        }
        if let Some(a) = &self.ad {
            w.str(&a.name).str(&a.description).int(a.expires_in_min);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSearch {
    pub id: i32,
    pub code: String,
    pub filter: String,
    pub localization: String,
}

impl SavedSearch {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, code: r.string()?, filter: r.string()?, localization: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopLevelContext {
    pub code: String,
    pub quick_links: Vec<SavedSearch>,
}

pub fn parse_navigator_metadata(r: &mut Reader) -> WireResult<Vec<TopLevelContext>> {
    (0..r.int()?.max(0))
        .map(|_| {
            let code = r.string()?;
            let quick_links = (0..r.int()?.max(0)).map(|_| SavedSearch::parse(r)).collect::<WireResult<_>>()?;
            Ok(TopLevelContext { code, quick_links })
        })
        .collect()
}

pub fn parse_saved_searches(r: &mut Reader) -> WireResult<Vec<SavedSearch>> {
    (0..r.int()?.max(0)).map(|_| SavedSearch::parse(r)).collect()
}

pub fn parse_collapsed_categories(r: &mut Reader) -> WireResult<Vec<String>> {
    (0..r.int()?.max(0)).map(|_| r.string()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockAction {
    None,
    ShowMore,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Rows,
    Tiles,
}

impl ViewMode {
    pub fn to_wire(self) -> i32 {
        match self {
            Self::Rows => 0,
            Self::Tiles => 1,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Rows => Self::Tiles,
            Self::Tiles => Self::Rows,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultBlock {
    pub code: String,
    pub text: String,
    pub action: BlockAction,
    pub force_closed: bool,
    pub view: ViewMode,
    pub rooms: Vec<GuestRoom>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResults {
    pub code: String,
    pub filter: String,
    pub blocks: Vec<ResultBlock>,
}

pub fn parse_search_results(r: &mut Reader) -> WireResult<SearchResults> {
    let (code, filter) = (r.string()?, r.string()?);
    let blocks = (0..r.int()?.max(0))
        .map(|_| {
            let (code, text) = (r.string()?, r.string()?);
            let action = match r.int()? {
                1 => BlockAction::ShowMore,
                2 => BlockAction::Back,
                _ => BlockAction::None,
            };
            let force_closed = r.bool()?;
            let view = if r.int()? == 1 { ViewMode::Tiles } else { ViewMode::Rows };
            let rooms = (0..r.int()?.max(0)).map(|_| GuestRoom::parse(r)).collect::<WireResult<_>>()?;
            Ok(ResultBlock { code, text, action, force_closed, view, rooms })
        })
        .collect::<WireResult<_>>()?;
    Ok(SearchResults { code, filter, blocks })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestRoomResult {
    pub enter_room: bool,
    pub room: GuestRoom,
    pub forward: bool,
    pub staff_pick: bool,
    pub group_member: bool,
    pub all_muted: bool,
    pub moderation: RoomModeration,
    pub can_mute: bool,
    pub flood_sensitivity: i32,
    pub opening_connection: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoomModeration {
    pub who_can_mute: i32,
    pub who_can_kick: i32,
    pub who_can_ban: i32,
}

pub fn parse_guest_room_result(r: &mut Reader) -> WireResult<GuestRoomResult> {
    Ok(GuestRoomResult {
        enter_room: r.bool()?,
        room: GuestRoom::parse(r)?,
        forward: r.bool()?,
        staff_pick: r.bool()?,
        group_member: r.bool()?,
        all_muted: r.bool()?,
        moderation: RoomModeration { who_can_mute: r.int()?, who_can_kick: r.int()?, who_can_ban: r.int()? },
        can_mute: r.bool()?,
        flood_sensitivity: r.int()?,
        opening_connection: r.bool()?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigatorSetSearchCodeViewMode {
    pub code: String,
    pub mode: ViewMode,
}

impl Outgoing for NavigatorSetSearchCodeViewMode {
    const NAME: &'static str = "NavigatorSetSearchCodeViewMode";
    fn write(&self, w: &mut Writer) {
        w.str(&self.code).int(self.mode.to_wire());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NavigatorWindowPreferences {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub left_pane_hidden: bool,
    pub results_mode: i32,
}

impl NavigatorWindowPreferences {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { x: r.int()?, y: r.int()?, width: r.int()?, height: r.int()?, left_pane_hidden: r.bool()?, results_mode: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetNewNavigatorWindowPreferences(pub NavigatorWindowPreferences);

impl Outgoing for SetNewNavigatorWindowPreferences {
    const NAME: &'static str = "SetNewNavigatorWindowPreferences";
    fn write(&self, w: &mut Writer) {
        let p = &self.0;
        w.int(p.x).int(p.y).int(p.width).int(p.height).bool(p.left_pane_hidden).int(p.results_mode);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftedRoom {
    pub flat_id: i32,
    pub area_id: i32,
    pub image: String,
    pub caption: String,
}

pub fn parse_lifted_rooms(r: &mut Reader) -> WireResult<Vec<LiftedRoom>> {
    (0..r.int()?.max(0))
        .map(|_| Ok(LiftedRoom { flat_id: r.int()?, area_id: r.int()?, image: r.string()?, caption: r.string()? }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn window_preferences_round_trip() {
        let prefs = NavigatorWindowPreferences { x: 40, y: 50, width: 425, height: 535, left_pane_hidden: true, results_mode: 0 };
        let data = body(|w| SetNewNavigatorWindowPreferences(prefs).write(w));
        assert_eq!(NavigatorWindowPreferences::parse(&mut Reader::new(&data)).unwrap(), prefs);
    }

    #[test]
    fn lifted_rooms_and_view_mode_follow_the_wire() {
        let data = body(|w| {
            w.int(1).int(7).int(2).str("lift.png").str("Lifted");
        });
        let rooms = parse_lifted_rooms(&mut Reader::new(&data)).unwrap();
        assert_eq!(rooms, vec![LiftedRoom { flat_id: 7, area_id: 2, image: "lift.png".into(), caption: "Lifted".into() }]);
        let data = body(|w| NavigatorSetSearchCodeViewMode { code: "popular".into(), mode: ViewMode::Rows.toggled() }.write(w));
        let mut r = Reader::new(&data);
        assert_eq!((r.string().unwrap(), r.int().unwrap()), ("popular".to_string(), 1));
    }
}

pub const CANT_CONNECT_FULL: i32 = 1;
pub const CANT_CONNECT_QUEUE_ERROR: i32 = 3;
pub const CANT_CONNECT_BANNED: i32 = 4;
pub const CANT_CONNECT_BLOCKED: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlatAccess {
    pub flat_id: i32,
    pub user_name: String,
}

impl FlatAccess {
    pub fn parse_accessible(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { flat_id: r.int()?, user_name: r.string()? })
    }

    pub fn parse_denied(r: &mut Reader) -> WireResult<Self> {
        let flat_id = r.int()?;
        let user_name = if r.remaining() > 0 { r.string()? } else { String::new() };
        Ok(Self { flat_id, user_name })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.flat_id).str(&self.user_name);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CantConnect {
    pub reason: i32,
    pub parameter: String,
}

impl CantConnect {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let reason = r.int()?;
        let parameter = if reason == CANT_CONNECT_QUEUE_ERROR { r.string()? } else { String::new() };
        Ok(Self { reason, parameter })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.reason);
        if self.reason == CANT_CONNECT_QUEUE_ERROR {
            w.str(&self.parameter);
        }
    }
}

#[cfg(test)]
mod access_tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn flat_access_and_cant_connect_follow_the_reference() {
        let a = FlatAccess { flat_id: 4, user_name: "Visitor".into() };
        assert_eq!(FlatAccess::parse_accessible(&mut Reader::new(&body(|w| a.write(w)))).unwrap(), a);
        let b = body(|w| {
            w.int(4);
        });
        assert_eq!(FlatAccess::parse_denied(&mut Reader::new(&b)).unwrap(), FlatAccess { flat_id: 4, user_name: String::new() });
        for c in [CantConnect { reason: CANT_CONNECT_FULL, parameter: String::new() }, CantConnect { reason: CANT_CONNECT_QUEUE_ERROR, parameter: "c".into() }] {
            assert_eq!(CantConnect::parse(&mut Reader::new(&body(|w| c.write(w)))).unwrap(), c);
        }
    }
}
