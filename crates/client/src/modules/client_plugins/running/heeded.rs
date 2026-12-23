use plugins::events::Event;

/// What a plugin left of an event, or nothing when it goes on as it was. It only says something of what has not happened yet and the
/// client lets it change.
pub fn heeded(before: &Event, answer: Event) -> Option<Event> {
    let is_the_same = before.kind() == answer.kind() && before.kind().can_be_changed();
    let is_heeded = match before {
        _ if !is_the_same => false,
        _ if answer.is_cancelled() => true,
        Event::PacketIn(packet) => !packet.name.is_fixed(),
        Event::PacketOut(packet) => !packet.name.is_fixed(),
        event => !can_only_be_stopped(event),
    };
    is_heeded.then_some(answer)
}

/// Whether a plugin can cancel it, and nothing else that it writes in it counts.
fn can_only_be_stopped(event: &Event) -> bool {
    matches!(
        event,
        Event::Click(_)
            | Event::DoubleClick(_)
            | Event::RightClick(_)
            | Event::KeyPressed(_)
            | Event::UseFurni(_)
            | Event::PlaceFurni(_)
            | Event::PickUpFurni(_)
            | Event::RoomChange(_)
            | Event::PageOpening(_)
            | Event::PollOffered(_)
            | Event::TradeAsked(_)
            | Event::TradeOpened(_)
            | Event::WiredClick(_)
            | Event::Doorbell(_)
            | Event::ModeratorAlert(_)
    )
}
