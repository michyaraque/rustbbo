use crate::engine::options::{Switch, Lent};
use crate::host::{Ctx, Event};
use crate::modules::game_sound::{SoundRequest, VolumeKind};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Loans {
    bubble: Option<i32>,
    volumes: [Option<f32>; VolumeKind::ALL.len()],
    settings: Lent,
}

impl Loans {
    pub fn speak_with(&mut self, ctx: &mut Ctx, style: i32) {
        self.bubble = Some(style);
        ctx.state.chat_style.lent = Some(style);
    }

    pub fn hear_at(&mut self, ctx: &mut Ctx, kind: VolumeKind, level: f32) {
        self.volumes[kind as usize] = Some(level);
        ctx.emit(Event::Sound(SoundRequest::Lend(kind, level)));
    }

    pub fn set(&mut self, ctx: &mut Ctx, setting: Switch, is_on: bool) {
        self.settings.lend(setting, is_on);
        ctx.state.lent.lend(setting, is_on);
    }

    pub fn reset(&mut self, ctx: &mut Ctx, setting: Switch) {
        if self.settings.of(setting).is_some() {
            self.settings.end(setting);
            ctx.state.lent.end(setting);
        }
    }

    pub fn give_back<'a>(self, ctx: &mut Ctx, others: impl Iterator<Item = &'a Self> + Clone) {
        if self.bubble.is_some() {
            let lent = &mut ctx.state.chat_style.lent;
            *lent = lent.and(others.clone().filter_map(|other| other.bubble).last());
        }
        for kind in VolumeKind::ALL.into_iter().filter(|&kind| self.volumes[kind as usize].is_some()) {
            let other = others.clone().filter_map(|other| other.volumes[kind as usize]).last();
            ctx.emit(Event::Sound(SoundRequest::GiveBack(kind, other)));
        }
        let lent = &mut ctx.state.lent;
        for setting in Switch::ALL.into_iter().filter(|&setting| self.settings.of(setting).is_some()) {
            if lent.of(setting).is_none() {
                continue;
            }
            match others.clone().filter_map(|other| other.settings.of(setting)).last() {
                Some(is_on) => lent.lend(setting, is_on),
                None => lent.end(setting),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use framework::Bus;

    use super::*;
    use crate::engine::Engine;
    use crate::host::Client;

    #[test]
    fn a_setting_goes_back_to_the_one_of_the_player() {
        let mut engine = Engine::new(Default::default(), |_| {});
        let mut bus = Bus::<Client>::default();
        let ctx = &mut Ctx { state: &mut engine.state, bus: &mut bus, module: "test" };
        let through = Switch::ClickThrough;
        let (mut first, mut second) = (Loans::default(), Loans::default());
        first.set(ctx, through, true);
        second.set(ctx, through, false);
        assert!(!ctx.state.is_on(through));
        second.give_back(ctx, [first].iter());
        assert!(ctx.state.is_on(through) && !ctx.state.options.click_through_avatars, "another plugin still wants it, and it is not saved");
        first.give_back(ctx, [].iter());
        assert!(!ctx.state.is_on(through));
        first.set(ctx, Switch::Performance, true);
        ctx.state.show_performance(false);
        first.give_back(ctx, [second].iter());
        assert!(!ctx.state.is_on(Switch::Performance), "the player has the last word");
    }

    #[test]
    fn the_player_gets_their_bubble_back_unless_they_chose_another() {
        let mut engine = Engine::new(Default::default(), |_| {});
        let mut bus = Bus::<Client>::default();
        let ctx = &mut Ctx { state: &mut engine.state, bus: &mut bus, module: "test" };
        ctx.state.chat_style.preferred = 3;
        let (mut first, mut second) = (Loans::default(), Loans::default());
        first.speak_with(ctx, 10);
        second.speak_with(ctx, 20);
        assert_eq!(ctx.state.chat_style.lent, Some(20));
        second.give_back(ctx, [first].iter());
        assert_eq!(ctx.state.chat_style.lent, Some(10), "another plugin still wants it");
        ctx.state.chat_style.lent = None;
        first.give_back(ctx, [second].iter());
        assert_eq!((ctx.state.chat_style.lent, ctx.state.chat_style.chosen, ctx.state.chat_style.preferred), (None, None, 3));
    }
}
