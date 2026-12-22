use crate::host::{Ctx, Event, Frame, State};
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const VIEW: &str = "nux_noob_room_offer";
const ENABLED: &str = "nux.lobbies.enabled";
const DELAY: &str = "nux.noob.lobby.popup.delay";
const DEFAULT_DELAY: f32 = 70.0;
const ORIGIN: (i32, i32) = (20, 20);
const GO: &str = "btnGo";
const LOBBY: &str = "navigator/goto/predefined_noob_lobby";
const LINK: [&str; 2] = ["nux", "lobbyoffer"];
const SHOW: &str = "show";
const LOG: [&str; 3] = ["NewNavigator", "nux.offer.lobby", "nux.offer.lobby"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Show,
    Hide,
}

pub fn request(link: &str) -> Option<Request> {
    let mut parts = link.split('/');
    let offered = LINK.iter().all(|expected| parts.next() == Some(*expected));
    offered.then(|| if parts.next() == Some(SHOW) { Request::Show } else { Request::Hide })
}

#[derive(Default)]
pub struct Lobby {
    home_room: i32,
    offered_in: Option<f32>,
    panel: Option<Panel>,
}

fn offered(state: &State) -> bool {
    let enabled = state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(ENABLED));
    enabled && state.hotel.newcomer.enters_newcomer_rooms()
}

impl Lobby {
    pub fn set_home(&mut self, room_id: i32) {
        self.home_room = room_id;
    }

    fn hide(&mut self) {
        self.offered_in = None;
        self.panel = None;
    }

    fn show(&mut self, ctx: &mut Ctx) {
        if !offered(ctx.state) {
            return;
        }
        self.hide();
        self.panel = Panel::open(ctx, VIEW, Layer::Window).map(|panel| panel.at(ORIGIN));
        let [category, kind, action] = LOG;
        ctx.send("EventLog", |w| {
            w.str(category).str(kind).str(action).str("").int(0);
        });
    }

    fn started(&mut self, state: &State, room_id: i32) {
        if !offered(state) {
            return;
        }
        if room_id != self.home_room {
            return self.hide();
        }
        let delay = state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(DELAY)).and_then(|delay| delay.trim().parse().ok());
        self.offered_in = Some(delay.unwrap_or(DEFAULT_DELAY));
    }

    pub fn advance(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(left) = self.offered_in.as_mut() else { return };
        *left -= dt;
        if *left <= 0.0 {
            self.offered_in = None;
            self.show(ctx);
        }
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomSessionStarted { room_id } => return self.started(ctx.state, *room_id),
            Event::RoomLeft if offered(ctx.state) => return self.hide(),
            Event::ClientLink(link) => {
                return match request(link) {
                    Some(Request::Show) => self.show(ctx),
                    Some(Request::Hide) => self.hide(),
                    None => {}
                };
            }
            _ => {}
        }
        let Some(path) = self.panel.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) else { return };
        if is_close(&path) {
            self.hide();
        } else if has(&path, GO) {
            ctx.emit(Event::ClientLink(LOBBY.into()));
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(panel) = self.panel.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_shows_or_hides_the_offer() {
        assert_eq!(request("nux/lobbyoffer/show"), Some(Request::Show));
        assert_eq!(request("nux/lobbyoffer/hide"), Some(Request::Hide));
        assert_eq!(request("nux/lobbyoffer"), Some(Request::Hide));
        assert_eq!([request("nux/other/show"), request("navigator/lobbyoffer")], [None, None]);
    }
}
