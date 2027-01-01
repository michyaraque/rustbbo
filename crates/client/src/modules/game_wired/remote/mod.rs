mod fields;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use proto::messages::{WiredDefinition, WiredKind, WiredUpdate};
use ui::layout::localize;

use super::Wired;
use super::editor::{Confirmation, Editor, SaveStep, Setup, paste};
use super::form::{Control, Form};
use crate::host::{Ctx, State};
use crate::modules::game_wired::variables::{self, Answer, Listener};
use crate::wired::setup::{Field, SetupChange, SetupOrder, WiredSetup};

const MOST_ASKED: usize = 1000;
const PATIENCE: f64 = 5.0;
const PACE: f64 = 0.1;
const SILENT: &str = "the hotel did not answer";
const NOT_A_BOX: &str = "this box cannot be set up from here";
const NO_RIGHTS: &str = "the player may not change the wired of this room";
const BY_HAND: &str = "the client asks the player before it saves this, so it has to be done by hand";

#[derive(Debug, Default)]
struct Asked {
    sent: Option<f64>,
    changes: VecDeque<SetupChange>,
}

#[derive(Default)]
pub(super) struct Remote {
    asked: BTreeMap<i32, Asked>,
    waiting: Vec<(WiredDefinition, String)>,
    saving: VecDeque<(i32, f64)>,
    line: VecDeque<i32>,
    to_save: VecDeque<(i32, WiredKind, WiredUpdate)>,
    last: f64,
}

fn localized(state: &State, text: &str) -> String {
    localize(text, |key| state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)))
}

fn told(editor: &Editor, state: &State) -> WiredSetup {
    let texts = |key: &str| state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key));
    let (picked, picked_second) = editor.picked();
    WiredSetup {
        furni: editor.def.id,
        kind: editor.def.kind(),
        name: editor.name.clone(),
        picks_furni: editor.selection_mode(),
        picks_twice: editor.picks().dual,
        most_furni: editor.def.furni_limit.max(0) as usize,
        picked: picked.to_vec(),
        picked_second: picked_second.to_vec(),
        fields: fields::read(editor, &texts),
    }
}

fn expand_all(form: &mut Form) {
    for control in &mut form.controls {
        if let Control::Expand(is_expanded) = control {
            *is_expanded = true;
        }
    }
}

fn apply(editor: &mut Editor, change: &SetupChange) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    if change.picked.is_some() || change.picked_second.is_some() {
        editor.set_picked(change.picked.clone(), change.picked_second.clone())?;
    }
    for (number, value) in &change.fields {
        warnings.extend(fields::change(editor, *number, value).map_err(|why| format!("field {number}: {why}"))?);
    }
    editor.refresh_sources();
    Ok(warnings)
}

fn not_kept(editor: &Editor, update: &WiredUpdate, change: &SetupChange, setup: Setup) -> Vec<String> {
    let mut def = editor.def.clone();
    paste(&mut def, update);
    let Some(mut again) = Editor::open(def, String::new(), true, setup) else { return Vec::new() };
    expand_all(&mut again.form);
    let (wanted, found) = (fields::read(editor, &|_| None), fields::read(&again, &|_| None));
    let value = |fields: &[Field], number: usize| fields.iter().find(|field| field.number == number).map(|field| field.value.clone());
    let numbers: BTreeSet<usize> = change.fields.iter().map(|(number, _)| *number).collect();
    let lost = numbers
        .into_iter()
        .filter(|number| value(&wanted, *number).is_some_and(|value_wanted| value(&found, *number) != Some(value_wanted)));
    lost.map(|number| format!("field {number} is not kept as it is: it needs something else in the box")).collect()
}

impl Wired {
    pub(super) fn ordered(&mut self, ctx: &mut Ctx, order: &SetupOrder) {
        let (SetupOrder::Read { furni } | SetupOrder::Change { furni, .. }) = *order;
        ctx.state.wired_setups.ask_again(furni, matches!(order, SetupOrder::Change { .. }));
        if self.remote.asked.len() >= MOST_ASKED || !ctx.state.furni.floor.contains_key(&furni) {
            return ctx.state.wired_setups.ended(furni, Err(NOT_A_BOX.to_owned()));
        }
        if !self.remote.asked.contains_key(&furni) {
            self.remote.line.push_back(furni);
        }
        let asked = self.remote.asked.entry(furni).or_default();
        if let SetupOrder::Change { change, .. } = order {
            asked.changes.push_back(change.clone());
        }
    }

    pub(super) fn remote_goes_on(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        let is_late = |(_, asked): &(&i32, &Asked)| asked.sent.is_some_and(|sent| now - sent > PATIENCE);
        let late: Vec<i32> = self.remote.asked.iter().filter(is_late).map(|(furni, _)| *furni).collect();
        for furni in late {
            self.remote.asked.remove(&furni);
            self.remote.waiting.retain(|(def, _)| def.id != furni);
            ctx.state.wired_setups.ended(furni, Err(SILENT.to_owned()));
        }
        while let Some((furni, _)) = self.remote.saving.pop_front_if(|(_, since)| now - *since > PATIENCE) {
            ctx.state.wired_setups.ended(furni, Err(SILENT.to_owned()));
        }
        if (0.0..PACE).contains(&(now - self.remote.last)) {
            return;
        }
        if let Some((furni, kind, update)) = self.remote.to_save.pop_front() {
            self.remote.saving.push_back((furni, now));
            ctx.send(kind.update_composer(), |w| update.write(w));
        } else if let Some(furni) = self.remote.line.pop_front() {
            if let Some(asked) = self.remote.asked.get_mut(&furni) {
                asked.sent = Some(now);
            }
            ctx.send("Open", |w| {
                w.int(furni);
            });
        } else {
            return;
        }
        self.remote.last = now;
    }

    pub(super) fn is_remote(&self, furni: i32) -> bool {
        self.remote.asked.get(&furni).is_some_and(|asked| asked.sent.is_some())
    }

    pub(super) fn remote_arrived(&mut self, ctx: &mut Ctx, def: WiredDefinition, name: String) {
        let Some(hash) = def.context.room_variables_hash else { return self.set_up(ctx, def, name, None) };
        match ctx.state.wired_variables.get_all(Listener::Editor, true, hash, ctx.time() * 1000.0) {
            Answer::Now(list) => {
                let list = list.to_vec();
                self.set_up(ctx, def, name, Some(list));
            }
            Answer::Later(request) => {
                if let Some(request) = request {
                    variables::send(ctx, request);
                }
                self.remote.waiting.push((def, name));
            }
        }
    }

    pub(super) fn remote_variables_ready(&mut self, ctx: &mut Ctx) {
        for (def, name) in std::mem::take(&mut self.remote.waiting) {
            let list = ctx.state.wired_variables.sorted().to_vec();
            self.set_up(ctx, def, name, Some(list));
        }
    }

    fn set_up(&mut self, ctx: &mut Ctx, def: WiredDefinition, name: String, variables: Option<Vec<proto::messages::WiredVariable>>) {
        let furni = def.id;
        let Some(asked) = self.remote.asked.remove(&furni) else { return };
        let (can_write, kind) = (self.can_write(ctx), def.kind());
        let setup = self.setup_for(ctx, &def, variables.clone());
        let Some(mut editor) = Editor::open(def, name, can_write, setup) else {
            return ctx.state.wired_setups.ended(furni, Err(NOT_A_BOX.to_owned()));
        };
        expand_all(&mut editor.form);
        if let Some(change) = asked.changes.into_iter().reduce(merged) {
            let result = if can_write { apply(&mut editor, &change) } else { Err(NO_RIGHTS.to_owned()) };
            let finished = result.and_then(|mut warnings| Ok((self.finished(ctx, &mut editor, &mut warnings)?, warnings)));
            match finished {
                Ok((update, mut warnings)) => {
                    let setup = self.setup_for(ctx, &editor.def, variables);
                    warnings.extend(not_kept(&editor, &update, &change, setup));
                    let warnings: Vec<String> = warnings.iter().map(|warning| localized(ctx.state, warning)).collect();
                    if !warnings.is_empty() {
                        ctx.state.wired_setups.warn(furni, warnings.join("\n"));
                    }
                    self.remote.to_save.push_back((furni, kind, update));
                }
                Err(why) => {
                    let why = localized(ctx.state, &why);
                    ctx.state.wired_setups.ended(furni, Err(why));
                }
            }
        }
        let setup = told(&editor, ctx.state);
        ctx.state.wired_setups.arrived(setup);
    }

    fn finished(&mut self, ctx: &mut Ctx, editor: &mut Editor, warnings: &mut Vec<String>) -> Result<WiredUpdate, String> {
        editor.finalize(&mut ctx.state.wired_variable_history);
        let text = |caption: super::form::Caption| {
            caption.localized(&|key: &str| ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)))
        };
        match editor.save(true, true) {
            SaveStep::Send(update) => Ok(update),
            SaveStep::Invalid(problem) => Err(text(problem)),
            SaveStep::Confirm(Confirmation::NonOwner) => editor.update().map_err(text),
            SaveStep::Confirm(Confirmation::Danger) => {
                warnings.push(Confirmation::Danger.keys().1.to_owned());
                editor.update().map_err(text)
            }
            SaveStep::Confirm(other) => Err(format!("{BY_HAND}: {}", localized(ctx.state, other.keys().1))),
        }
    }

    pub(super) fn remote_saved(&mut self, ctx: &mut Ctx, result: Result<(), String>) -> bool {
        let Some((furni, _)) = self.remote.saving.pop_front() else { return false };
        ctx.state.wired_setups.ended(furni, result);
        true
    }

    pub(super) fn forget_remote(&mut self, ctx: &mut Ctx) {
        self.remote = Remote::default();
        ctx.state.wired_setups.forget();
    }
}

fn merged(mut first: SetupChange, next: SetupChange) -> SetupChange {
    first.picked = next.picked.or(first.picked);
    first.picked_second = next.picked_second.or(first.picked_second);
    first.fields.extend(next.fields);
    first
}

pub(super) fn box_name(ctx: &Ctx, def: &WiredDefinition) -> String {
    let name = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.furnidata.floor(def.stuff_type_id).map(|kind| kind.name.to_string()));
    super::editor::element_name(name.as_deref(), def.stuff_type_id)
}
