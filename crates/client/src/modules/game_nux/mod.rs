mod gifts;
mod lobby;
pub mod onboarding;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetNewUserGifts, NavigatorSettings, PhoneCollection, SetPhoneNumberVerificationStatus, parse_new_user_gifts};
use proto::wire::Reader;

use self::gifts::Gifts;
use self::lobby::Lobby;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};
use crate::windows::view_panel::{Layer, Panel, has};

const NAME: &str = "game_nux";
const GIFT_OFFER: &str = "NewUserExperienceGiftOffer";
const NAVIGATOR_SETTINGS: &str = "NavigatorSettings";
const WELCOME_VIEW: &str = "nux_offer_old_user";
const CLOSE: &str = "header_button_close";
const SKIP: &str = "btnSkip";
const VERIFY: &str = "btnGo";

#[derive(Default)]
pub struct NewUsers {
    gifts: Option<Gifts>,
    lobby: Lobby,
    welcome_gifts: Option<Panel>,
}

impl ModuleDef<Client> for NewUsers {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Windows for new users: gift selection, the offer of a room with other newcomers and the gifts of returning users")
        .deps(&["game_session"])
        .autoload(43)
        .packets(&["NewUserExperienceNotComplete", "NewUserExperienceGiftOffer", "NavigatorSettings"])
        .layer(113);
}

impl NewUsers {
    fn offer_welcome_gifts(&mut self, ctx: &mut Ctx) {
        self.welcome_gifts = Panel::open(ctx, WELCOME_VIEW, Layer::Window).map(Panel::centred);
        if let Some(panel) = self.welcome_gifts.as_mut() {
            panel.show(CLOSE, false);
        }
    }

    fn welcome_click(&mut self, ctx: &mut Ctx, path: &[String]) {
        if has(path, VERIFY) {
            ctx.post(&SetPhoneNumberVerificationStatus(PhoneCollection::NonExisting));
            self.welcome_gifts = None;
        } else if has(path, SKIP) {
            ctx.emit(Event::Alert(Alert {
                kind: AlertKind::ConfirmThen(ConfirmAction::RefuseWelcomeGifts),
                title: "${phone.number.never.again.confirm.title}".into(),
                summary: "${phone.number.never.again.confirm.text}".into(),
            }));
        }
    }
}

impl Module<Client> for NewUsers {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            NAVIGATOR_SETTINGS => {
                if let Ok(settings) = NavigatorSettings::parse(r) {
                    self.lobby.set_home(settings.home_room);
                }
            }
            GIFT_OFFER => match parse_new_user_gifts(r) {
                Ok(steps) => self.gifts = Some(Gifts::open(ctx, steps)),
                Err(e) => log::warn!("{name}: {e}"),
            },
            _ => self.offer_welcome_gifts(ctx),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if matches!(event, Event::Confirmed(ConfirmAction::RefuseWelcomeGifts)) {
            self.welcome_gifts = None;
            return ctx.post(&SetPhoneNumberVerificationStatus(PhoneCollection::NeverAgain));
        }
        self.lobby.event(ctx, event);
        if let Some(choices) = self.gifts.as_mut().and_then(|gifts| gifts.event(ctx, event)) {
            self.gifts = None;
            ctx.post(&GetNewUserGifts(choices));
        }
        if let Some(path) = self.welcome_gifts.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) {
            self.welcome_click(ctx, &path);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.lobby.advance(ctx, dt);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.lobby.draw(ctx, frame);
        if let Some(panel) = self.welcome_gifts.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
        if let Some(gifts) = self.gifts.as_mut() {
            gifts.draw(ctx, frame);
        }
    }
}
