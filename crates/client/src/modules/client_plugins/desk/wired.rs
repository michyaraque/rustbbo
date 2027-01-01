use plugins::api::{FurniValue, WiredAnswer, WiredChange, WiredFieldChange, WiredHost, WiredOwner, WiredValue, WiredVariable};
use plugins::events::EventKind;
use plugins::room::FurniId;
use proto::messages::{INSPECTION_TYPE_FURNI, INSPECTION_TYPE_GLOBAL, INSPECTION_TYPE_USER, VARIABLE_ACTION_SET_VALUE};

use super::Desk;
use crate::host::Event;
use crate::modules::client_plugins::records::about;
use crate::modules::client_plugins::translate::answers::MINE;
use crate::modules::client_plugins::translate::wired::{box_answer, owner_known, value_of, variables_of};
use crate::modules::game_furni::actions::model_of;
use crate::modules::game_wired::menu::MenuLink;
use crate::modules::game_wired::variables::{self, Answer, Listener, TARGET_FURNI, TARGET_GLOBAL, TARGET_USER};
use crate::scene::area_selection::Area;
use crate::wired::setup::{FieldChange, SetupChange, SetupOrder};
use crate::wired::values::ValueOwner;

const MILLISECONDS: f64 = 1000.0;

impl WiredHost for Desk<'_, '_> {
    fn toggle_menu(&mut self) {
        self.ctx.emit(Event::WiredMenu(MenuLink::Toggle));
    }

    fn waits_for_clicks(&mut self) -> bool {
        self.ctx.state.wired_environment.has_click_user_wired
    }

    fn variables(&mut self) -> Vec<WiredVariable> {
        variables_of(self.ctx.state)
    }

    fn furni_values(&mut self, id: FurniId) -> Vec<FurniValue> {
        let state = &*self.ctx.state;
        let furni = state.furni.floor.get(&id.number).filter(|_| !id.on_wall);
        let (Some(model), Some(furni)) = (model_of(state, id.number), furni) else { return Vec::new() };
        let values = &furni.object.data.values;
        let named = model.custom_variables.iter();
        named.map(|name| FurniValue { name: name.to_string(), value: values.get(name).unwrap_or_default().to_owned() }).collect()
    }

    fn values(&mut self, owner: WiredOwner) -> Vec<WiredValue> {
        let state = &*self.ctx.state;
        state.wired_values.of(owner_known(owner)).filter_map(|known| value_of(state, &known.variable, known.value)).collect()
    }

    fn ask_variables(&mut self) {
        if !self.ctx.state.may_inspect_wired() {
            return;
        }
        let now = self.ctx.time() * MILLISECONDS;
        if let Answer::Later(Some(request)) = self.ctx.state.wired_variables.get_all(Listener::Reader, true, 0, now) {
            variables::send(self.ctx, request);
        }
        self.await_answer(EventKind::WiredVariables, MINE);
    }

    fn ask_values(&mut self, owner: WiredOwner) {
        if !self.ctx.state.may_inspect_wired() {
            return;
        }
        let owner = owner_known(owner);
        let (kind, id) = match owner {
            ValueOwner::Furni(id) => (INSPECTION_TYPE_FURNI, id),
            ValueOwner::Unit(index) => (INSPECTION_TYPE_USER, index),
            ValueOwner::Room => (INSPECTION_TYPE_GLOBAL, 0),
        };
        self.ctx.send("WiredGetVariablesForObject", |w| {
            w.int(kind).int(id);
        });
        self.await_answer(EventKind::WiredValues, about(&owner));
    }

    fn can_edit(&mut self) -> bool {
        self.ctx.state.room.is_some() && self.ctx.state.wired_write()
    }

    fn set_value(&mut self, owner: WiredOwner, variable: &str, value: i32) {
        if !self.can_edit() {
            return;
        }
        let (target, id) = match owner_known(owner) {
            ValueOwner::Furni(id) => (TARGET_FURNI, id),
            ValueOwner::Unit(index) => (TARGET_USER, index),
            ValueOwner::Room => (TARGET_GLOBAL, 0),
        };
        let named = self.ctx.state.wired_variables.sorted().iter().find(|known| known.target == target && known.name == variable);
        let Some(variable) = named.map(|known| known.id.clone()).or_else(|| variable.parse::<i64>().ok().map(|number| number.to_string()))
        else {
            return;
        };
        self.ctx.send("WiredSetObjectVariableValue", |w| {
            w.int(target).int(id).str(&variable).int(value).int(VARIABLE_ACTION_SET_VALUE);
        });
    }

    fn ask_box(&mut self, furni: FurniId) {
        if furni.on_wall || !self.can_edit() {
            return;
        }
        self.ctx.state.wired_setups.ask_again(furni.number, false);
        self.ctx.emit(Event::WiredSetup(SetupOrder::Read { furni: furni.number }));
        self.await_answer(EventKind::WiredBox, furni.number);
    }

    fn set_up(&mut self, furni: FurniId, change: &WiredChange) {
        if furni.on_wall || !self.can_edit() {
            return;
        }
        let picked = |list: &Option<Vec<FurniId>>| {
            list.as_ref().map(|list| list.iter().map(|id| if id.on_wall { -id.number } else { id.number }).collect())
        };
        let field = |(number, change): &(u32, WiredFieldChange)| {
            let change = match change {
                WiredFieldChange::Choose(option) => FieldChange::Choose(*option as usize),
                WiredFieldChange::Mark(option, is_on) => FieldChange::Mark(*option as usize, *is_on),
                WiredFieldChange::Write(text) => FieldChange::Write(text.clone()),
                WiredFieldChange::Area(corners) => FieldChange::Area(corners.map(|(one, other)| Area {
                    x: one.x.min(other.x),
                    y: one.y.min(other.y),
                    width: one.x.abs_diff(other.x) as i32 + 1,
                    length: one.y.abs_diff(other.y) as i32 + 1,
                })),
                WiredFieldChange::Tiles(tiles) => FieldChange::Tiles(tiles.iter().map(|tile| (tile.x, tile.y)).collect()),
            };
            (*number as usize, change)
        };
        let change = SetupChange {
            picked: picked(&change.picked),
            picked_second: picked(&change.picked_second),
            fields: change.fields.iter().map(field).collect(),
        };
        self.ctx.state.wired_setups.ask_again(furni.number, true);
        self.ctx.emit(Event::WiredSetup(SetupOrder::Change { furni: furni.number, change }));
        self.await_answer(EventKind::WiredBox, furni.number);
    }

    fn ask_load(&mut self) {
        if self.ctx.state.may_inspect_wired() {
            self.ctx.send("WiredGetRoomStats", |_| {});
            self.await_answer(EventKind::WiredLoad, MINE);
        }
    }

    fn ask_errors(&mut self) {
        if self.ctx.state.may_inspect_wired() {
            self.ctx.send("WiredGetErrorLogs", |_| {});
            self.await_answer(EventKind::WiredErrors, MINE);
        }
    }

    fn box_of(&mut self, furni: FurniId) -> Option<WiredAnswer> {
        box_answer(self.ctx.state, furni.number).filter(|_| !furni.on_wall)
    }
}
