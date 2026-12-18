use proto::messages::{AvatarEffect, AvatarEffectAdded};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outgoing {
    Activated(i32),
    Selected(i32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub kind: i32,
    pub sub_kind: i32,
    pub duration: i32,
    pub amount: i32,
    pub permanent: bool,
    pub active: bool,
    pub in_use: bool,
    stored_seconds_left: i32,
    activated_at: Option<f64>,
}

impl Effect {
    fn new(kind: i32, sub_kind: i32, duration: i32, permanent: bool) -> Self {
        Self {
            kind,
            sub_kind,
            duration,
            amount: 1,
            permanent,
            active: false,
            in_use: false,
            stored_seconds_left: 0,
            activated_at: None,
        }
    }

    pub fn seconds_left(&self, now: f64) -> i32 {
        match self.activated_at.filter(|_| self.active) {
            Some(at) => (self.stored_seconds_left - (now - at).floor() as i32).max(0),
            None => self.stored_seconds_left,
        }
    }

    fn set_active(&mut self, active: bool, now: f64) {
        if active && !self.active {
            self.activated_at = Some(now);
        }
        self.active = active;
    }

    fn one_expired(&mut self) {
        self.amount = (self.amount - 1).max(0);
        self.stored_seconds_left = self.duration;
        self.active = false;
        self.in_use = false;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvatarEffects {
    effects: Vec<Effect>,
    last_activated: i32,
}

impl Default for AvatarEffects {
    fn default() -> Self {
        Self { effects: Vec::new(), last_activated: -1 }
    }
}

impl AvatarEffects {
    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    pub fn has_effect_on(&self) -> bool {
        self.effects.iter().any(|e| e.in_use)
    }

    pub fn last_activated(&self) -> i32 {
        self.last_activated
    }

    fn get_mut(&mut self, kind: i32) -> Option<&mut Effect> {
        self.effects.iter_mut().find(|e| e.kind == kind)
    }

    fn add(&mut self, effect: Effect) {
        match self.get_mut(effect.kind) {
            Some(existing) => existing.amount += 1,
            None => self.effects.push(effect),
        }
    }

    pub fn receive(&mut self, entries: &[AvatarEffect], now: f64) {
        for entry in entries {
            let mut effect = Effect::new(entry.kind, entry.sub_kind, entry.duration, entry.permanent);
            effect.amount = entry.inactive_in_inventory;
            if entry.seconds_left_if_active >= 0 {
                effect.set_active(true, now);
                effect.stored_seconds_left = entry.seconds_left_if_active;
                effect.amount += 1;
            } else if entry.seconds_left_if_active == -1 {
                effect.stored_seconds_left = entry.duration;
            }
            self.add(effect);
        }
    }

    pub fn added(&mut self, m: AvatarEffectAdded) {
        let mut effect = Effect::new(m.kind, m.sub_kind, m.duration, m.permanent);
        effect.stored_seconds_left = m.duration;
        self.add(effect);
    }

    pub fn activated(&mut self, kind: i32, now: f64) {
        if self.get_mut(kind).is_none() {
            return;
        }
        self.stop_using_all(false, false, &mut Vec::new());
        if let Some(effect) = self.get_mut(kind) {
            effect.set_active(true, now);
            effect.in_use = true;
        }
    }

    pub fn expired(&mut self, kind: i32) {
        self.last_activated = -1;
        let Some(at) = self.effects.iter().position(|e| e.kind == kind) else { return };
        if self.effects[at].amount > 1 {
            self.effects[at].one_expired();
        } else {
            self.effects.remove(at);
        }
    }

    pub fn use_effect(&mut self, kind: i32, out: &mut Vec<Outgoing>) {
        self.stop_using_all(false, true, out);
        let Some(effect) = self.get_mut(kind) else { return };
        if !effect.active {
            out.push(Outgoing::Activated(effect.kind));
        }
        if !effect.in_use {
            effect.in_use = true;
            out.push(Outgoing::Selected(kind));
            self.last_activated = kind;
        }
    }

    pub fn stop_using(&mut self, kind: i32, out: &mut Vec<Outgoing>) {
        let Some(effect) = self.get_mut(kind).filter(|e| e.in_use) else { return };
        effect.in_use = false;
        out.push(Outgoing::Selected(-1));
        self.last_activated = -1;
    }

    pub fn stop_using_all(&mut self, send: bool, forget_last: bool, out: &mut Vec<Outgoing>) {
        for effect in &mut self.effects {
            effect.in_use = false;
        }
        if send {
            out.push(Outgoing::Selected(-1));
        }
        if forget_last {
            self.last_activated = -1;
        }
    }

    pub fn reactivate_last(&mut self, out: &mut Vec<Outgoing>) {
        if self.last_activated != -1 {
            self.use_effect(self.last_activated, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: i32, inactive: i32, seconds_left: i32) -> AvatarEffect {
        AvatarEffect {
            kind,
            sub_kind: 0,
            duration: 3600,
            inactive_in_inventory: inactive,
            seconds_left_if_active: seconds_left,
            permanent: false,
        }
    }

    #[test]
    fn an_active_inventory_entry_counts_itself_and_runs_down() {
        let mut fx = AvatarEffects::default();
        fx.receive(&[entry(4, 2, 100), entry(5, 1, -1)], 10.0);
        let [a, b] = fx.effects() else { panic!() };
        assert!(a.active && !a.in_use);
        assert_eq!((a.amount, a.seconds_left(10.0), a.seconds_left(40.9), a.seconds_left(500.0)), (3, 100, 70, 0));
        assert!(!b.active);
        assert_eq!((b.amount, b.seconds_left(99.0)), (1, 3600));
    }

    #[test]
    fn adding_a_known_effect_raises_its_amount() {
        let mut fx = AvatarEffects::default();
        fx.added(AvatarEffectAdded { kind: 9, sub_kind: 0, duration: 60, permanent: false });
        fx.added(AvatarEffectAdded { kind: 9, sub_kind: 0, duration: 60, permanent: false });
        assert_eq!((fx.effects().len(), fx.effects()[0].amount, fx.effects()[0].seconds_left(0.0)), (1, 2, 60));
    }

    #[test]
    fn using_an_inactive_effect_activates_and_selects_it() {
        let mut fx = AvatarEffects::default();
        fx.receive(&[entry(4, 1, -1), entry(6, 1, 30)], 0.0);
        let mut out = Vec::new();
        fx.use_effect(4, &mut out);
        assert_eq!(out, vec![Outgoing::Activated(4), Outgoing::Selected(4)]);
        assert!(fx.has_effect_on());
        assert_eq!(fx.last_activated(), 4);
        out.clear();
        fx.use_effect(6, &mut out);
        assert_eq!(out, vec![Outgoing::Selected(6)]);
        assert!(!fx.effects()[0].in_use && fx.effects()[1].in_use);
    }

    #[test]
    fn stopping_sends_the_empty_selection_once_in_use() {
        let mut fx = AvatarEffects::default();
        fx.receive(&[entry(4, 1, 30)], 0.0);
        let mut out = Vec::new();
        fx.stop_using(4, &mut out);
        assert!(out.is_empty());
        fx.use_effect(4, &mut out);
        out.clear();
        fx.stop_using(4, &mut out);
        assert_eq!((out, fx.last_activated(), fx.has_effect_on()), (vec![Outgoing::Selected(-1)], -1, false));
        let mut out = Vec::new();
        fx.stop_using_all(true, false, &mut out);
        assert_eq!(out, vec![Outgoing::Selected(-1)]);
    }

    #[test]
    fn activation_puts_the_effect_in_use_and_expiry_spends_one() {
        let mut fx = AvatarEffects::default();
        fx.receive(&[entry(4, 2, -1), entry(8, 1, -1)], 0.0);
        fx.activated(4, 5.0);
        assert!(fx.effects()[0].active && fx.effects()[0].in_use);
        fx.expired(4);
        let a = &fx.effects()[0];
        assert_eq!((a.amount, a.active, a.in_use, a.seconds_left(9.0)), (1, false, false, 3600));
        fx.expired(8);
        assert_eq!(fx.effects().len(), 1);
    }

    #[test]
    fn the_last_used_effect_is_used_again() {
        let mut fx = AvatarEffects::default();
        fx.receive(&[entry(4, 1, 30)], 0.0);
        let mut out = Vec::new();
        fx.reactivate_last(&mut out);
        assert!(out.is_empty());
        fx.use_effect(4, &mut out);
        fx.stop_using_all(false, false, &mut out);
        out.clear();
        fx.reactivate_last(&mut out);
        assert_eq!(out, vec![Outgoing::Selected(4)]);
    }
}
