mod placement;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BuilderPlaceMessage, BuilderPlacement, BuildersClubFurniCount, BuildersClubPlacementWarning, BuildersClubSubscriptionStatus,
    parse_guest_room_result,
};
use proto::wire::Reader;

use crate::host::{AlertKind, Client, ConfirmAction, Ctx, Event};

const NAME: &str = "game_catalog_builders_club";
const WARNING_TITLE: &str = "${generic.alert.title}";
const WARNING_TEXT: &str = "${room.confirm.hide_room}";

#[derive(Default)]
pub struct BuildersClubModule {
    warning: Option<BuilderPlacement>,
}

impl ModuleDef<Client> for BuildersClubModule {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .describe("Builders Club subscription, furni count and borrowed furni placement")
        .deps(&["game_furni"])
        .autoload(41)
        .packets(&["BuildersClubSubscriptionStatus", "BuildersClubFurniCount", "BuildersClubPlacementWarning", "GetGuestRoomResult"]);
}

pub fn send(ctx: &mut Ctx, placement: BuilderPlacement, confirmed: bool) {
    match placement.place_message(confirmed) {
        BuilderPlaceMessage::Floor(m) => ctx.post(&m),
        BuilderPlaceMessage::Wall(m) => ctx.post(&m),
    }
}

impl Module<Client> for BuildersClubModule {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now = ctx.time();
        match name {
            "BuildersClubSubscriptionStatus" => {
                if let Ok(status) = BuildersClubSubscriptionStatus::parse(r) {
                    ctx.state.builders_club.set_status(status, now);
                }
            }
            "BuildersClubFurniCount" => {
                if let Ok(count) = BuildersClubFurniCount::parse(r) {
                    ctx.state.builders_club.set_furni_count(count.furni_count);
                }
            }
            "BuildersClubPlacementWarning" => {
                let Ok(BuildersClubPlacementWarning(placement)) = BuildersClubPlacementWarning::parse(r) else { return };
                self.warning = Some(placement);
                ctx.emit(Event::Alert(crate::host::Alert {
                    kind: AlertKind::ConfirmThen(ConfirmAction::BuildersClubPlacement),
                    title: WARNING_TITLE.into(),
                    summary: WARNING_TEXT.into(),
                }));
            }
            "GetGuestRoomResult" => {
                let Ok(result) = parse_guest_room_result(r) else { return };
                let current = ctx.state.room.as_ref().map(|v| v.room_id);
                if result.forward || !(result.enter_room || current == Some(result.room.id)) {
                    return;
                }
                let guild = result.room.group.as_ref().is_some_and(|g| g.id != 0);
                ctx.state.builders_club.guild_room = Some((result.room.id, guild));
                ctx.state.builders_club.revision += 1;
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Confirmed(ConfirmAction::BuildersClubPlacement) => {
                if let Some(placement) = self.warning.take() {
                    send(ctx, placement, true);
                }
            }
            Event::Dismissed(ConfirmAction::BuildersClubPlacement) => self.warning = None,
            Event::TileClicked { x, y } => placement::on_tile(ctx, x, y),
            Event::Click { x, y } => placement::on_wall(ctx, x, y),
            Event::RoomEntered { .. } | Event::RoomLeft => ctx.state.builders_club.revision += 1,
            _ => {}
        }
    }
}
