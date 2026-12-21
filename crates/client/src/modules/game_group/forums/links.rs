use proto::messages::ForumListCode;

const LINK: &str = "groupforum";
const LIST: &str = "list";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForumLink {
    List(ForumListCode),
    Forum(i32),
    Message { group_id: i32, thread_id: i32, index: i32 },
}

fn number(part: Option<&&str>) -> i32 {
    part.and_then(|part| part.trim().parse().ok()).unwrap_or(0)
}

pub fn parse(link: &str) -> Option<ForumLink> {
    let parts: Vec<&str> = link.split('/').collect();
    if parts.first() != Some(&LINK) {
        return None;
    }
    if parts.get(1) == Some(&LIST) {
        let [_, _, list] = parts[..] else { return None };
        return Some(ForumLink::List(match list {
            "active" => ForumListCode::Active,
            "popular" => ForumListCode::Popular,
            "my" => ForumListCode::MyForums,
            _ => return None,
        }));
    }
    let group_id = Some(number(parts.get(1))).filter(|id| *id != 0)?;
    if parts.len() == 2 {
        return Some(ForumLink::Forum(group_id));
    }
    Some(ForumLink::Message { group_id, thread_id: number(parts.get(2)), index: number(parts.get(3)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_lists_forums_and_messages() {
        assert_eq!(parse("groupforum/list/my"), Some(ForumLink::List(ForumListCode::MyForums)));
        assert_eq!(parse("groupforum/list/other"), None);
        assert_eq!(parse("groupforum/list"), None);
        assert_eq!(parse("groupforum/12"), Some(ForumLink::Forum(12)));
        assert_eq!(parse("groupforum/12/7/25"), Some(ForumLink::Message { group_id: 12, thread_id: 7, index: 25 }));
        assert_eq!((parse("groupforum/x"), parse("group/12")), (None, None));
    }
}
