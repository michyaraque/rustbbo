use plugins::events::{Event, FoundRooms};
use plugins::rooms::{Door, FoundList, FoundRoom, LookIn, RoomList};
use proto::messages::{BlockAction, DoorMode, GuestRoom, ResultBlock, SearchResults, ViewMode, parse_search_results};
use proto::wire::{Reader, WireResult, Writer};

use super::about;

pub const RESULTS: &str = "NavigatorSearchResultBlocks";

pub fn code(list: RoomList) -> &'static str {
    match list {
        RoomList::Official => "official_view",
        RoomList::Events => "roomads_view",
        RoomList::Mine => "myworld_view",
        _ => "hotel_view",
    }
}

fn place(look_in: LookIn) -> &'static str {
    match look_in {
        LookIn::Name => "roomname:",
        LookIn::Owner => "owner:",
        LookIn::Tag => "tag:",
        LookIn::Group => "group:",
        _ => "",
    }
}

pub fn filter(look_in: LookIn, words: &str) -> String {
    if words.is_empty() { String::new() } else { format!("{}{words}", place(look_in)) }
}

fn looked_for(filter: &str) -> (LookIn, &str) {
    let places = LookIn::ALL.iter().copied().filter(|&look_in| !place(look_in).is_empty());
    let found = places.filter_map(|look_in| Some((look_in, filter.strip_prefix(place(look_in))?))).next();
    found.unwrap_or((LookIn::Anything, filter))
}

pub fn door(door: DoorMode) -> Door {
    match door {
        DoorMode::Open => Door::Open,
        DoorMode::Doorbell => Door::Doorbell,
        DoorMode::Password => Door::Password,
        DoorMode::Invisible => Door::Invisible,
        DoorMode::NoobsOnly | DoorMode::FriendsOnly | DoorMode::Other(_) => Door::Limited,
    }
}

fn found(room: &GuestRoom) -> FoundRoom {
    FoundRoom {
        id: room.id,
        name: room.name.clone(),
        description: room.description.clone(),
        owner: room.owner_name.clone(),
        users: room.users,
        most_users: room.max_users,
        score: room.score,
        tags: room.tags.clone(),
        door: door(room.door),
        group: room.group.as_ref().map(|group| group.name.clone()),
    }
}

pub fn lists(results: &SearchResults) -> Vec<FoundList> {
    let lists = results.blocks.iter();
    lists
        .map(|block| FoundList { code: block.code.clone(), title: block.text.clone(), rooms: block.rooms.iter().map(found).collect() })
        .collect()
}

/// The results as a plugin has left them: only with rooms and lists that the hotel had sent.
pub fn changed(results: SearchResults, lists: Vec<FoundList>) -> SearchResults {
    let blocks = lists.into_iter().filter_map(|list| {
        let block = results.blocks.iter().find(|block| block.code == list.code && block.text == list.title);
        let block = block.or_else(|| results.blocks.iter().find(|block| block.code == list.code))?;
        let rooms = list.rooms.into_iter().filter_map(|room| {
            let known = results.blocks.iter().flat_map(|block| &block.rooms).find(|known| known.id == room.id)?;
            let (name, description, tags) = (room.name, room.description, room.tags);
            Some(GuestRoom { name, description, tags, users: room.users, score: room.score, ..known.clone() })
        });
        Some(ResultBlock { text: list.title, rooms: rooms.collect(), ..block.clone() })
    });
    let blocks = blocks.collect();
    SearchResults { blocks, ..results }
}

pub fn write(results: &SearchResults, w: &mut Writer) {
    w.str(&results.code).str(&results.filter).int(results.blocks.len() as i32);
    for block in &results.blocks {
        let action = match block.action {
            BlockAction::None => 0,
            BlockAction::ShowMore => 1,
            BlockAction::Back => 2,
        };
        w.str(&block.code).str(&block.text).int(action).bool(block.force_closed);
        w.int(i32::from(block.view == ViewMode::Tiles)).int(block.rooms.len() as i32);
        block.rooms.iter().for_each(|room| room.write(w));
    }
}

pub fn answer(name: &str, r: &mut Reader) -> WireResult<Option<(i32, Event)>> {
    if name != RESULTS {
        return Ok(None);
    }
    let results = parse_search_results(r)?;
    let (look_in, words) = looked_for(&results.filter);
    let list = RoomList::ALL.iter().copied().find(|&list| code(list) == results.code);
    let about = about(&(results.code.as_str(), results.filter.as_str()));
    Ok(list.map(|list| (about, FoundRooms { list, look_in, words: words.to_owned(), lists: lists(&results) }.into())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::client_plugins::translate::body_of;

    fn room(id: i32, name: &str) -> GuestRoom {
        GuestRoom {
            id,
            name: name.into(),
            owner_id: 1,
            owner_name: "Pip".into(),
            door: DoorMode::Open,
            users: 3,
            max_users: 25,
            description: String::new(),
            trade_mode: 0,
            score: 9,
            ranking: 0,
            category: 1,
            tags: vec!["games".into()],
            thumbnail: None,
            group: None,
            ad: None,
            show_owner: true,
            allow_pets: false,
        }
    }

    fn results() -> SearchResults {
        let block = |code: &str, rooms| ResultBlock {
            code: code.into(),
            text: String::new(),
            action: BlockAction::ShowMore,
            force_closed: false,
            view: ViewMode::Tiles,
            rooms,
        };
        let blocks = vec![block("popular", vec![room(1, "One"), room(2, "Two")]), block("new", vec![room(3, "Three")])];
        SearchResults { code: "hotel_view".into(), filter: "tag:games".into(), blocks }
    }

    #[test]
    fn what_is_written_is_what_the_client_reads() {
        let body = body_of(|w| write(&results(), w));
        assert_eq!(parse_search_results(&mut Reader::new(&body)), Ok(results()));
    }

    #[test]
    fn a_plugin_orders_and_takes_out_but_never_invents() {
        let mut all = lists(&results());
        all.reverse();
        all[1].rooms.reverse();
        all[1].rooms[0].name = "First".into();
        let invented = FoundRoom { id: 99, ..all[0].rooms[0].clone() };
        all[1].rooms.push(invented);
        all[0].rooms.clear();
        let after = changed(results(), all);
        assert_eq!(after.blocks.iter().map(|block| block.code.as_str()).collect::<Vec<_>>(), ["new", "popular"]);
        let left: Vec<_> = after.blocks[1].rooms.iter().map(|room| (room.id, room.name.as_str())).collect();
        assert_eq!((left, after.blocks[0].rooms.len()), (vec![(2, "First"), (1, "One")], 0));
    }

    #[test]
    fn the_words_are_looked_for_in_their_place() {
        assert_eq!(
            (filter(LookIn::Tag, "games"), filter(LookIn::Anything, "x"), filter(LookIn::Owner, "")),
            ("tag:games".into(), "x".into(), String::new())
        );
    }

    #[test]
    fn an_answer_says_what_was_looked_for() {
        let body = body_of(|w| write(&results(), w));
        let Ok(Some((number, Event::FoundRooms(found)))) = answer(RESULTS, &mut Reader::new(&body)) else { panic!("no rooms") };
        assert_eq!(number, about(&("hotel_view", "tag:games")));
        assert_eq!((found.list, found.look_in, found.words.as_str(), found.rooms().count()), (RoomList::Everyone, LookIn::Tag, "games", 3));
    }
}
