mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::GuideTicket;
use proto::wire::Reader;

use super::panel::{Layer, Panel, has, is_close};
use super::{is_new_identity, track_event};
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::notification::HelpRequest;

const VIEW: &str = "welcome_tour_popup";
const ENABLED: &str = "guide.help.new.user.tour.enabled";
const DELAY: &str = "guide.help.new.user.tour.popup.delay";
const DEFAULT_DELAY: f32 = 30.0;
const TRACKING_CATEGORY: &str = "Help";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Accept,
    Refuse,
    Dismiss,
}

impl Click {
    fn of(path: &[String]) -> Option<Self> {
        if is_close(path) {
            Some(Self::Dismiss)
        } else if has(path, "take_tour") {
            Some(Self::Accept)
        } else {
            has(path, "refuse_tour").then_some(Self::Refuse)
        }
    }

    const fn action(self) -> &'static str {
        match self {
            Self::Accept => "tour.new_user.accept",
            Self::Refuse => "tour.new_user.cancel",
            Self::Dismiss => "tour.new_user.dismiss",
        }
    }
}

#[derive(Default)]
pub struct TourPopup {
    panel: Option<Panel>,
    waiting: Option<f32>,
    delay: f32,
    opened: bool,
    shown_at: f64,
}

impl ModuleDef<Client> for TourPopup {
    const MANIFEST: Manifest = Manifest::new("game_help_tour")
        .views(views::VIEWS)
        .describe("Hotel tour offered to new users")
        .deps(&["game_help"])
        .autoload(40)
        .packets(&["RoomEntryInfo"])
        .layer(98);
}

fn track(ctx: &mut Ctx, action: &str, extra: i32) {
    track_event(ctx, [TRACKING_CATEGORY, "", action, ""], extra);
}

impl TourPopup {
    fn open(&mut self, ctx: &mut Ctx) {
        self.opened = true;
        self.shown_at = ctx.time();
        track(ctx, "tour.new_user.show", (self.delay * 1000.0) as i32);
        self.panel = Panel::open(ctx, VIEW, Layer::Window).map(Panel::raised);
    }
}

impl Module<Client> for TourPopup {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, _: &mut Reader) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let variables = &boot.gamedata.variables;
        let new_identity = is_new_identity(variables);
        if self.opened || !variables.boolean(ENABLED) || !new_identity || ctx.state.hotel.newcomer.enters_newcomer_rooms() {
            return;
        }
        self.delay = variables.get(DELAY).and_then(|delay| delay.trim().parse().ok()).unwrap_or(DEFAULT_DELAY);
        self.waiting.get_or_insert(self.delay);
        track(ctx, "tour.new_user.create", (self.delay * 1000.0) as i32);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(click) = self.panel.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)).and_then(|path| Click::of(&path))
        else {
            return;
        };
        if click == Click::Accept {
            ctx.emit(Event::Help(HelpRequest::Guide(GuideTicket::NewUserTour)));
        }
        track(ctx, click.action(), (self.shown_at - ctx.time()) as i32);
        self.panel = None;
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(left) = self.waiting.as_mut() else { return };
        *left -= dt;
        if *left <= 0.0 {
            self.waiting = None;
            self.open(ctx);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(panel) = self.panel.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_is_not_the_same_as_refusing() {
        let path = |name: &str| vec![String::new(), name.to_owned()];
        assert_eq!(Click::of(&path("header_button_close")).map(Click::action), Some("tour.new_user.dismiss"));
        assert_eq!(Click::of(&path("refuse_tour")).map(Click::action), Some("tour.new_user.cancel"));
        assert_eq!(Click::of(&path("take_tour")), Some(Click::Accept));
        assert_eq!(Click::of(&path("")), None);
    }
}
