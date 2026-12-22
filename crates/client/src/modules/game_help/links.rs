const REPORT_ROOM: &str = "help/report/room/";

fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let code = &rest[at + 1..];
        let hex = |digits: Option<&str>| digits.and_then(|digits| u32::from_str_radix(digits, 16).ok()).and_then(char::from_u32);
        let (decoded, used) = match code.strip_prefix('u') {
            Some(wide) => (hex(wide.get(..4)), 6),
            None => (hex(code.get(..2)), 3),
        };
        match decoded {
            Some(character) => {
                out.push(character);
                rest = &rest[at + used..];
            }
            None => {
                out.push('%');
                rest = code;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn reported_room(link: &str) -> Option<(i32, String)> {
    let (id, name) = link.strip_prefix(REPORT_ROOM)?.split_once('/')?;
    Some((id.parse().ok()?, unescaped(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_link_carries_its_escaped_name() {
        assert_eq!(reported_room("help/report/room/42/Pixel%20bar/%E9t%E9"), Some((42, "Pixel bar/été".into())));
        assert_eq!(reported_room("help/report/room/42/100%25 %u2665 5%"), Some((42, "100% ♥ 5%".into())));
        assert_eq!(reported_room("help/report/room/42"), None);
        assert_eq!(reported_room("help/report/room/x/name"), None);
        assert_eq!(reported_room("help/tour"), None);
    }
}
