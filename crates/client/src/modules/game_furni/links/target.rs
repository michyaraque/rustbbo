use crate::host::State;
use crate::modules::game_furni::actions::{guild_of, model_of};

const LINK: &str = "internalLink";
const FORUM: &str = "groupforum";

pub fn link_of(state: &State, furni_id: i32) -> Option<String> {
    let stored = state.furni.floor.get(&furni_id)?.object.data.values.get(LINK).filter(|link| !link.is_empty());
    let link = stored.or_else(|| model_of(state, furni_id)?.action.as_ref().map(|action| &*action.link))?;
    (!link.is_empty()).then(|| link.to_string())
}

pub fn forum_link_of(state: &State, furni_id: i32) -> Option<String> {
    guild_of(state, furni_id).map(|guild| format!("{FORUM}/{guild}"))
}

pub fn leading_number(text: &str) -> Option<i32> {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = text[sign..].bytes().take_while(u8::is_ascii_digit).count();
    text[..sign + digits].parse().ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Room(i32),
    Named(String),
}

impl Destination {
    pub fn of(link: &str) -> Self {
        match link.trim().parse() {
            Ok(room) if room > 0 => Self::Room(room),
            _ => Self::Named(link.split('/').next().unwrap_or_default().into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_asked_room_is_the_number_the_link_starts_with() {
        assert_eq!((leading_number("120"), leading_number(" 12b"), leading_number("home")), (Some(120), Some(12), None));
        assert_eq!((leading_number("-4x"), leading_number("")), (Some(-4), None));
    }

    #[test]
    fn whole_numbers_lead_to_a_room_and_the_rest_to_a_name() {
        assert_eq!(Destination::of("120"), Destination::Room(120));
        assert_eq!(Destination::of("12b/c"), Destination::Named("12b".into()));
    }
}
