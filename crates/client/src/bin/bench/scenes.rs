use client::engine::pick::Target;
use client::host::{Event, FriendListAction, State, ToolbarIcon};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    Room,
    HotelView,
    SnowWar,
}

impl Ready {
    pub fn reached(self, state: &State) -> bool {
        match self {
            Ready::Room => state.room.as_ref().is_some_and(|room| room.is_ready()),
            Ready::HotelView => state.room.is_none() && state.boot.is_some() && !state.loading.visible,
            Ready::SnowWar => state.snow_war.is_running(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Open {
    Icon(ToolbarIcon),
    Link(&'static str),
    Offer(&'static str),
    Unit(i32),
    ChatHistory,
    Friends,
}

impl Open {
    pub fn event(self, state: &State) -> Event {
        match self {
            Open::Icon(icon) => Event::Toolbar(icon),
            Open::Link(link) => Event::ClientLink(link.into()),
            Open::Offer(class) => {
                let furnidata = state.boot.as_ref().map(|boot| &boot.gamedata.furnidata);
                let kind = furnidata.and_then(|furnidata| furnidata.find_floor(class));
                Event::OpenCatalogOffer { offer_id: kind.map_or(0, |kind| kind.offer_id) }
            }
            Open::Unit(index) => Event::Selected(Some(Target::Unit(index))),
            Open::ChatHistory => Event::ToggleChatHistory,
            Open::Friends => Event::FriendList(FriendListAction::Toggle),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Scene {
    pub name: &'static str,
    pub variables: &'static [&'static str],
    pub opened: &'static [Open],
    pub ready: Ready,
}

const FURNI: &str = "demo.pile=300";
const AVATARS: &str = "demo.crowd=100";
const STOCK: &str = "demo.stock=8000";
const INVENTORY: Open = Open::Icon(ToolbarIcon::Inventory);
const CATALOG: Open = Open::Icon(ToolbarIcon::Catalogue);
const NAVIGATOR: Open = Open::Icon(ToolbarIcon::Navigator);

const fn room(name: &'static str, variables: &'static [&'static str], opened: &'static [Open]) -> Scene {
    Scene { name, variables, opened, ready: Ready::Room }
}

pub const SCENES: [Scene; 15] = [
    room("room", &[], &[]),
    room("furni", &[FURNI], &[]),
    room("avatars", &[AVATARS], &[]),
    room("crowded", &[AVATARS, FURNI], &[]),
    room("glow", &["demo.glow=4000"], &[]),
    room("inventory", &[STOCK], &[INVENTORY]),
    room("catalog", &[], &[CATALOG]),
    room("offer", &[], &[Open::Offer("couch_norja")]),
    room("social", &[], &[Open::Friends, Open::ChatHistory, Open::Unit(0)]),
    room("navigator", &[], &[NAVIGATOR]),
    room("windows", &[AVATARS, FURNI, STOCK], &[INVENTORY, CATALOG, NAVIGATOR]),
    room("wired", &["demo.overlays=true", "demo.stack.layers=3"], &[Open::Icon(ToolbarIcon::WiredMenu)]),
    Scene { name: "snowwar", variables: &[], opened: &[Open::Link("demo/snowstorm/teams")], ready: Ready::SnowWar },
    Scene { name: "hotel", variables: &["demo.hotel.view=true"], opened: &[], ready: Ready::HotelView },
    room("idle", &["demo.quiet=true"], &[]),
];
