mod card;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{FriendRequest, GetExtendedProfile};
use proto::wire::Reader;
use ui::window::{Context, Window};

use self::card::{Card, Click};
use crate::content::localization::Params;
use crate::host::{Client, Ctx, Event, Frame, FriendListAction};
use crate::scene::unit_rect::user_rect;
use crate::windows::WindowPainter;

const VIEW: &str = "instant_friend_request";
const FROM: &str = "widget.friendrequest.from";
const PROFILE_TIP: &str = "infostand.profile.link.tooltip";

#[derive(Default)]
pub struct RoomRequests {
    cards: Vec<Card>,
}

impl ModuleDef<Client> for RoomRequests {
    const MANIFEST: Manifest = Manifest::new("game_friend_room_request")
        .views(views::VIEWS)
        .describe("Friend requests over the avatars that sent them")
        .deps(&["game_friend_list", "game_room", "game_avatar"])
        .autoload(41)
        .layer(91)
        .packets(&["NewFriendRequest"]);
}

fn open(ctx: &mut Ctx, request: &FriendRequest) -> Option<Card> {
    let boot = ctx.state.boot.clone()?;
    let texts = &boot.gamedata.texts;
    let text = texts.get(FROM).unwrap_or_default().fill_param("username", &request.requester_name);
    let window = Window::new(ctx.state.instantiate(VIEW)?).in_context(Context::Widgets);
    let mut card = Card::new(request.request_id, request.requester_id(), window, text, &texts.get(PROFILE_TIP).unwrap_or_default());
    crate::windows::autosize(&mut card.window, &boot.content.ui, &mut ctx.state.text);
    Some(card)
}

impl RoomRequests {
    fn remove(&mut self, request_id: i32) {
        self.cards.retain(|card| card.request_id != request_id);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let clicked = self.cards.iter().find_map(|card| Some((card.request_id, card.user_id, card.click(&ctx.state.ui, x, y)?)));
        let Some((request_id, user_id, click)) = clicked else { return };
        match click {
            Click::Accept => ctx.emit(Event::FriendList(FriendListAction::AcceptRequest(request_id))),
            Click::Decline => ctx.emit(Event::FriendList(FriendListAction::DeclineRequest(request_id))),
            Click::Close => {}
            Click::Profile => return ctx.post(&GetExtendedProfile { user_id, open: true }),
        }
        self.remove(request_id);
    }
}

impl Module<Client> for RoomRequests {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if ctx.state.room.is_none() || ctx.state.spectator.is_watching() {
            return;
        }
        match FriendRequest::parse(r) {
            Ok(request) if self.cards.iter().any(|card| card.request_id == request.request_id) => {}
            Ok(request) => self.cards.extend(open(ctx, &request)),
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if self.cards.is_empty() {
            return;
        }
        match *event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } => self.cards.clear(),
            Event::FriendRequestAnswered { id } => self.remove(id),
            Event::Press { x, y } => self.cards.iter_mut().for_each(|card| card.press(&ctx.state.ui, x as i32, y as i32)),
            Event::Release { .. } => self.cards.iter_mut().for_each(Card::release),
            Event::Hover { x, y } => self.cards.iter_mut().for_each(|card| card.hover(&ctx.state.ui, x as i32, y as i32)),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if self.cards.is_empty() {
            return;
        }
        let state = &mut *ctx.state;
        self.cards.retain_mut(|card| match user_rect(state, card.user_id) {
            Some(rect) => {
                card.follow(rect, dt);
                true
            }
            None => false,
        });
        for card in self.cards.iter().filter(|card| !card.is_held()) {
            if state.ui.hidden_by_others(card.window.id()) {
                state.ui.activate(card.window.id());
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.cards.is_empty() {
            return;
        }
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        for card in &mut self.cards {
            painter.window(&mut card.window, &mut state.ui);
        }
    }
}
