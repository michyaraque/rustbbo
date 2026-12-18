use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::{
    ChangeMotto, GetExtendedProfile, GetRelationshipStatusInfo, GetSelectedBadges, MAX_WORN_BADGES, RelationshipStatusInfo, UnitKind,
    UserBadges,
};
use ui::window::Window;

use super::bot_view::{self, Kind};
use super::place;
use super::user_view::{self, AVATAR_SLOT, BADGE_SLOTS, CLOSE, Content, MOTTO_EDITED_COLOR, MOTTO_UNCHANGED_COLOR};
use crate::host::{Ctx, Event, Focus, Frame};
use crate::portrait::Faces;
use crate::windows::WindowPainter;

const OWNER: &str = "game_infostand";
const MOTTO_FIELD: &str = "motto";
const MOTTO_CHANGE_MIN_INTERVAL: f64 = 2.0;
const MAX_MOTTO_CHARS: usize = 38;
const MAX_HAND_ITEM: u32 = 999_999;
const SOUTHWEST: u8 = 4;
const ROOM_CONTROLLER: i32 = 1;
const MODERATOR: i32 = 5;
const PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: SOUTHWEST, head_only: false };

#[derive(Default)]
pub struct UserStand {
    window: Option<Window>,
    index: i32,
    user_id: i32,
    own: bool,
    badges: [Option<String>; BADGE_SLOTS],
    badges_loaded: bool,
    relationships: Option<RelationshipStatusInfo>,
    pending_motto: Option<String>,
    last_motto_change: Option<f64>,
    shown: Option<Content>,
    requested_badge: Option<String>,
    composer: Composer,
    figure: Vec<FigureEntry>,
    figure_source: String,
    quads: Vec<render::Quad>,
    avatar_template: ui::skin::Rect,
    avatar_size: (i32, i32),
    kind: Kind,
}

fn flag(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

fn text(ctx: &Ctx, key: &str) -> Option<String> {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key))
}

pub fn slots(badges: &UserBadges) -> [Option<String>; BADGE_SLOTS] {
    let mut out: [Option<String>; BADGE_SLOTS] = Default::default();
    for b in &badges.badges {
        let slot = b.slot - 1;
        if (0..MAX_WORN_BADGES as i32).contains(&slot) && !b.code.is_empty() {
            out[slot as usize] = Some(b.code.clone());
        }
    }
    out
}

impl UserStand {
    pub fn is_open(&self) -> bool {
        self.window.is_some()
    }

    pub fn shows(&self, index: i32) -> bool {
        self.is_open() && self.index == index
    }

    pub fn open(&mut self, ctx: &mut Ctx, index: i32) -> bool {
        let Some(unit) = ctx.state.units.get(index) else { return false };
        let kind = match unit.info.kind {
            UnitKind::User => Kind::User,
            UnitKind::Bot => Kind::Bot,
            UnitKind::RentableBot => Kind::Rentable,
            _ => return false,
        };
        let Some(boot) = ctx.state.boot.as_ref() else { return false };
        let user_id = unit.info.web_id;
        if !self.shows(index) || self.user_id != user_id || self.kind != kind {
            self.badges = Default::default();
            self.badges_loaded = kind != Kind::User;
            self.relationships = None;
        }
        let ui = &boot.content.ui;
        let template = match kind {
            Kind::User => &ui.user_view,
            Kind::Bot => &ui.pets.bot_view,
            Kind::Rentable => &ui.pets.rentable_bot_view,
        };
        let mut window = user_view::prepare(&template.root);
        if kind == Kind::Rentable {
            bot_view::prepare_rentable(&mut window);
        }
        self.avatar_template = window.root.find(AVATAR_SLOT).map(|n| n.rect).unwrap_or_default();
        self.avatar_size = (0, 0);
        self.window = Some(window);
        self.shown = None;
        self.index = index;
        self.user_id = user_id;
        self.own = ctx.state.me.as_ref().is_some_and(|m| m.id == user_id);
        self.pending_motto = None;
        self.kind = kind;
        match kind {
            Kind::User => {
                ctx.post(&GetSelectedBadges(user_id));
                ctx.post(&GetRelationshipStatusInfo(user_id));
            }
            Kind::Bot => self.badges[0] = Some(bot_view::BOT_BADGE.into()),
            Kind::Rentable => self.badges[0] = Some(bot_view::RENTABLE_BOT_BADGE.into()),
        }
        true
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        self.window = None;
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(OWNER, MOTTO_FIELD)) {
            ctx.state.focus = None;
        }
    }

    pub fn badges(&mut self, badges: &UserBadges) {
        if self.kind == Kind::User && badges.user_id == self.user_id {
            self.badges = slots(badges);
            self.badges_loaded = true;
        }
    }

    pub fn relationships(&mut self, info: RelationshipStatusInfo) {
        if self.kind == Kind::User && info.user_id == self.user_id {
            self.relationships = Some(info);
            self.shown = None;
        }
    }

    fn can_edit(&self, ctx: &Ctx) -> bool {
        self.own && flag(ctx, "infostand.motto.change.enabled")
    }

    fn bot_content(&self, ctx: &Ctx) -> Option<Content> {
        let unit = ctx.state.units.get(self.index)?;
        let hand_item = unit.carry.map(|(item, _)| item).filter(|i| *i > 0 && *i < MAX_HAND_ITEM).map(|item| {
            let name = text(ctx, &format!("handitem{item}")).unwrap_or_else(|| format!("handitem{item}"));
            text(ctx, "infostand.text.handitem").unwrap_or_default().replace("%item%", &name)
        });
        let rentable = unit.info.rentable.as_ref().filter(|_| self.kind == Kind::Rentable);
        let owner = rentable.filter(|r| r.owner_id > -1).map(|r| text(ctx, "infostand.text.botowner").unwrap_or_default().replace("%name%", &r.owner_name));
        let buttons = rentable.map_or_else(Vec::new, |r| {
            let room = ctx.state.room.as_ref();
            bot_view::rentable_buttons(
                r.owner_id,
                room.is_some_and(|v| v.rights.owner),
                ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR),
                room.is_some_and(|v| v.rights.controller >= ROOM_CONTROLLER),
            )
        });
        Some(Content {
            name: unit.info.name.clone(),
            motto: unit.info.motto.clone(),
            motto_color: MOTTO_UNCHANGED_COLOR,
            badges: self.badges.clone(),
            hand_item,
            owner,
            buttons,
            ..Default::default()
        })
    }

    fn content(&mut self, ctx: &mut Ctx) -> Option<Content> {
        let figure = &ctx.state.units.get(self.index)?.info.figure;
        if self.figure_source != *figure {
            self.figure_source = figure.clone();
            self.figure = parse_figure(figure);
        }
        if self.kind != Kind::User {
            return self.bot_content(ctx);
        }
        let unit = ctx.state.units.get(self.index)?;
        let placeholder = text(ctx, "infostand.motto.change").unwrap_or_default();
        let editing = ctx.state.focus.as_mut().filter(|f| f.is(OWNER, MOTTO_FIELD));
        let motto = match editing {
            Some(focus) => {
                if focus.text.chars().count() > MAX_MOTTO_CHARS {
                    focus.text = focus.text.chars().take(MAX_MOTTO_CHARS).collect();
                }
                (focus.text.clone(), MOTTO_EDITED_COLOR, true)
            }
            None => {
                let current = self.pending_motto.clone().filter(|m| *m != unit.info.motto).unwrap_or_else(|| unit.info.motto.clone());
                match current.is_empty() && self.own {
                    true => (placeholder, MOTTO_EDITED_COLOR, false),
                    false => (current, MOTTO_UNCHANGED_COLOR, false),
                }
            }
        };
        let score = flag(ctx, "activity.point.display.enabled").then(|| unit.info.achievement_score.to_string());
        let hand_item = unit.carry.map(|(item, _)| item).filter(|i| *i > 0 && *i < MAX_HAND_ITEM).map(|item| {
            let name = text(ctx, &format!("handitem{item}")).unwrap_or_else(|| format!("handitem{item}"));
            text(ctx, "infostand.text.handitem").unwrap_or_default().replace("%item%", &name)
        });
        let code = ctx.state.social.group_badges.get(&unit.info.group_id).filter(|c| !c.is_empty()).cloned();
        let group_badge = code.as_ref().and_then(|c| ctx.state.social.group_badge_assets.get(c)).cloned();
        let wanted = code.filter(|c| group_badge.is_none() && self.requested_badge.as_ref() != Some(c));
        let content = Content {
            name: unit.info.name.clone(),
            motto: motto.0,
            motto_color: motto.1,
            motto_caret: motto.2,
            editable: self.own,
            badges: self.badges.clone(),
            badges_loading: !self.badges_loaded,
            group_badge,
            score,
            hand_item,
            relationships_enabled: flag(ctx, "relationship.status.enabled"),
            owner: None,
            buttons: Vec::new(),
        };
        if let Some(code) = wanted {
            self.requested_badge = Some(code.clone());
            ctx.emit(Event::GroupBadgeImage { code });
        }
        Some(content)
    }

    pub fn submit(&mut self, ctx: &mut Ctx) {
        let Some(focus) = ctx.state.focus.take().filter(|f| f.is(OWNER, MOTTO_FIELD)) else { return };
        let now = ctx.time();
        let placeholder = text(ctx, "infostand.motto.change").unwrap_or_default();
        let ready = self.last_motto_change.is_none_or(|t| now - t > MOTTO_CHANGE_MIN_INTERVAL);
        if ready && focus.text != placeholder {
            ctx.post(&ChangeMotto(focus.text.clone()));
            self.last_motto_change = Some(now);
            self.pending_motto = Some(focus.text);
        } else {
            ctx.state.focus = Some(focus);
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some(w) = self.window.as_mut() {
            w.hover(x, y, false);
            user_view::hover_name(w);
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(path) = self.window.as_ref().and_then(|w| w.hit(x, y)) else { return };
        let has = |name: &str| path.iter().any(|p| p == name);
        if has(CLOSE) {
            return self.close(ctx);
        }
        if self.kind == Kind::Rentable && has("pick") {
            let id = self.user_id;
            ctx.send("RemoveBotFromFlat", |w| {
                w.int(id);
            });
        }
        if self.kind != Kind::User {
            return;
        }
        if has("profile_link") || has("avatar_image_profile_link") {
            ctx.post(&GetExtendedProfile { user_id: self.user_id, open: true });
        } else if let Some(status) = user_view::relationship_link(&path) {
            if let Some(friend) = self.relationships.as_ref().and_then(|r| r.get(status)) {
                ctx.post(&GetExtendedProfile { user_id: friend.random_friend_id, open: true });
            }
        } else if has("motto_text") && self.can_edit(ctx) {
            let current = ctx.state.units.get(self.index).map(|u| u.info.motto.clone()).unwrap_or_default();
            ctx.state.focus = Some(Focus::new(OWNER, MOTTO_FIELD, current));
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.window.is_none() {
            return;
        }
        let Some(content) = self.content(ctx) else {
            self.close(ctx);
            return;
        };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.clone() else { return };
        let Some(window) = self.window.as_mut() else { return };
        if self.shown.as_ref() != Some(&content) {
            match self.kind {
                Kind::Rentable => {
                    bot_view::apply_rentable(window, &content, &boot.content.ui, &mut state.text);
                    super::pet_view::fit(window);
                }
                _ => {
                    user_view::apply(window, &content, &boot.content.ui, &mut state.text);
                    user_view::relationships(window, self.relationships.as_ref(), &boot.gamedata);
                    user_view::fit(window);
                }
            }
            self.shown = Some(content);
        }
        place(window, &state.screen);
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let size = faces.at_origin(&mut self.composer, &self.figure, PORTRAIT, &mut self.quads);
        if size != (0, 0) && size != self.avatar_size {
            self.avatar_size = size;
            user_view::fit_avatar(window, self.avatar_template, size);
        }
        let slots = [(AVATAR_SLOT, self.quads.as_slice())];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::WornBadge;

    #[test]
    fn worn_badges_fill_their_one_based_slots() {
        let badge = |slot: i32, code: &str| WornBadge { slot, code: code.into(), owner_count: 0, rarity: 0 };
        let worn = UserBadges { user_id: 3, badges: vec![badge(1, "ACH_A"), badge(3, "ACH_C"), badge(9, "OUT")] };
        let slots = slots(&worn);
        assert_eq!(slots[0].as_deref(), Some("ACH_A"));
        assert_eq!(slots[1], None);
        assert_eq!(slots[2].as_deref(), Some("ACH_C"));
        assert!(slots[3..].iter().all(Option::is_none));
    }
}
