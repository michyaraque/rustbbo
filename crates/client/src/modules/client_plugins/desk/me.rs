use plugins::api::{Club, Expression, MeHost, Myself, OwnEffect, Posture, Sign};
use plugins::limits::LONGEST_MOTTO;
use plugins::objects::{Dance, Look, Tile, User};
use proto::messages::{ChangeMotto, UpdateFigureData};

use super::avatar::tile_of;
use super::{Desk, short};
use crate::host::Event;
use crate::modules::client_plugins::people::{self, count, dance_number, expression_number, gender_code};
use crate::modules::game_avatar::own_unit;

const EXPRESSION_67_ENABLED: &str = "avatar.expression.67.enabled";
const NO_EFFECT: i32 = -1;

impl Desk<'_, '_> {
    fn may_express(&self, expression: Expression) -> bool {
        let state = &*self.ctx.state;
        let is_vip = state.me.as_ref().is_some_and(|me| me.has_vip());
        match expression {
            Expression::Kiss | Expression::Laugh | Expression::Jump => is_vip,
            Expression::SixSeven => {
                is_vip && state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(EXPRESSION_67_ENABLED))
            }
            _ => true,
        }
    }
}

impl MeHost for Desk<'_, '_> {
    fn walk(&mut self, tile: Tile) {
        self.ctx.send("MoveAvatar", |w| {
            w.int(tile.x).int(tile.y);
        });
    }

    fn look_at(&mut self, tile: Tile) {
        self.ctx.send("LookTo", |w| {
            w.int(tile.x).int(tile.y);
        });
    }

    fn tile(&mut self) -> Option<Tile> {
        self.ctx.state.units.get(own_unit(self.ctx.state)?).map(tile_of)
    }

    fn user(&mut self) -> Option<User> {
        people::me(self.ctx.state)
    }

    fn about(&mut self) -> Option<Myself> {
        let state = &*self.ctx.state;
        let me = state.me.as_ref()?;
        let club = match (me.has_vip(), me.has_club()) {
            (true, _) => Club::Vip,
            (_, true) => Club::Club,
            _ => Club::None,
        };
        Some(Myself {
            id: me.id,
            name: me.name.clone(),
            motto: me.motto.clone(),
            look: people::look(&me.figure, &me.gender),
            club,
            respects_left: count(me.respect_left),
            pet_respects_left: count(me.pet_respect_left),
            rights: people::rights(state.controller_level()),
            home_room: Some(state.home_room).filter(|&room| room > 0),
            room: state.room.as_ref().map(|room| room.room_id),
        })
    }

    fn wear(&mut self, look: &Look) {
        self.ctx.post(&UpdateFigureData { figure: look.figure.clone(), gender: gender_code(look.gender).to_owned() });
    }

    fn change_motto(&mut self, motto: &str) {
        self.ctx.post(&ChangeMotto(short(motto, LONGEST_MOTTO)));
    }

    fn dance(&mut self, dance: Dance) {
        let needs_club = !matches!(dance, Dance::Stop | Dance::Normal);
        if needs_club && !self.ctx.state.me.as_ref().is_some_and(|me| me.has_club()) {
            return;
        }
        self.send_number("Dance", dance_number(dance));
    }

    fn express(&mut self, expression: Expression) {
        let Some(number) = expression_number(expression).filter(|_| self.may_express(expression)) else { return };
        self.send_number("AvatarExpression", number);
    }

    fn hold_sign(&mut self, sign: Sign) {
        let number = Sign::ALL.iter().position(|&known| known == sign).unwrap_or_default();
        self.send_number("Sign", number as i32);
    }

    fn rest(&mut self, posture: Posture) {
        self.send_number("ChangePosture", i32::from(posture == Posture::Sit));
    }

    fn change_home_room(&mut self, room: i32) {
        if room > 0 && self.ctx.state.home_room != room {
            self.send_number("UpdateHomeRoom", room);
        }
    }

    fn drop_hand_item(&mut self) {
        self.ctx.send("DropCarryItem", |_| {});
    }

    fn effects(&mut self) -> Vec<OwnEffect> {
        let now = self.ctx.time();
        let state = &*self.ctx.state;
        let effects = state.avatar_effects.effects().iter().filter_map(|own| {
            Some(OwnEffect {
                effect: people::effect(state, count(own.kind))?,
                amount: count(own.amount),
                seconds_left: (own.active && !own.permanent).then(|| count(own.seconds_left(now))),
                is_on: own.in_use,
            })
        });
        effects.collect()
    }

    fn use_effect(&mut self, number: Option<u32>) {
        let kind = number.map_or(NO_EFFECT, |number| i32::try_from(number).unwrap_or(NO_EFFECT));
        if kind == NO_EFFECT || self.ctx.state.avatar_effects.effects().iter().any(|own| own.kind == kind) {
            self.ctx.emit(Event::SelectAvatarEffect(kind));
        }
    }
}
