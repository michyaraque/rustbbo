use plugins::api::{Holder, WiredOwner, WiredValue, WiredVariable};
use plugins::events::{Event, EventKind, WiredValueChange, WiredValues, WiredVariables};
use plugins::room::FurniId;
use proto::messages::{WiredObjectInspection, parse_variable_fx_status, parse_variable_fx_status_removed};
use proto::wire::{Reader, WireResult};

use crate::host::State;
use crate::modules::client_plugins::audience::Audience;
use crate::modules::client_plugins::records::about;
use crate::modules::game_wired::variables::{TARGET_CONTEXT, TARGET_FURNI, TARGET_USER, connected_text};
use crate::wired::values::{ValueOwner, is_hidden};

const INSPECTION: &str = "WiredVariablesForObject";
const EFFECTS: &str = "VariableFxStatus";
const EFFECTS_GONE: &str = "VariableFxStatusRemoved";

pub fn owner_known(owner: WiredOwner) -> ValueOwner {
    match owner {
        WiredOwner::Room => ValueOwner::Room,
        WiredOwner::User(index) => ValueOwner::Unit(index),
        WiredOwner::Furni(id) => ValueOwner::Furni(if id.on_wall { -id.number } else { id.number }),
    }
}

fn owner_told(owner: ValueOwner) -> WiredOwner {
    match owner {
        ValueOwner::Room => WiredOwner::Room,
        ValueOwner::Unit(index) => WiredOwner::User(index),
        ValueOwner::Furni(id) => WiredOwner::Furni(FurniId { number: id.abs(), on_wall: id < 0 }),
    }
}

/// A value as a plugin sees it, or nothing when the wired hides it.
pub fn value_of(state: &State, variable: &str, value: i64) -> Option<WiredValue> {
    if is_hidden(value) {
        return None;
    }
    let Some(known) = state.wired_variables.variable(variable) else {
        return Some(WiredValue { name: String::new(), value, text: None });
    };
    let text = i32::try_from(value).ok().and_then(|value| connected_text(known, value));
    (!known.invisible).then(|| WiredValue { name: known.name.clone(), value, text })
}

pub fn variables_of(state: &State) -> Vec<WiredVariable> {
    let known = state.wired_variables.sorted().iter().filter(|variable| !variable.invisible);
    let told = known.map(|variable| {
        let holder = match variable.target {
            TARGET_FURNI => Holder::Furni,
            TARGET_USER => Holder::User,
            TARGET_CONTEXT => Holder::Run,
            _ => Holder::Room,
        };
        WiredVariable { name: variable.name.clone(), holder, has_value: variable.has_value }
    });
    told.collect()
}

/// The variables, once none of them is on its way.
pub fn settled(state: &State) -> Option<Event> {
    state.wired_variables.is_settled().then(|| WiredVariables { variables: variables_of(state) }.into())
}

/// The values somebody asked for.
pub fn answer(state: &State, name: &str, body: &[u8]) -> Option<(i32, Event)> {
    if name != INSPECTION {
        return None;
    }
    let found = WiredObjectInspection::parse(&mut Reader::new(body)).ok()?;
    let owner = ValueOwner::of(&found);
    let values = found.values.iter().filter_map(|(variable, value)| value_of(state, variable, i64::from(*value)));
    Some((about(&owner), WiredValues { owner: owner_told(owner), values: values.collect() }.into()))
}

fn read(name: &str, r: &mut Reader, mut found: impl FnMut(ValueOwner, &str, Option<i64>)) -> WireResult<()> {
    let of = |is_user: bool, id: i32| if is_user { ValueOwner::Unit(id) } else { ValueOwner::Furni(id) };
    match name {
        EFFECTS => {
            for status in parse_variable_fx_status(r)? {
                found(of(status.is_user_entity, status.entity_id), status.variable_id(), Some(status.value));
            }
        }
        EFFECTS_GONE => {
            for gone in parse_variable_fx_status_removed(r)? {
                found(of(gone.is_user_entity, gone.entity_id), &gone.variable_id, None);
            }
        }
        _ => {
            let inspection = WiredObjectInspection::parse(r)?;
            for (variable, value) in &inspection.values {
                found(ValueOwner::of(&inspection), variable, Some(i64::from(*value)));
            }
        }
    }
    Ok(())
}

/// Tells which values are another one after a message that arrives. The client still has the ones before.
pub fn follow(state: &State, name: &str, body: &[u8], told: &mut Vec<Event>, audience: &Audience) {
    if !matches!(name, EFFECTS | EFFECTS_GONE | INSPECTION) || !audience.hears(EventKind::WiredValue) {
        return;
    }
    let read = read(name, &mut Reader::new(body), |owner, variable, now| {
        let before = state.wired_values.value(owner, variable);
        if before == now {
            return;
        }
        let told_of = |value: Option<i64>| value.and_then(|value| value_of(state, variable, value));
        let (now, before) = (told_of(now), told_of(before));
        if now != before {
            told.push(WiredValueChange { owner: owner_told(owner), now, before }.into());
        }
    });
    if let Err(e) = read {
        log::debug!("{name}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::VariableFxStatus;

    use super::super::body_of;
    use super::*;
    use crate::engine::Engine;
    use crate::wired::values::Source;

    #[test]
    fn a_furni_of_the_wall_comes_back_from_its_number() {
        for owner in [
            WiredOwner::Room,
            WiredOwner::User(4),
            WiredOwner::Furni(FurniId { number: 9, on_wall: true }),
            WiredOwner::Furni(FurniId { number: 9, on_wall: false }),
        ] {
            assert_eq!(owner_told(owner_known(owner)), owner);
        }
    }

    #[test]
    fn a_change_says_what_it_was_worth() {
        let mut engine = Engine::new(Default::default(), |_| {});
        let status =
            VariableFxStatus { status_key: "1|points".into(), is_user_entity: true, entity_id: 4, value: 12, ..Default::default() };
        let body = body_of(|w| {
            w.bool(false).int(1);
            status.write(w);
        });
        let told = |engine: &Engine| {
            let mut told = Vec::new();
            follow(&engine.state, EFFECTS, &body, &mut told, &[EventKind::WiredValue].into_iter().collect());
            told
        };
        engine.state.wired_values.set(ValueOwner::Unit(4), Source::Effect(1), "points", 7);
        let [Event::WiredValue(change)] = &told(&engine)[..] else { panic!("no change") };
        let values = [&change.before, &change.now].map(|value| value.as_ref().map(|value| value.value));
        assert_eq!((change.owner, values), (WiredOwner::User(4), [Some(7), Some(12)]));
        engine.state.wired_values.set(ValueOwner::Unit(4), Source::Effect(1), "points", 12);
        assert!(told(&engine).is_empty());
    }
}
