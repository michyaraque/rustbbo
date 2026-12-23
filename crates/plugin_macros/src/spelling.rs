use syn::Attribute;

const FARTHEST: usize = 2;
const EVENTS: &str = include_str!("../../plugins/src/events/mod.rs");
const EVENT: &str = "    fn ";

/// The attributes of Rust that look like some of ours.
const OF_RUST: [&str; 8] = ["allow", "cfg", "cold", "deny", "doc", "expect", "test", "warn"];

/// How many letters have to change to write one word like another.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let cost = corner + usize::from(x != *y);
            corner = row[j + 1];
            row[j + 1] = cost.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// The known name that was meant, when one is written almost like it.
pub fn meant<'n>(wanted: &str, names: impl IntoIterator<Item = &'n str>) -> Option<&'n str> {
    names.into_iter().map(|name| (distance(name, wanted), name)).filter(|(far, _)| *far <= FARTHEST).min().map(|(_, name)| name)
}

/// Every event a plugin can write, taken from their table.
pub fn events() -> impl Iterator<Item = &'static str> {
    let table = EVENTS.split_once("pub trait Events").map_or("", |(_, table)| table);
    table.lines().filter_map(|line| line.strip_prefix(EVENT)?.split('(').next())
}

/// What an event receives, such as `&mut Walk`, taken from their table.
pub fn received(event: &str) -> Option<syn::TypeReference> {
    let table = EVENTS.split_once("pub trait Events")?.1;
    let line = table.lines().find_map(|line| line.strip_prefix(EVENT)?.strip_prefix(event)?.strip_prefix("(&mut self, "))?;
    let (_, kind) = line.split_once(')')?.0.split_once(": ")?;
    syn::parse_str(kind).ok()
}

/// Finds an attribute that is written almost like one of ours, which Rust would only say that it does not know.
pub fn check(attributes: &[Attribute], known: &[&'static str]) -> syn::Result<()> {
    for attribute in attributes {
        let Some(name) = attribute.path().get_ident().map(ToString::to_string) else { continue };
        if known.contains(&name.as_str()) || OF_RUST.contains(&name.as_str()) {
            continue;
        }
        if let Some(meant) = meant(&name, known.iter().copied()) {
            return Err(syn::Error::new_spanned(attribute, format!("there is no `#[{name}]`: did you mean `#[{meant}]`?")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_name_needs_the_fewest_changes() {
        assert_eq!((distance("icon.png", "icon.png"), distance("icno.png", "icon.png"), distance("", "abc")), (0, 2, 3));
        assert_eq!((meant("comand", ["key", "command"]), meant("inline", ["key", "command"])), (Some("command"), None));
    }

    #[test]
    fn the_events_are_read_from_their_table() {
        let events: Vec<&str> = events().collect();
        assert!(events.contains(&"walk") && events.contains(&"song_started") && events.len() > 50, "{events:?}");
        assert_eq!(meant("wlak", events), Some("walk"));
        let is_changed = |event| received(event).map(|kind| kind.mutability.is_some());
        assert_eq!((is_changed("walk"), is_changed("started"), is_changed("wlak")), (Some(true), Some(false), None));
        assert!(super::events().all(|event| received(event).is_some()));
    }
}
