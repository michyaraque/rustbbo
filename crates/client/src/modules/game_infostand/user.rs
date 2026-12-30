use std::sync::Arc;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::{
    ChangeMotto, GetExtendedProfile, GetRelationshipStatusInfo, GetSelectedBadges, MAX_WORN_BADGES, RelationshipStatusInfo, UnitKind,
    UserBadges, WornCollectibles,
};
use ui::window::Window;

use super::badge_glows::{self, BadgeGlows};
use super::bot_view::{self, Kind};
use super::{added, place};
use super::worn_collectibles::WornCards;
use super::user_view::{self, AVATAR_SLOT, BADGE_SLOTS, CLOSE, Content, MOTTO_EDITED_COLOR, MOTTO_UNCHANGED_COLOR};
use crate::host::{Access, Ctx, Event, Focus, Frame, State};
use crate::content::localization::{Params, fill};
use crate::imaging::group_badge::BadgeAsset;
use crate::imaging::portrait::Faces;
use crate::imaging::still::subject;
use crate::modules::game_avatar::moving;
use crate::windows::WindowPainter;
use crate::windows::path::has;
use crate::windows::reading::Reading;

const OWNER: &str = "game_infostand";
const MOTTO_FIELD: &str = "motto";
const MOTTO_CHANGE_MIN_INTERVAL: f64 = 2.0;
const MAX_MOTTO_CHARS: usize = 38;
const MAX_HAND_ITEM: u32 = 999_999;
const SOUTHWEST: u8 = 4;
const ROOM_CONTROLLER: i32 = 1;
const MODERATOR: i32 = 5;
const PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: SOUTHWEST, head_only: false };
const DETAILS_VIEW: &str = "badge_details";
const GROUP_BADGE: &str = "badge_group";
const BADGE_PREFIX: &str = "badge_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hovered {
    Badge(usize),
    Group,
}

struct BadgeDetails {
    target: Hovered,
    window: Window,
    placed: bool,
}

fn hovered(path: &[String]) -> Option<Hovered> {
    path.iter().rev().find_map(|p| match p.as_str() {
        GROUP_BADGE => Some(Hovered::Group),
        _ => p.strip_prefix(BADGE_PREFIX).and_then(|i| i.parse().ok()).filter(|&i| i < BADGE_SLOTS).map(Hovered::Badge),
    })
}

fn node_name(target: Hovered) -> String {
    match target {
        Hovered::Badge(slot) => format!("{BADGE_PREFIX}{slot}"),
        Hovered::Group => GROUP_BADGE.into(),
    }
}

#[derive(Default)]
pub struct UserStand {
    window: Option<Window>,
    index: i32,
    user_id: i32,
    own: bool,
    badges: [Option<String>; BADGE_SLOTS],
    rarities: [(i32, i32); BADGE_SLOTS],
    badges_loaded: bool,
    details: Option<BadgeDetails>,
    relationships: Option<RelationshipStatusInfo>,
    reading: Reading,
    pending_motto: Option<String>,
    last_motto_change: Option<f64>,
    shown: Option<Content>,
    shown_subject: Option<u64>,
    requested_badge: Option<String>,
    composer: Composer,
    figure: Vec<FigureEntry>,
    figure_source: String,
    quads: Vec<render::Quad>,
    avatar_template: ui::skin::Rect,
    avatar_size: (i32, i32),
    kind: Kind,
    glows: BadgeGlows,
    worn: WornCollectibles,
    cards: WornCards,
}

fn flag(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

fn typed_motto(state: &State) -> Option<&str> {
    state.focus.as_ref().filter(|focus| focus.is(OWNER, MOTTO_FIELD)).map(|focus| focus.text.as_str())
}

fn reading_motto(focus: &Focus) -> bool {
    focus.owner == OWNER && focus.access == Access::Read
}

fn prepare_motto(window: &mut Window, own: bool) {
    if !own
        && let Some(motto) = window.node_mut("motto_text")
    {
        motto.vars.insert("editable".into(), "false".into());
    }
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

pub fn rarities(badges: &UserBadges) -> [(i32, i32); BADGE_SLOTS] {
    let mut out = [(0, 0); BADGE_SLOTS];
    for b in &badges.badges {
        let slot = b.slot - 1;
        if (0..MAX_WORN_BADGES as i32).contains(&slot) {
            out[slot as usize] = (b.rarity, b.owner_count);
        }
    }
    out
}

pub fn is_blocked(state: &State, index: i32) -> bool {
    state.units.get(index).is_some_and(|unit| unit.info.kind == UnitKind::User && state.social.is_blocked(unit.info.web_id))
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
        let changed = !self.shows(index) || self.user_id != user_id || self.kind != kind;
        ctx.state.focus.take_if(|focus| reading_motto(focus) || (changed && focus.is(OWNER, MOTTO_FIELD)));
        if changed {
            self.badges = Default::default();
            self.glows.clear();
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
        self.own = kind == Kind::User && ctx.state.me.as_ref().is_some_and(|m| m.id == user_id);
        prepare_motto(&mut window, self.own);
        if kind == Kind::User {
            self.worn.clone_from(&unit.info.collectibles);
            self.cards.update(&mut window, &self.worn, &boot.gamedata.furnidata);
        }
        self.avatar_template = window.root.find(AVATAR_SLOT).map(|n| n.rect).unwrap_or_default();
        self.avatar_size = (0, 0);
        added::add_to(&mut window);
        self.window = Some(window);
        self.shown = None;
        self.index = index;
        self.user_id = user_id;
        self.pending_motto = None;
        self.kind = kind;
        match kind {
            Kind::User => {
                ctx.post(&GetSelectedBadges(user_id));
                ctx.post(&GetRelationshipStatusInfo(user_id));
            }
            Kind::Bot | Kind::Rentable => self.badges[0] = Some(bot_view::BOT_BADGE.into()),
        }
        true
    }

    fn follow_worn(&mut self, state: &State) {
        let (Some(unit), Some(window), Some(boot)) = (state.units.get(self.index), self.window.as_mut(), state.boot.as_ref()) else { return };
        if self.kind != Kind::User || unit.info.collectibles == self.worn {
            return;
        }
        self.worn.clone_from(&unit.info.collectibles);
        if let Some(image) = window.node_mut(AVATAR_SLOT) {
            image.rect = self.avatar_template;
        }
        self.cards.update(window, &self.worn, &boot.gamedata.furnidata);
        self.avatar_template = window.root.find(AVATAR_SLOT).map(|n| n.rect).unwrap_or_default();
        self.avatar_size = (0, 0);
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::KeyDown { .. } | Event::Press { .. } = event {
            let at = if let Event::Press { x, y } = *event { (x as i32, y as i32) } else { (0, 0) };
            let path = self.window.as_ref().and_then(|window| window.hit(at.0, at.1)).unwrap_or_default();
            self.cards.event(&ctx.state.ui, &path, event);
            if matches!(event, Event::Press { .. })
                && self.shown.as_ref().is_some_and(|content| !content.motto.is_empty())
                && let Some(window) = self.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, at.0, at.1))
            {
                self.reading.press(OWNER, window, at, &mut ctx.state.focus);
            }
        }
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        self.cards.close();
        self.window = None;
        self.details = None;
        self.glows.clear();
        ctx.state.focus.take_if(|focus| focus.is(OWNER, MOTTO_FIELD) || reading_motto(focus));
    }

    pub fn badges(&mut self, ctx: &Ctx, badges: &UserBadges) {
        if self.kind != Kind::User || badges.user_id != self.user_id {
            return;
        }
        let (slots, rarities) = (slots(badges), rarities(badges));
        let showing = self.badges_loaded;
        if showing && self.badges.iter().any(Option::is_some) && slots.iter().all(Option::is_none) {
            return;
        }
        let play = !showing || slots != self.badges || rarities != self.rarities;
        self.badges = slots;
        self.rarities = rarities;
        self.badges_loaded = true;
        self.details = None;
        if play {
            self.glows.clear();
            for slot in 0..BADGE_SLOTS {
                self.play_glow(ctx, slot);
            }
        }
    }

    fn play_glow(&mut self, ctx: &Ctx, slot: usize) {
        let Some(code) = self.badges[slot].as_deref() else { return };
        let uncommon = flag(ctx, crate::session::badges::UNCOMMON_ENABLED);
        if let Some(color) = crate::session::badges::glow_color(self.rarities[slot].0, uncommon) {
            let url = crate::modules::game_inventory::badges_view::badge_url(code);
            self.glows.play(slot, color, url, ctx.time() * 1000.0);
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
        let hand_item = unit.carry.map(|c| c.item).filter(|i| *i < MAX_HAND_ITEM).map(|item| {
            let name = text(ctx, &format!("handitem{item}")).unwrap_or_else(|| format!("handitem{item}"));
            text(ctx, "infostand.text.handitem").unwrap_or_default().fill_param("item", &name)
        });
        let rentable = unit.info.rentable.as_ref().filter(|_| self.kind == Kind::Rentable);
        let owner = rentable
            .filter(|r| r.owner_id > -1)
            .map(|r| text(ctx, "infostand.text.botowner").unwrap_or_default().fill_param("name", &r.owner_name));
        let buttons = rentable.map_or_else(Vec::new, |r| {
            let room = ctx.state.room.as_ref();
            bot_view::rentable_buttons(
                r.owner_id,
                bot_view::Viewer {
                    room_owner: room.is_some_and(|v| v.rights.owner),
                    any_controller: ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR),
                    controller: ctx.state.controller_level() >= ROOM_CONTROLLER,
                    play_testing: ctx.state.is_play_testing(),
                },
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

    fn limit_typed_motto(&self, ctx: &mut Ctx) {
        let typed = ctx.state.focus.as_mut().filter(|f| self.kind == Kind::User && f.is(OWNER, MOTTO_FIELD));
        if let Some(focus) = typed.filter(|focus| focus.text.chars().count() > MAX_MOTTO_CHARS) {
            focus.text = focus.text.chars().take(MAX_MOTTO_CHARS).collect();
        }
    }

    fn subject(&self, state: &State) -> Option<u64> {
        let info = &state.units.get(self.index).filter(|_| self.kind == Kind::User)?.info;
        let carried = state.units.get(self.index)?.carry.map(|carry| carry.item);
        let boot = state.boot.as_ref().map(|boot| Arc::as_ptr(&boot.gamedata) as usize);
        let code = state.social.group_badges.get(&info.group_id);
        let badge = code.and_then(|code| state.social.group_badge_assets.get(code)).map(BadgeAsset::key);
        Some(subject((
            (boot, self.index, self.own, &info.name, &info.figure, info.achievement_score, carried),
            (&info.motto, &self.pending_motto, typed_motto(state)),
            (&self.badges, self.badges_loaded, code, badge),
        )))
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
        let motto = match typed_motto(ctx.state) {
            Some(typed) => (typed.to_owned(), MOTTO_EDITED_COLOR, true),
            None => {
                let current = self.pending_motto.clone().filter(|m| *m != unit.info.motto).unwrap_or_else(|| unit.info.motto.clone());
                match current.is_empty() && self.own {
                    true => (placeholder, MOTTO_EDITED_COLOR, false),
                    false => (current, MOTTO_UNCHANGED_COLOR, false),
                }
            }
        };
        let score = flag(ctx, "activity.point.display.enabled").then(|| unit.info.achievement_score.to_string());
        let hand_item = unit.carry.map(|c| c.item).filter(|i| *i < MAX_HAND_ITEM).map(|item| {
            let name = text(ctx, &format!("handitem{item}")).unwrap_or_else(|| format!("handitem{item}"));
            text(ctx, "infostand.text.handitem").unwrap_or_default().fill_param("item", &name)
        });
        let code = ctx.state.social.group_badges.get(&unit.info.group_id).filter(|c| !c.is_empty()).cloned();
        let group_badge = code.as_ref().and_then(|c| ctx.state.social.group_badge_assets.get(c)).map(|asset| asset.key().to_owned());
        let wanted = code.filter(|c| group_badge.is_none() && self.requested_badge.as_ref() != Some(c));
        let content = Content {
            name: unit.info.name.clone(),
            motto: motto.0,
            user_id: unit.user_id(),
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
        if ctx.state.modifiers.ctrl {
            let writing = ctx.state.focus.as_mut().filter(|f| f.is(OWNER, MOTTO_FIELD) && f.access == Access::Edit);
            if let Some(focus) = writing.filter(|f| f.text.chars().count() < MAX_MOTTO_CHARS) {
                focus.insert("\r");
            }
            return;
        }
        if self.kind != Kind::User || !self.can_edit(ctx) {
            return;
        }
        let Some(focus) = ctx.state.focus.take_if(|f| f.is(OWNER, MOTTO_FIELD) && f.access == Access::Edit) else { return };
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

    pub fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let path = self.window.as_ref().and_then(|w| w.hit(x, y)).unwrap_or_default();
        self.cards.hover(ctx, &path, x, y);
        let target = hovered(&path).filter(|t| self.has_details(ctx, *t));
        if target == self.details.as_ref().map(|d| d.target) {
            return;
        }
        if let Some(Hovered::Badge(slot)) = target {
            self.play_glow(ctx, slot);
        }
        self.details = target.and_then(|t| self.badge_details(ctx, t));
    }

    fn has_details(&self, ctx: &Ctx, target: Hovered) -> bool {
        if self.kind != Kind::User {
            return false;
        }
        match target {
            Hovered::Badge(slot) => self.badges[slot].is_some(),
            Hovered::Group => ctx.state.units.get(self.index).is_some_and(|u| u.info.group_id >= 0),
        }
    }

    fn badge_details(&self, ctx: &mut Ctx, target: Hovered) -> Option<BadgeDetails> {
        let boot = ctx.state.boot.clone()?;
        let texts = &boot.gamedata.texts;
        let lookup = |k: &str| texts.get(k);
        let details = match target {
            Hovered::Badge(slot) => {
                let code = self.badges[slot].as_deref()?;
                let (rarity, owners) = self.rarities[slot];
                let uncommon = flag(ctx, crate::session::badges::UNCOMMON_ENABLED);
                let label = lookup(crate::session::badges::rarity_label_key(rarity, uncommon)).unwrap_or_default();
                let owner_text = lookup(crate::session::badges::OWNER_COUNT).unwrap_or_default();
                crate::session::badges::Details {
                    name: crate::session::badges::badge_name(lookup, code),
                    description: crate::session::badges::badge_description(lookup, &ctx.state.badge_limits, code),
                    rarity: Some(crate::session::badges::Rarity {
                        label: fill(&lookup(crate::session::badges::RARITY_BADGE).unwrap_or_default(), "rarity", &label),
                        color: crate::session::badges::rarity_tag_color(rarity, uncommon),
                    }),
                    owners: crate::session::badges::shows_owner_count(owners)
                        .then(|| fill(&owner_text, "count", &crate::session::badges::format_owner_count(owners))),
                }
            }
            Hovered::Group => crate::session::badges::Details {
                name: ctx.state.units.get(self.index)?.info.group_name.clone(),
                description: String::new(),
                rarity: None,
                owners: None,
            },
        };
        let state = &mut *ctx.state;
        let mut window = state.views.window(DETAILS_VIEW, &boot.content.ui, texts, &mut state.text, &[])?;
        crate::session::badges::fill_details(&mut window, &details);
        Some(BadgeDetails { target, window, placed: false })
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(path) = self.window.as_ref().and_then(|w| w.hit(x, y)) else { return };
        let has = |name: &str| has(&path, name);
        if has(CLOSE) {
            return self.close(ctx);
        }
        if self.kind == Kind::Rentable && has("pick") {
            let id = self.user_id;
            ctx.send("RemoveBotFromFlat", |w| {
                w.int(id);
            });
        }
        if self.kind == Kind::Rentable && has("move") {
            moving::start_move(ctx, self.index);
        }
        if self.kind == Kind::Rentable && has("rotate") {
            moving::rotate(ctx, self.index);
        }
        if self.kind != Kind::User {
            return;
        }
        if self.cards.click(ctx.state, &path) {
            return;
        }
        if has(GROUP_BADGE) {
            if let Some(group_id) = ctx.state.units.get(self.index).map(|u| u.info.group_id).filter(|id| *id >= 0) {
                ctx.emit(Event::ShowGroupBadgeInfo { group_id });
            }
        } else if has("profile_link") || has("avatar_image_profile_link") {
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
        let Some(unit) = ctx.state.units.get(self.index).filter(|unit| unit.info.web_id == self.user_id) else {
            self.close(ctx);
            return;
        };
        ctx.state.focus.take_if(|f| reading_motto(f) && f.text != unit.info.motto);
        self.limit_typed_motto(ctx);
        let subject = self.subject(ctx.state);
        let is_current = self.shown.is_some() && subject.is_some() && self.shown_subject == subject;
        let content = if is_current { None } else { self.content(ctx) };
        self.shown_subject = subject;
        self.follow_worn(ctx.state);
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.clone() else { return };
        let Some(window) = self.window.as_mut() else { return };
        if let Some(content) = content.filter(|content| self.shown.as_ref() != Some(content)) {
            match self.kind {
                Kind::Rentable => {
                    bot_view::apply_rentable(window, &content, &boot.content.ui, &mut state.text);
                    super::pet_view::fit(window);
                }
                _ => {
                    user_view::apply(window, &content, &boot.content.ui, &mut state.text);
                    user_view::relationships(window, self.relationships.as_ref(), &boot.gamedata, &boot.content.ui, &mut state.text);
                    user_view::fit(window);
                }
            }
            self.shown = Some(content);
        }
        self.reading.sync(OWNER, window, state.focus.as_ref());
        let fit = if self.kind == Kind::Rentable { super::pet_view::fit } else { user_view::fit };
        added::follow(window, &state.additions.stand, fit);
        state.hud.infostand = Some(place(window, &state.screen));
        added::give(window, &mut state.additions.stand);
        window.lets_clicks_through = state.placing.is_some();
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let size = faces.at_origin(&mut self.composer, &self.figure, PORTRAIT, &mut self.quads);
        if size != (0, 0) && size != self.avatar_size {
            self.avatar_size = size;
            user_view::fit_avatar(window, self.avatar_template, size);
        }
        self.glows.update(window, state, &mut frame.overlay, now_ms);
        let glows = &self.glows;
        let slots: [(&str, &[render::Quad]); BADGE_SLOTS + 1] = std::array::from_fn(|i| match i {
            0 => (AVATAR_SLOT, self.quads.as_slice()),
            i => (badge_glows::NODES[i - 1], glows.quads(i - 1)),
        });
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .dressed_when_lit(user_view::hover_name);
        if glows.active() {
            painter = painter.without_placeholders();
        }
        painter.window(window, &mut state.ui);
        self.cards.draw(state, window, frame, now_ms / 1000.0);
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        let Some(details) = self.details.as_mut() else { return };
        let Some(rect) = window.rect_of(&node_name(details.target)) else { return };
        if !details.placed {
            crate::windows::autosize(&mut details.window, &boot.content.ui, painter.text);
            crate::session::badges::fit_details(&mut details.window);
            details.placed = true;
        }
        let size = (details.window.root.rect.w, details.window.root.rect.h);
        details.window.origin = (rect.x - size.0, rect.y + (rect.h - size.1) / 2);
        painter.window(&mut details.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use proto::messages::WornBadge;
    use ui::edit::Key;

    fn motto_stand(kind: Kind, own: bool, motto: &str) -> (UserStand, Event) {
        let markup = match kind {
            Kind::User => include_str!("views/user_view.html"),
            Kind::Bot => include_str!("views/bot_view.html"),
            Kind::Rentable => include_str!("views/rentable_bot_view.html"),
        };
        let mut window = user_view::prepare(&crate::views::fixture(markup));
        let field = if kind == Kind::Rentable { "description_text" } else { "motto_text" };
        prepare_motto(&mut window, own);
        window.caption(field, motto.to_owned());
        if kind == Kind::Rentable {
            bot_view::prepare_rentable(&mut window);
            super::super::pet_view::fit(&mut window);
        } else {
            user_view::fit(&mut window);
        }
        let rect = window.rect_of(field).unwrap();
        let press = Event::Press { x: (rect.x + 5) as f32, y: (rect.y + 10) as f32 };
        let shown = Some(Content { motto: motto.into(), ..Content::default() });
        (UserStand { kind, own, window: Some(window), shown, ..UserStand::default() }, press)
    }

    #[test]
    fn player_and_bot_mottos_can_be_selected_and_copied_but_never_edited_or_submitted() {
        let mut engine = Engine::new(Default::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: OWNER };
        let motto = "Café and stars ★".repeat(3);
        for kind in [Kind::User, Kind::Bot] {
            let (mut stand, press) = motto_stand(kind, false, &motto);
            stand.event(&mut ctx, &press);
            assert!(ctx.state.focus.as_ref().is_some_and(reading_motto), "{kind:?}");
            assert_eq!(typed_motto(ctx.state), None);
            stand.limit_typed_motto(&mut ctx);
            ctx.state.edit(Key::SelectAll, Default::default());
            stand.event(&mut ctx, &press);
            assert_eq!(ctx.state.edit(Key::Copy, Default::default()).clipboard.as_deref(), Some(motto.as_str()));
            for key in [Key::Cut, Key::Backspace, Key::Delete] {
                assert_eq!(ctx.state.edit(key, Default::default()), Default::default());
            }
            assert!(!ctx.state.type_text("paste"));
            stand.submit(&mut ctx);
            assert_eq!(ctx.state.focus.as_ref().unwrap().text, motto);
            assert_eq!(stand.pending_motto, None);
            stand.close(&mut ctx);
            assert!(ctx.state.focus.is_none());
        }
        ctx.bus.outbox.drain(|name, _| assert_ne!(name, "ChangeMotto"));
    }

    #[test]
    fn reading_skips_empty_mottos_rentable_descriptions_and_the_owners_editor() {
        let mut engine = Engine::new(Default::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: OWNER };
        for (kind, motto) in [(Kind::User, ""), (Kind::Bot, ""), (Kind::Rentable, "hello")] {
            let (mut stand, press) = motto_stand(kind, false, motto);
            stand.event(&mut ctx, &press);
            assert!(ctx.state.focus.is_none());
        }
        let (mut stand, press) = motto_stand(Kind::User, true, "hello");
        stand.event(&mut ctx, &press);
        assert!(ctx.state.focus.is_none());
        ctx.state.focus = Some(Focus::new(OWNER, MOTTO_FIELD, "a".repeat(MAX_MOTTO_CHARS)));
        assert!(ctx.state.type_text("b"));
        stand.limit_typed_motto(&mut ctx);
        assert_eq!(typed_motto(ctx.state).unwrap(), "a".repeat(MAX_MOTTO_CHARS));
    }

    #[test]
    fn ctrl_enter_breaks_the_line_of_the_motto_being_written_instead_of_saving_it() {
        let mut engine = Engine::new(Default::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: OWNER };
        let (mut stand, _) = motto_stand(Kind::User, true, "hello");
        ctx.state.focus = Some(Focus::new(OWNER, MOTTO_FIELD, "hello"));
        ctx.state.modifiers.ctrl = true;
        stand.submit(&mut ctx);
        assert!(ctx.state.type_text("world"));
        assert_eq!(typed_motto(ctx.state), Some("hello\rworld"));
        ctx.state.focus = Some(Focus::new(OWNER, MOTTO_FIELD, "a".repeat(MAX_MOTTO_CHARS)));
        stand.submit(&mut ctx);
        assert_eq!(typed_motto(ctx.state).unwrap(), "a".repeat(MAX_MOTTO_CHARS), "a full motto takes no line");
        ctx.state.focus = Some(Focus::reading(OWNER, MOTTO_FIELD, "hello"));
        stand.submit(&mut ctx);
        assert_eq!(ctx.state.focus.as_ref().unwrap().text, "hello", "nor does a motto that is only read");
        ctx.bus.outbox.drain(|name, _| assert_ne!(name, "ChangeMotto"));
    }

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

    #[test]
    fn badges_and_the_group_shield_are_hover_targets() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(hovered(&path(&["frame", "info_border", "badge_3"])), Some(Hovered::Badge(3)));
        assert_eq!(hovered(&path(&["frame", "info_border", "badge_group"])), Some(Hovered::Group));
        assert_eq!(hovered(&path(&["frame", "info_border", "badge_9"])), None);
        assert_eq!(hovered(&path(&["frame", "motto_text"])), None);
        assert_eq!(node_name(Hovered::Badge(1)), "badge_1");
        let badge = |slot: i32, rarity: i32, owners: i32| WornBadge { slot, code: "ACH_A".into(), owner_count: owners, rarity };
        let worn = UserBadges { user_id: 3, badges: vec![badge(2, 4, 120), badge(7, 6, 1)] };
        assert_eq!(rarities(&worn)[1], (4, 120));
        assert_eq!(rarities(&worn)[0], (0, 0));
    }
}
