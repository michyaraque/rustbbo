use plugins::api::PetOrder;
use plugins::events::{Event, PetCare, PetOrders};
use proto::messages::{PetCommands, PetInfo};
use proto::wire::Reader;

use crate::modules::client_plugins::people::count;

/// The number of each order in the messages and in the texts of the hotel.
const ORDERS: &[(i32, PetOrder)] = &[
    (0, PetOrder::Free),
    (1, PetOrder::Sit),
    (2, PetOrder::Down),
    (3, PetOrder::Here),
    (4, PetOrder::Beg),
    (5, PetOrder::PlayDead),
    (6, PetOrder::Stay),
    (7, PetOrder::Follow),
    (8, PetOrder::Stand),
    (9, PetOrder::Jump),
    (10, PetOrder::Speak),
    (11, PetOrder::Play),
    (12, PetOrder::Silent),
    (13, PetOrder::Nest),
    (14, PetOrder::Drink),
    (15, PetOrder::FollowLeft),
    (16, PetOrder::FollowRight),
    (17, PetOrder::PlayFootball),
    (18, PetOrder::ComeHere),
    (19, PetOrder::Bounce),
    (20, PetOrder::Flat),
    (21, PetOrder::Dance),
    (22, PetOrder::Spin),
    (23, PetOrder::SwitchTv),
    (24, PetOrder::MoveForward),
    (25, PetOrder::TurnLeft),
    (26, PetOrder::TurnRight),
    (27, PetOrder::Relax),
    (28, PetOrder::Croak),
    (29, PetOrder::Dip),
    (30, PetOrder::Wave),
    (31, PetOrder::Mambo),
    (32, PetOrder::HighJump),
    (33, PetOrder::ChickenDance),
    (34, PetOrder::TripleJump),
    (35, PetOrder::SpreadWings),
    (36, PetOrder::BreatheFire),
    (37, PetOrder::Hang),
    (38, PetOrder::Torch),
    (40, PetOrder::Swing),
    (41, PetOrder::Roll),
    (42, PetOrder::RingOfFire),
    (43, PetOrder::Eat),
    (44, PetOrder::WagTail),
    (45, PetOrder::Count),
];

pub fn order_number(order: PetOrder) -> i32 {
    ORDERS.iter().find(|(_, known)| *known == order).map_or(0, |(number, _)| *number)
}

fn orders(numbers: impl IntoIterator<Item = i32>) -> Vec<PetOrder> {
    numbers.into_iter().filter_map(|number| ORDERS.iter().find(|(known, _)| *known == number).map(|(_, order)| *order)).collect()
}

pub fn read_care(body: &[u8]) -> Option<(i32, Event)> {
    let found = PetInfo::parse(&mut Reader::new(body)).ok()?;
    let care = PetCare {
        id: found.pet_id,
        name: found.name,
        owner: found.owner_id,
        owner_name: found.owner_name,
        level: count(found.level),
        most_level: count(found.max_level),
        experience: count(found.experience),
        next_level: count(found.experience_required),
        energy: count(found.energy),
        most_energy: count(found.max_energy),
        nutrition: count(found.nutrition),
        most_nutrition: count(found.max_nutrition),
        scratches: count(found.respect),
        days: count(found.age),
    };
    Some((care.id, care.into()))
}

pub fn read_orders(body: &[u8]) -> Option<(i32, Event)> {
    let PetCommands { pet_id, all, enabled } = PetCommands::parse(&mut Reader::new(body)).ok()?;
    let to_learn = orders(all.into_iter().filter(|number| !enabled.contains(number)));
    Some((pet_id, PetOrders { id: pet_id, known: orders(enabled), to_learn }.into()))
}

#[cfg(test)]
mod tests {
    use super::super::body_of;
    use super::*;

    #[test]
    fn every_order_has_its_number() {
        for &order in PetOrder::ALL {
            assert!(ORDERS.iter().any(|(_, known)| *known == order), "{order:?} is not in the table");
        }
        assert_eq!((order_number(PetOrder::Sit), order_number(PetOrder::Swing), order_number(PetOrder::Count)), (1, 40, 45));
    }

    #[test]
    fn the_orders_it_does_not_know_yet_are_apart() {
        let sent = PetCommands { pet_id: 9, all: vec![0, 1, 46], enabled: vec![1] };
        let Some((9, Event::PetOrders(found))) = read_orders(&body_of(|w| sent.write(w))) else { panic!("no orders") };
        assert_eq!((found.known, found.to_learn), (vec![PetOrder::Sit], vec![PetOrder::Free]));
    }
}
