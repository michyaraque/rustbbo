use std::path::PathBuf;
use std::sync::Arc;

use assets::gamedata::Gamedata;
use framework::Host;
use proto::protocol::Protocol;
use proto::session::Credentials;
use render::{DrawList, TexRect};

use crate::content::ClientContent;
use crate::engine::assets::AssetStore;
use crate::engine::net::Endpoint;
use crate::engine::text::TextCache;
use crate::modules::game_avatar::Units;
use crate::modules::game_room::RoomView;
use crate::view::Painter;

pub struct Client;

impl Host for Client {
    type State = State;
    type Event = Event;
    type Output = Frame;
}

pub type Ctx<'a> = framework::Ctx<'a, Client>;
pub type Modules = framework::Modules<Client>;

#[derive(Debug, Clone)]
pub enum Event {
    Connected,
    Authenticated { account_id: i32 },
    Disconnected { reason: String },
    LocalServer { url: String },
    Click { x: f32, y: f32 },
    Hover { x: f32, y: f32 },
    Wheel { steps: i32 },
    Zoom { level: i32 },
    Drag { dx: f32, dy: f32 },
    Text(String),
    RoomEntered { room_id: i32 },
    TileClicked { x: i32, y: i32 },
}

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub ticket: Option<String>,
    pub hotel: Option<String>,
    pub gamedata: String,
    pub client_assets: String,
    pub demo: bool,
    pub cache_dir: Option<PathBuf>,
}

pub enum NetCommand {
    Connect { endpoint: Endpoint, protocol: Arc<Protocol>, credentials: Credentials },
    Disconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    #[default]
    Offline,
    Connecting,
    Handshaking,
    Online,
}

#[derive(Default)]
pub struct Net {
    pub commands: Vec<NetCommand>,
    pub link: Link,
    pub account_id: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub zoom: u32,
    pub room_zoom: u32,
    pub white: TexRect,
    pub camera: [f32; 2],
}

impl Default for Screen {
    fn default() -> Self {
        Self { width: 0, height: 0, zoom: 1, room_zoom: 1, white: TexRect::default(), camera: [0.0, 0.0] }
    }
}

impl Screen {
    pub fn center(&self) -> [f32; 2] {
        [((self.width / 2) as f32 + self.camera[0]).round(), ((self.height / 2) as f32 + self.camera[1]).round()]
    }

    pub fn room_point(&self, x: f32, y: f32) -> (f64, f64) {
        let c = self.center();
        let z = self.room_zoom.max(1) as f32;
        (((x - c[0]) / z) as f64, ((y - c[1]) / z) as f64)
    }

    pub fn logical(&self, physical: (f32, f32)) -> (f32, f32) {
        let z = self.zoom.max(1) as f32;
        ((physical.0 / z).floor(), (physical.1 / z).floor())
    }
}

#[derive(Clone)]
pub struct Boot {
    pub protocol: Arc<Protocol>,
    pub gamedata: Arc<Gamedata>,
    pub content: Arc<ClientContent>,
}

pub struct State {
    pub settings: Settings,
    pub net: Net,
    pub screen: Screen,
    pub assets: AssetStore,
    pub boot: Option<Boot>,
    pub local_server: Option<String>,
    pub room: Option<RoomView>,
    pub units: Units,
    pub text: TextCache,
    pub input: String,
    pub stats: Stats,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Stats {
    pub fps: f32,
    pub quads: usize,
    pub draw_calls: usize,
    pub atlas_bytes: u64,
    pub atlas_pages: usize,
}

#[derive(Default)]
pub struct Frame {
    pub painter: Painter,
    pub overlay: DrawList,
}

impl Frame {
    pub fn clear(&mut self) {
        self.painter.clear();
        self.overlay.clear();
    }
}
