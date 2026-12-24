mod alert;
mod event;
mod focus;
mod frame;
mod loading;
mod me;
mod modifiers;
mod net;
mod parts;
mod permissions;
mod placement;
mod screen;
mod settings;
mod state;
mod stats;
mod toolbar;
mod typing;

use framework::{Host, Manifest};

pub use alert::{Alert, AlertKind, AlertLink, ConfirmAction, FRANK, Notice};
pub use event::{CameraOrigin, Event, Flight, FriendListAction, MessengerAction, OptOut, RoomAdExtension};
pub use focus::{Access, Focus, tab_next};
pub use frame::Frame;
pub use loading::Loading;
pub use me::{ChatStyleState, Me};
pub use modifiers::Modifiers;
pub use net::{Link, Net, NetCommand};
pub use permissions::WiredPermissions;
pub use placement::{Insert, Placement, PlacingUnit};
pub use screen::{MAX_ROOM_LEVEL, NORMAL_ROOM_LEVEL, ROOM_ZOOM_SCALES, Screen, Span};
pub use settings::Settings;
pub use state::{Boot, Exit, FurniFilters, State};
pub use parts::{HiddenParts, HudPart, LockedWindow, UnlockedWindows};
pub use stats::{Adapter, Phase, Stats, TOP_MODULES};
pub use toolbar::{HudLayout, ProgressionItem, ToolbarIcon};

pub struct Client;

impl Host for Client {
    type State = State;
    type Event = Event;
    type Output = Frame;

    fn shows(state: &State, module: &Manifest) -> bool {
        (!state.snow_war.takes_screen() || crate::modules::game_snowwar::is_shown_in_game(module.name))
            && !state.hidden_parts.covers(module.name)
    }

    fn hears(state: &State, module: &Manifest, event: &Event) -> bool {
        !event.is_pointer()
            || (!state.snow_war.takes_screen() || crate::modules::game_snowwar::is_touched_in_game(module.name))
                && !state.hidden_parts.covers(module.name)
    }
}

pub type Ctx<'a> = framework::Ctx<'a, Client>;
pub type Modules = framework::Modules<Client>;
