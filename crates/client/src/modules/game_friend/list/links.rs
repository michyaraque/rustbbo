const PATTERN: &str = "friendlist/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Open,
    Chat(i32),
}

pub fn parse(link: &str, own_id: i32) -> Option<Link> {
    let mut parts = link.strip_prefix(PATTERN)?.split('/');
    match parts.next()? {
        "open" => Some(Link::Open),
        "openchat" => {
            let mut ids = parts.next()?.split(':').map(|id| id.parse::<i32>().unwrap_or(0));
            let (first, second) = (ids.next()?, ids.next()?);
            let other = if first == own_id { second } else { first };
            (other > 0).then_some(Link::Chat(other))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chats_open_with_the_other_person() {
        assert_eq!(parse("friendlist/open", 1), Some(Link::Open));
        assert_eq!(parse("friendlist/openchat/1:5", 1), Some(Link::Chat(5)));
        assert_eq!(parse("friendlist/openchat/6:1", 1), Some(Link::Chat(6)));
        assert_eq!(parse("friendlist/openchat/6", 1), None);
        assert_eq!(parse("friendlist/openchat/x:y", 1), None);
        assert_eq!(parse("messenger/5", 1), None);
    }
}
