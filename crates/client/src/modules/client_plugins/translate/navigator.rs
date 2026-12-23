use plugins::events::{Event, EventKind, NavigatorResults, RoomSearch};
use proto::messages::parse_search_results;
use proto::wire::Reader;

use super::{Translation, body_of};
use crate::host::State;
use crate::modules::client_plugins::records::navigator::{RESULTS, changed, lists, write};

pub const RECEIVED: &[Translation] =
    &[Translation { name: RESULTS, kind: EventKind::NavigatorResults, read: read_found, write: write_found }];
pub const SENT: &[Translation] =
    &[Translation { name: "NewNavigatorSearch", kind: EventKind::RoomSearch, read: read_search, write: write_search }];

fn read_found(_: &State, body: &[u8]) -> Option<Event> {
    let results = parse_search_results(&mut Reader::new(body)).ok()?;
    Some(NavigatorResults::new(results.filter.clone(), lists(&results)).into())
}

fn write_found(body: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::NavigatorResults(found) = event else { return None };
    let results = parse_search_results(&mut Reader::new(body)).ok()?;
    Some(body_of(|w| write(&changed(results, found.lists.clone()), w)))
}

fn read_search(_: &State, body: &[u8]) -> Option<Event> {
    let mut r = Reader::new(body);
    r.str().ok()?;
    Some(RoomSearch::new(r.string().ok()?).into())
}

fn write_search(body: &[u8], event: &Event) -> Option<Vec<u8>> {
    let Event::RoomSearch(search) = event else { return None };
    let code = Reader::new(body).string().ok()?;
    Some(body_of(|w| {
        w.str(&code).str(&search.words);
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_words_of_a_search_change() {
        let write = |words: &str| {
            body_of(|w| {
                w.str("hotel_view").str(words);
            })
        };
        assert_eq!(write_search(&write("fun"), &RoomSearch::new("games".into()).into()), Some(write("games")));
    }
}
