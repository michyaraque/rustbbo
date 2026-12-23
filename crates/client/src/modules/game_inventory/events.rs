use proto::messages::GetBadgePointLimits;

use super::view::{Click, InventoryView, classify};
use super::{Inventory, NAME};
use crate::host::{ConfirmAction, Ctx, Event, ToolbarIcon};
use crate::modules::game_sound::MusicEvent;

const WHEEL_STEP: i32 = 21;

impl Inventory {
    pub(super) fn event_received(&mut self, ctx: &mut Ctx, event: &Event) {
        self.trading.scam.event(ctx, event);
        match event {
            Event::Authenticated { .. } => ctx.post(&GetBadgePointLimits),
            Event::ClientLink(link) => self.link(ctx, link),
            Event::CollectiblesReloaded => self.load_again(ctx),
            Event::Recycler(event) => self.recycler_event(ctx, event),
            Event::BadgeGranted(badge) => {
                self.receive_badge(ctx, badge.clone());
                self.refresh_badges(ctx);
            }
            &Event::PlaceOwnedItem(item) => self.place_owned(ctx, item),
            &Event::ShowOwnedItem(item) => self.show_owned(ctx, item),
            Event::Toolbar(ToolbarIcon::Inventory) => {
                match self.view.as_ref().filter(|_| self.visible).map(|v| v.window.id()) {
                    Some(id) if ctx.state.ui.hidden_by_others(id) => ctx.state.ui.activate(id),
                    _ => self.toggle(ctx),
                }
                self.popup = None;
            }
            &Event::Click { x, y } => {
                self.place_on_wall(ctx, x, y);
                self.click(ctx, x as i32, y as i32);
            }
            Event::Release { .. } => {
                self.drag = None;
                self.pressed = None;
                self.pets.pressed = None;
                self.bots.pressed = None;
            }
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            &Event::Music(MusicEvent::SongInfoReceived { song_id }) => self.song_received(ctx, song_id),
            &Event::DoubleClick { x, y } => {
                let hit = self.view.as_ref().filter(|_| self.visible).and_then(|v| v.window.hit(x as i32, y as i32));
                match hit.and_then(|p| classify(&p)) {
                    Some(Click::Select(_)) => self.current_action(ctx),
                    Some(Click::Token(_)) => self.offer_token(ctx),
                    Some(Click::TitleBar) => self.view.iter_mut().for_each(InventoryView::shrink),
                    _ => {}
                }
            }
            &Event::Hover { x, y } => {
                self.selling_hover(x as i32, y as i32);
                self.hover_trade_cell(ctx, x as i32, y as i32);
                self.holiday_hover(x as i32, y as i32);
                self.drag_out(ctx, x as i32, y as i32);
                if let Some((_, popup)) = self.popup.as_mut() {
                    popup.hover(x as i32, y as i32, false);
                }
                let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
                if let Some((dx, dy)) = self.drag {
                    view.window.origin = (x as i32 - dx, y as i32 - dy);
                    self.popup = None;
                }
                view.window.hover(x as i32, y as i32, false);
                self.hover_room(x as i32, y as i32);
                self.hover_page(x as i32, y as i32);
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(view) = self.view.as_mut().filter(|_| self.visible) {
                    view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            Event::FurnidataUpdated if self.loaded => self.refresh(ctx),
            &Event::TileClicked { x, y } => self.place_on_tile(ctx, x, y),
            Event::Submit { focus } if focus.owner == NAME && Self::selling_field(focus.field) => ctx.state.focus = None,
            Event::Confirmed(ConfirmAction::PickUpRoomFurni(room_id)) => self.pick_up_room(ctx, *room_id),
            Event::Dismissed(ConfirmAction::PickUpRoomFurni(_)) => self.by_room.dismiss(),
            Event::Confirmed(action) => self.selling_confirmed(ctx, *action, true),
            Event::Dismissed(action) => self.selling_confirmed(ctx, *action, false),
            Event::Submit { focus } if focus.owner == NAME => self.filter_key(ctx, focus, true),
            Event::Cancel { focus } if focus.owner == NAME => self.filter_key(ctx, focus, false),
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.refresh_pets(ctx);
                self.refresh_bots(ctx);
            }
            _ => {}
        }
    }
}
