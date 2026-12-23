mod entering;
mod layout;
mod placed;
mod walking;
mod wired_dialogs;

use std::collections::VecDeque;

use assets::gamedata::{FurniType, Furnidata};
use proto::messages::{FurnitureLabel, LABEL_DEFAULT_COLOR, LABEL_VISIBILITY_EVERYONE, WiredUiConfiguration};
use proto::wire::Writer;
use room::heightmap::FloorMap;

use self::entering::LABEL_ID;
use self::layout::{FURNI, WALL};
use self::walking::Posture;

pub(super) use self::entering::{UnitSpec, unit};
pub(super) use self::layout::DOOR;
pub use self::layout::{DOORBELL, MODEL, OVERLAYS};
pub(super) use self::placed::Furni;
pub(super) use self::walking::direction;
pub use self::wired_dialogs::{WIRED_UI, WIRED_UI_CONFIG};

pub trait Sink {
    fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String>;
}

#[derive(Clone)]
pub struct DemoRoom {
    pub(super) map: FloorMap,
    pub(super) model: String,
    pub(super) crowd: super::crowd::DemoCrowd,
    pub(super) quiet: bool,
    pub(super) furni: Vec<Furni>,
    pub(super) stock: Vec<super::stock::Stocked>,
    pub(super) worn_sets: Vec<i32>,
    pub(super) wall: Vec<(i32, String, String)>,
    pub(super) photo: Option<FurniType>,
    pub(super) wired: super::wired::DemoWired,
    label: FurnitureLabel,
    pub(super) overlays: bool,
    wired_ui: Option<WiredUiConfiguration>,
    pub wired_ui_config: Option<WiredUiConfiguration>,
    pub(super) doorbell: bool,
    pub(super) spectator: bool,
    pub(super) badges: usize,
    pub(super) shop_silence: usize,
    pub(super) moderator: bool,
    me: (i32, i32),
    facing: i32,
    posture: Posture,
    path: VecDeque<(i32, i32)>,
    arriving: bool,
    sign: Option<i32>,
    rollers: super::rollers::DemoRollers,
    pub(super) chests: super::chests::DemoChests,
    pub(super) presents: super::presents::DemoPresents,
    pub(super) dialogs: super::furni_dialogs::DemoFurniDialogs,
    pub(super) activities: super::furni_activities::DemoFurniActivities,
    pub(super) guest: super::furni_dialogs::Guest,
    pub(super) garden: super::garden::DemoGarden,
    pub(super) jukebox: Option<i32>,
    pub(super) showcase: super::showcase::Showcase,
    pub(super) rockets: Vec<i32>,
}

impl DemoRoom {
    pub fn new(furnidata: &Furnidata) -> Self {
        let mut furni: Vec<Furni> = FURNI
            .iter()
            .chain(super::music::FURNI)
            .filter_map(|&(class, x, y, z, dir, state)| Some(Furni::of(furnidata.find_floor(class)?, x, y, z, dir, state)))
            .chain(super::special::floor(furnidata))
            .chain(super::rollers::furni(furnidata))
            .collect();
        let mut wired = super::wired::DemoWired::place(furnidata, &mut furni);
        super::room_selectors::place(furnidata, &mut wired);
        super::wired_groups::place(furnidata, &mut wired);
        furni.extend(super::chests::floor(furnidata));
        let wall = WALL
            .iter()
            .filter_map(|&(class, at, state)| furnidata.find_wall(class).map(|f| (f.id, at.to_string(), state.to_string())))
            .chain(super::special::wall(furnidata))
            .chain(super::stickies::wall(furnidata))
            .chain(super::camera::wall(furnidata))
            .collect();
        let stock = super::stock::initial(furnidata);
        let mut room = Self {
            map: FloorMap::parse(MODEL, false, -1),
            model: MODEL.into(),
            crowd: Default::default(),
            quiet: false,
            furni,
            label: FurnitureLabel {
                furniture_id: LABEL_ID,
                text: "-- DEMO --\r'Wired label'\r\rLabels keep the line breaks of the client that wrote them and wrap long lines at the bubble's widest size.\rdemo.example/labels/a-very-long-address-without-any-spaces".into(),
                bubble_color: LABEL_DEFAULT_COLOR,
                visibility: LABEL_VISIBILITY_EVERYONE,
                always_open: false,
            },
            overlays: false,
            wired_ui: None,
            wired_ui_config: None,
            doorbell: false,
            spectator: false,
            badges: 0,
            shop_silence: 0,
            moderator: false,
            stock,
            worn_sets: super::collectibles::worn_sets(furnidata),
            wall,
            photo: furnidata.find_wall(super::camera::PHOTO_CLASS).cloned(),
            wired,
            me: DOOR,
            facing: 2,
            posture: Posture::Stand,
            path: VecDeque::new(),
            arriving: false,
            sign: None,
            rollers: Default::default(),
            chests: Default::default(),
            presents: Default::default(),
            dialogs: Default::default(),
            activities: Default::default(),
            guest: super::furni_dialogs::Guest::Owner,
            garden: Default::default(),
            jukebox: None,
            showcase: Default::default(),
            rockets: Vec::new(),
        };
        room.chests = super::chests::DemoChests::new(furnidata, &mut room);
        room
    }

    pub(super) fn floor(&self, x: i32, y: i32) -> f64 {
        self.map.get(x, y).max(0) as f64
    }

    pub(super) fn send_data(&self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(f) = self.furni.get(Self::index(id)) else { return Ok(()) };
        out.send("ObjectDataUpdate", |w| {
            w.str(&id.to_string());
            f.stuff.write(w, &f.state);
        })
    }

    /// Alma answers when she is spoken to. It says whether the hotel understood a line that is a command.
    pub fn reply(&mut self, text: &str, out: &mut impl Sink) -> Result<Understood, String> {
        if text.trim() == MARKUP_COMMAND {
            out.send("Chat", |w| {
                w.int(1).str(MARKUP_SAMPLE).int(0).int(NOTIFICATION_STYLE).int(0).int(0);
            })?;
            return Ok(Understood::Yes);
        }
        if let Some((style, text)) = text.strip_prefix(BUBBLE_COMMAND).and_then(|rest| rest.split_once(' '))
            && let Ok(style) = style.parse::<i32>()
        {
            out.send("Chat", |w| {
                w.int(1).str(text).int(0).int(style).int(0).int(0);
            })?;
            return Ok(Understood::Yes);
        }
        if text.trim_start().starts_with(':') {
            return Ok(Understood::No);
        }
        if text.to_lowercase().contains(ALMA) {
            out.send("Chat", |w| {
                w.int(ALMA_INDEX).str(ANSWER).int(0).int(2).int(0).int(0);
            })?;
        }
        Ok(Understood::Yes)
    }
}

/// Whether the demo hotel knows what a line asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Understood {
    Yes,
    No,
}

const ALMA: &str = "alma";
const ALMA_INDEX: i32 = 2;
const ANSWER: &str = "hi! nice to see you";
const BUBBLE_COMMAND: &str = ":bubble ";
const MARKUP_COMMAND: &str = ":markup";
const NOTIFICATION_STYLE: i32 = 34;
const MARKUP_SAMPLE: &str = "A [red][b]red token[/b][/red] is not ready yet.\rA [blue][b]blue token[/b][/blue] is waiting,\rand a [green]green one[/green] is done!";
