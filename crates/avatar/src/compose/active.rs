use std::fmt::Write;

use super::{Composer, Inputs};
use crate::actions::ActionId;
use crate::effects::EffectRef;
use crate::geometry::DynamicItem;
use crate::kind::PartKind;
use crate::param::Param;
use crate::pose::{Pose, Posture};

#[derive(Clone, Copy)]
pub(super) struct Active {
    pub(super) action: ActionId,
    pub(super) param: Param,
    pub(super) start: u32,
    pub(super) overriding: Param,
    pub(super) animation: Option<EffectRef>,
}

impl Active {
    pub(super) fn plain(action: ActionId, param: Param) -> Self {
        Self { action, param, start: 0, overriding: Param::default(), animation: None }
    }
}

impl Composer {
    fn push_action(&mut self, inputs: &Inputs, state: &str, param: Param, start: u32) {
        if let Some(action) = inputs.actions.state(state)
            && !self.actions.iter().any(|a| a.action == action && a.param == param)
        {
            self.actions.push(Active { action, param, start, overriding: Param::default(), animation: None });
        }
    }

    pub(super) fn request_actions(&mut self, inputs: &Inputs, pose: Pose) {
        self.actions.clear();
        let since = pose.since;
        let parameter = if let Posture::Game(action) = pose.posture { action.parameter() } else { "" };
        self.push_action(inputs, pose.posture.state(), Param::new(parameter), since);
        if let Some(g) = pose.gesture {
            self.push_action(inputs, g.state(), Param::default(), since);
        }
        if let Some(d) = pose.dance {
            self.push_action(inputs, "dance", Param::number(d as u32), since);
        }
        if let Some(sign) = pose.sign {
            self.push_action(inputs, "sign", Param::number(sign), since);
        }
        if let Some(carry) = pose.carry {
            let item = Param::number(carry.item);
            for (state, on) in [("cri", true), ("usei", carry.using)] {
                if let Some(def) = inputs.actions.get(state).filter(|_| on) {
                    let param = def.parameter(item.as_str());
                    self.push_action(inputs, state, param, since);
                }
            }
        }
        if pose.talk {
            self.push_action(inputs, "talk", Param::default(), since);
        }
        if pose.sleep {
            self.push_action(inputs, "Sleep", Param::default(), since);
        }
        if let Some(expression) = pose.expression {
            let (state, param) = expression.action();
            self.push_action(inputs, state, Param::new(param), since);
        }
        if let Some(effect) = pose.effect {
            self.push_action(inputs, "fx", Param::number(effect.id), effect.start);
        }
    }

    pub(super) fn sort_actions(&mut self, inputs: &Inputs) {
        let actions = inputs.actions;
        self.snapshot.clear();
        self.snapshot.append(&mut self.actions);
        for a in &self.snapshot {
            let def = actions.def(a.action);
            let prevented = self.snapshot.iter().any(|other| {
                let o = actions.def(other.action);
                o.prevents.iter().chain(o.type_prevents(other.param.as_str())).any(|p| {
                    if &*def.state == "fx" { p.strip_prefix("fx.").is_some_and(|rest| rest == a.param.as_str()) } else { **p == *def.state }
                })
            });
            if !prevented {
                self.actions.push(*a);
            }
        }
        self.actions.sort_by_key(|a| std::cmp::Reverse(actions.def(a.action).precedence));
        for i in 0..self.actions.len() {
            let def = actions.def(self.actions[i].action);
            if !def.animation {
                continue;
            }
            let unnamed = self.actions[i].param.is_empty();
            if unnamed {
                self.actions[i].param = Param::new("1");
            }
            self.key.clear();
            let _ = write!(self.key, "{}.{}", def.state, self.actions[i].param);
            let animation = inputs.effects.find(&self.key);
            self.actions[i].animation = animation;
            if let Some(anim) = animation.map(|r| inputs.effects.at(r)).filter(|_| !unnamed) {
                let is_active = |state: &str| self.actions.iter().any(|a| *actions.def(a.action).state == *state);
                let overriding = anim.overridden_by(is_active).map_or_else(Param::default, Param::new);
                self.actions[i].overriding = overriding;
            }
        }
    }

    pub(super) fn active_body_parts(&mut self, inputs: &Inputs, index: usize) -> [bool; 11] {
        let mut set = [false; 11];
        let active = self.actions[index];
        let def = inputs.actions.def(active.action);
        let geometry = def.geometry;
        if def.animation {
            let Some(anim) = active.animation.map(|r| inputs.effects.at(r)) else { return set };
            anim.animated_body_parts(active.overriding.as_str(), |p| set[p.index()] = true);
            for &item in &anim.removes {
                if let Some(p) = inputs.geometry.body_part_of(geometry, item, &self.dynamic) {
                    set[p.index()] = true;
                }
            }
            for add in &anim.adds {
                if !inputs.geometry.has_body_part(geometry, add.align) {
                    continue;
                }
                let known = inputs.geometry.has_item(geometry, add.align, add.id)
                    || self.dynamic.iter().any(|d| d.geometry == geometry && d.part == add.align && d.kind == add.id);
                if !known {
                    self.dynamic.push(DynamicItem { geometry, part: add.align, kind: add.id });
                }
                if !self.appended.iter().any(|(k, _)| *k == add.id) {
                    self.appended.push((add.id, add.base.is_empty().then_some(1)));
                }
                set[add.align.index()] = true;
            }
            return set;
        }
        for &kind in inputs.actions.active_parts(&def.part_set) {
            if let Some(p) = inputs.geometry.body_part_of(geometry, kind, &self.dynamic) {
                set[p.index()] = true;
            }
        }
        set
    }

    pub(super) fn append_to_figure(&self, inputs: &Inputs, kind: PartKind) -> Option<Option<u32>> {
        let base = inputs.actions.part(kind);
        if let Some(&(_, static_id)) = self.appended.iter().find(|(k, _)| *k == kind) {
            return Some(static_id.or(base.and_then(|p| p.static_id)));
        }
        base.filter(|p| p.append_to_figure).map(|p| p.static_id)
    }
}
