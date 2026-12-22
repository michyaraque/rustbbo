const PREFIX: &str = "navigator/";
const OWN_ROOMS: &str = "myworld_view";
const PAD: u8 = b'=';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigatorLink {
    Home,
    Room(i32),
    SomeRoom(String),
    Search(String),
    Tab(String),
    Report { room: String, name: String },
    AskForward(i32),
}

fn digit(byte: u8) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}

fn decode(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut held) = (0u32, 0);
    for value in text.bytes().take_while(|&byte| byte != PAD).map_while(digit) {
        bits = bits << 6 | u32::from(value);
        held += 6;
        if held >= 8 {
            held -= 8;
            bytes.push((bits >> held) as u8);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn parse(link: &str) -> Option<NavigatorLink> {
    let mut parts = link.strip_prefix(PREFIX)?.split('/');
    let (action, target) = (parts.next()?, parts.next()?);
    Some(match action {
        "goto" if target == "home" => NavigatorLink::Home,
        "goto" => match target.parse().ok().filter(|id| *id > 0) {
            Some(id) => NavigatorLink::Room(id),
            None => NavigatorLink::SomeRoom(target.to_owned()),
        },
        "search" | "tag" => NavigatorLink::Search(target.to_owned()),
        "tab" => NavigatorLink::Tab(if target == "me" { OWN_ROOMS } else { target }.to_owned()),
        "report" => NavigatorLink::Report { room: target.to_owned(), name: decode(parts.next()?) },
        "ask_forward" => NavigatorLink::AskForward(target.parse().ok()?),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_are_reached_by_id_or_by_name() {
        assert_eq!(parse("navigator/goto/home"), Some(NavigatorLink::Home));
        assert_eq!(parse("navigator/goto/42"), Some(NavigatorLink::Room(42)));
        assert_eq!(parse("navigator/goto/random_friending_room"), Some(NavigatorLink::SomeRoom("random_friending_room".into())));
        assert_eq!(parse("navigator/ask_forward/9"), Some(NavigatorLink::AskForward(9)));
    }

    #[test]
    fn searches_and_tabs_open_the_navigator() {
        assert_eq!(parse("navigator/search/pixel"), Some(NavigatorLink::Search("pixel".into())));
        assert_eq!(parse("navigator/tag/pixel"), Some(NavigatorLink::Search("pixel".into())));
        assert_eq!(parse("navigator/tab/me"), Some(NavigatorLink::Tab("myworld_view".into())));
        assert_eq!(parse("navigator/tab/roomads_view"), Some(NavigatorLink::Tab("roomads_view".into())));
        assert_eq!((parse("navigator/tab"), parse("navigator/raidprotection/3"), parse("catalog/open/x")), (None, None, None));
    }

    #[test]
    fn reported_rooms_carry_their_encoded_name() {
        let link = parse("navigator/report/r-hh-demo/UGl4ZWwgY2Fmw6k=");
        assert_eq!(link, Some(NavigatorLink::Report { room: "r-hh-demo".into(), name: "Pixel café".into() }));
        assert_eq!(decode("SGk"), "Hi");
    }
}
