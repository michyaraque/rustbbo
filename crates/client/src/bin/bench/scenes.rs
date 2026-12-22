use client::host::{Event, State, ToolbarIcon};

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
}

impl Open {
    pub fn event(self) -> Event {
        match self {
            Open::Icon(icon) => Event::Toolbar(icon),
            Open::Link(link) => Event::ClientLink(link.into()),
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

pub const SCENES: [Scene; 12] = [
    room("room", &[], &[]),
    room("furni", &[FURNI], &[]),
    room("avatars", &[AVATARS], &[]),
    room("crowded", &[AVATARS, FURNI], &[]),
    room("inventory", &[STOCK], &[INVENTORY]),
    room("catalog", &[], &[CATALOG]),
    room("navigator", &[], &[NAVIGATOR]),
    room("windows", &[AVATARS, FURNI, STOCK], &[INVENTORY, CATALOG, NAVIGATOR]),
    room("wired", &["demo.overlays=true", "demo.stack.layers=3"], &[Open::Icon(ToolbarIcon::WiredMenu)]),
    Scene { name: "snowwar", variables: &[], opened: &[Open::Link("demo/snowstorm/teams")], ready: Ready::SnowWar },
    Scene { name: "hotel", variables: &["demo.hotel.view=true"], opened: &[], ready: Ready::HotelView },
    room("idle", &["demo.quiet=true"], &[]),
];
