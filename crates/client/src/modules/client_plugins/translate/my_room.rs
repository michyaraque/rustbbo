use plugins::api::{BannedUser, RightsHolder};
use plugins::events::{Event, RoomBans, RoomRightsList};
use proto::messages::RoomUsers;
use proto::wire::Reader;

pub fn read_rights(body: &[u8]) -> Option<(i32, Event)> {
    let RoomUsers { room_id, users } = RoomUsers::parse(&mut Reader::new(body)).ok()?;
    let users = users.into_iter().map(|user| RightsHolder { id: user.id, name: user.name }).collect();
    Some((room_id, RoomRightsList { room: room_id, users }.into()))
}

pub fn read_bans(body: &[u8]) -> Option<(i32, Event)> {
    let RoomUsers { room_id, users } = RoomUsers::parse(&mut Reader::new(body)).ok()?;
    let users = users.into_iter().map(|user| BannedUser { id: user.id, name: user.name }).collect();
    Some((room_id, RoomBans { room: room_id, users }.into()))
}
