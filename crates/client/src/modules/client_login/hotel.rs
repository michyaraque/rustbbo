pub const HOTELS: [&str; 9] = ["com", "nl", "de", "fr", "it", "es", "fi", "com.br", "com.tr"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub hotel: Option<String>,
    pub sso: String,
}

fn valid_core(core: &str) -> bool {
    let core = core.to_ascii_lowercase();
    let mut parts = core.splitn(2, ".v");
    let body = parts.next().unwrap_or_default();
    let version = parts.next().unwrap_or_default();
    (16..=120).contains(&body.len())
        && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !version.is_empty()
        && version.bytes().all(|b| b.is_ascii_digit())
}

fn split_core(rest: &str) -> Option<String> {
    let dot = rest.to_ascii_lowercase().find(".v")?;
    let after = &rest[dot + 2..];
    let digits = after.bytes().take_while(u8::is_ascii_digit).count();
    let end = dot + 2 + digits;
    let core = &rest[..end];
    (valid_core(core) && (end == rest.len() || rest.as_bytes()[end] == b'.')).then(|| core.to_string())
}

fn parse_v2(s: &str) -> Option<Ticket> {
    let (prefix, sso) = s.rsplit_once('/')?;
    let lower = prefix.to_ascii_lowercase();
    let code = lower.get(2..4)?;
    let well_formed = lower.starts_with("hh")
        && code.bytes().all(|b| b.is_ascii_lowercase())
        && lower.as_bytes().get(4) == Some(&b'-')
        && lower.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && valid_core(sso);
    well_formed.then(|| Ticket { hotel: Some(hotel_for_code(code)), sso: sso.to_string() })
}

pub fn parse_ticket(raw: &str) -> Option<Ticket> {
    let s = raw.trim();
    if let Some(ticket) = parse_v2(s) {
        return Some(ticket);
    }
    let lower = s.to_ascii_lowercase();
    if lower.len() > 5
        && lower.starts_with("hh")
        && lower.as_bytes()[4] == b'.'
        && lower[2..4].bytes().all(|b| b.is_ascii_lowercase())
        && let Some(sso) = split_core(&s[5..])
    {
        return Some(Ticket { hotel: Some(hotel_for_code(&lower[2..4])), sso });
    }
    split_core(s).map(|sso| Ticket { hotel: None, sso })
}

pub fn hotel_for_code(code: &str) -> String {
    match code {
        "us" => "com".into(),
        "br" => "com.br".into(),
        "tr" => "com.tr".into(),
        other => other.into(),
    }
}

pub fn hotel_for_environment(environment: &str) -> String {
    match environment {
        "en" => "com".into(),
        "pt" => "com.br".into(),
        "tr" => "com.tr".into(),
        other => other.into(),
    }
}

pub fn environment(hotel: &str) -> &str {
    match hotel {
        "com" => "en",
        "com.br" => "pt",
        "com.tr" => "tr",
        other => other,
    }
}

pub fn code(hotel: &str) -> &str {
    hotel.rsplit('.').next().unwrap_or(hotel)
}

pub fn websocket_url(hotel: &str) -> String {
    let c = code(hotel);
    let game = if c == "com" { "us" } else { c };
    format!("wss://game-{game}.habbo.com:30001/websocket")
}

const VARIABLES: &str = "external_variables";
const HOTEL: &str = "{hotel}";

pub fn gamedata_site(copy: &str, hotel: &str) -> String {
    if copy.is_empty() { origin(hotel) } else { copy.trim_end_matches('/').replace(HOTEL, hotel) }
}

pub fn origin(hotel: &str) -> String {
    format!("https://www.habbo.{hotel}")
}

pub fn variables_url(hotel: &str, gamedata: &assets::gamedata::Gamedata) -> String {
    let hash = gamedata.resources.get(VARIABLES).and_then(|u| u.rsplit('/').next()).unwrap_or_default();
    format!("{}/gamedata/{VARIABLES}/{hash}", origin(hotel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hotel_goes_back_to_its_environment() {
        for hotel in HOTELS {
            assert_eq!(hotel_for_environment(environment(hotel)), hotel);
        }
    }

    #[test]
    fn every_hotel_has_its_own_protocol() {
        let known = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../proto/protocols/versions.json")).unwrap();
        let versions: serde_json::Value = serde_json::from_str(&known).unwrap();
        for hotel in HOTELS {
            let release = proto::protocol::Protocol::of_hotel(hotel).hello.release;
            assert_eq!(Some(release.as_str()), versions["releases"][versions["hotels"][hotel].as_str().unwrap()].as_str(), "{hotel}");
        }
    }

    #[test]
    fn tickets() {
        let t = parse_ticket("hhbr.0123456789abcdef-xyz.v4").unwrap();
        assert_eq!(t.hotel.as_deref(), Some("com.br"));
        assert_eq!(t.sso, "0123456789abcdef-xyz.v4");
        let t = parse_ticket("  0123456789abcdef0123.v12.extra ").unwrap();
        assert_eq!((t.hotel, t.sso.as_str()), (None, "0123456789abcdef0123.v12"));
        assert!(parse_ticket("short.v1").is_none());
        let v2 = "hhes-00112233445566778899aabbccddeeff/11111111-2222-3333-4444-555555555555-1000.V2";
        let t = parse_ticket(&format!(" {v2} ")).unwrap();
        assert_eq!((t.hotel.as_deref(), t.sso.as_str()), (Some("es"), "11111111-2222-3333-4444-555555555555-1000.V2"));
        assert_eq!(parse_ticket("hhus-0123/0123456789abcdef-1.V2").unwrap().hotel.as_deref(), Some("com"));
        assert!(parse_ticket("hhes-0123/0123456789abcdef-1.V").is_none());
        let bare = parse_ticket("11111111-2222-3333-4444-555555555555-1000.V2").unwrap();
        assert_eq!((bare.hotel, bare.sso.as_str()), (None, "11111111-2222-3333-4444-555555555555-1000.V2"));
        assert_eq!(websocket_url("com"), "wss://game-us.habbo.com:30001/websocket");
        assert_eq!(websocket_url("com.tr"), "wss://game-tr.habbo.com:30001/websocket");
        assert_eq!(code("com.br"), "br");
        assert_eq!(["en", "pt", "tr", "es"].map(hotel_for_environment), ["com", "com.br", "com.tr", "es"]);
    }
}
