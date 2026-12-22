use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::{
    BlockUser, DeselectFavouriteGroup, ExtendedProfile, GetExtendedProfile, GetGroupDetails, GetRelationshipStatusInfo, GetSelectedBadges,
    GroupDetails, MAX_WORN_BADGES, RelationshipStatusInfo, SelectFavouriteGroup, UnblockUser, UserBadges, WornBadge,
};
use render::Quad;
use ui::window::Window;

use super::{Dialog, event_log};
use super::images::BadgeImages;
use super::profile_view::{self as view, Action, BADGE_SLOTS, DEFAULT_FIGURE, Header, RELATIONSHIPS};
use super::view::Texts;
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event, Frame};
use crate::session::badges::{Details, Rarity, badge_description, badge_name, format_owner_count, rarity_label_key, rarity_tag_color, shows_owner_count};
use crate::modules::game_messenger::time::friendly_key;
use crate::imaging::portrait::{Faces, HeadImage};
use crate::windows::WindowPainter;

const TRACKING_CATEGORY: &str = "HabboGroups";
const ROOMS_SEARCH: &str = "hotel_view";
const ACTIVITY_POINTS: &str = "activity.point.display.enabled";
const RELATIONSHIPS_ENABLED: &str = "relationship.status.enabled";
const UNCOMMON_ENABLED: &str = "badge_rarity.uncommon";
const FRIEND_BAR_CATEGORY: &str = "Navigation";
const FRIEND_BAR_TYPE: &str = "Friend Bar";
const FIND_FRIENDS_ACTION: &str = "find_friends_btn_click";
const FRIENDLY_THRESHOLD: f64 = 3.0;
const NAME_CHANGE_LINK: &str = "avatareditor/namechange";
const AVATAR_EDITOR_LINK: &str = "avatareditor/open";
const BADGES_LINK: &str = "inventory/open/badges";
const SOUTH_EAST: u8 = 2;
const SOUTH_WEST: u8 = 4;
const AVATAR: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
const HEAD: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_WEST, head_only: true };

#[derive(Default)]
struct Figure {
    source: String,
    parsed: Vec<FigureEntry>,
    quads: Vec<Quad>,
    size: (i32, i32),
    parts: usize,
}

impl Figure {
    fn set(&mut self, figure: &str) {
        let figure = if figure.is_empty() { DEFAULT_FIGURE } else { figure };
        if self.source != figure {
            self.source = figure.to_string();
            self.parsed = parse_figure(figure);
            self.size = (0, 0);
        }
    }
}

struct Hovered {
    slot: usize,
    window: Window,
    placed: bool,
}

#[derive(Default)]
pub struct Profile {
    dialog: Dialog,
    data: Option<ExtendedProfile>,
    selected: i32,
    group: Option<GroupDetails>,
    refresh_pending: bool,
    activate: bool,
    badge_update_expected: bool,
    relationship_update_expected: bool,
    badges: [Option<WornBadge>; BADGE_SLOTS],
    relationships: Option<RelationshipStatusInfo>,
    hovered: Option<Hovered>,
    composer: Composer,
    avatar: Figure,
    heads: [Figure; RELATIONSHIPS.len()],
}

fn texts(ctx: &Ctx) -> Option<Texts> {
    ctx.state.boot.as_ref().map(|b| Texts(b.gamedata.clone()))
}

pub fn last_login(texts: &Texts, seconds: i32) -> String {
    if seconds == -1 {
        return "-".into();
    }
    let (key, amount) = friendly_key(seconds as f64, ".ago", FRIENDLY_THRESHOLD);
    texts.with(&key, &[("amount", &amount.to_string())])
}

pub fn worn_slots(badges: &UserBadges) -> [Option<WornBadge>; BADGE_SLOTS] {
    let mut out: [Option<WornBadge>; BADGE_SLOTS] = Default::default();
    for b in &badges.badges {
        let slot = b.slot - 1;
        if (0..MAX_WORN_BADGES as i32).contains(&slot) {
            out[slot as usize] = Some(b.clone());
        }
    }
    out
}

impl Profile {
    pub fn visible(&self) -> bool {
        self.dialog.visible()
    }

    pub fn window(&self) -> Option<&Window> {
        self.dialog.window.as_ref().filter(|w| w.visible)
    }

    pub fn window_mut(&mut self) -> Option<&mut Window> {
        self.dialog.window.as_mut()
    }

    pub fn group(&self) -> Option<&GroupDetails> {
        self.group.as_ref()
    }

    pub fn badge_codes(&self) -> impl Iterator<Item = &str> + Clone {
        let groups = self.data.iter().flat_map(|d| &d.groups).map(|g| g.badge_code.as_str());
        groups.chain(self.group.iter().map(|g| g.badge_code.as_str()))
    }

    fn own(&self, ctx: &Ctx) -> bool {
        let id = ctx.state.me.as_ref().map_or(0, |m| m.id);
        self.data.as_ref().is_some_and(|d| d.user_id == id)
    }

    pub fn on_profile(&mut self, ctx: &mut Ctx, data: ExtendedProfile, images: &mut BadgeImages) {
        if !data.open_window {
            return;
        }
        self.badge_update_expected = true;
        self.relationship_update_expected = true;
        let refreshing = self.visible() && self.data.as_ref().is_some_and(|d| d.user_id == data.user_id);
        if data.group(self.selected).is_none() {
            self.selected = data.groups.first().map_or(0, |g| g.group_id);
        }
        self.data = Some(data);
        if self.selected > 0 {
            ctx.post(&GetGroupDetails { group_id: self.selected, open: false });
        }
        self.refresh(ctx, refreshing, images);
        if let Some(w) = self.dialog.window.as_mut() {
            w.visible = true;
            self.activate = !self.refresh_pending;
        }
        self.refresh_pending = false;
    }

    pub fn on_profile_changed(&mut self, ctx: &mut Ctx, user_id: i32) {
        if self.visible() && self.data.as_ref().is_some_and(|d| d.user_id == user_id) {
            ctx.post(&GetExtendedProfile { user_id, open: true });
            self.refresh_pending = true;
        }
    }

    pub fn update_visible(&mut self, ctx: &mut Ctx, user_id: i32) {
        if self.visible() && self.data.as_ref().is_some_and(|d| d.user_id != user_id) {
            ctx.post(&GetExtendedProfile { user_id, open: true });
        }
    }

    pub fn on_group_details(&mut self, ctx: &mut Ctx, group: &GroupDetails, images: &mut BadgeImages) -> bool {
        if self.selected != group.group_id || self.dialog.window.is_none() {
            return false;
        }
        let (Some(boot), Some(texts)) = (ctx.state.boot.clone(), texts(ctx)) else { return false };
        let badge = images.asset(ctx, &group.badge_code);
        let permissions = super::details::Permissions {
            deletion_enabled: texts.flag(super::DELETION_ENABLED),
            moderator: ctx.state.me.as_ref().is_some_and(|m| m.security_level >= super::MODERATOR),
        };
        let ui = &boot.content.ui;
        let cache = &mut ctx.state.text;
        let Some(window) = self.dialog.window.as_mut() else { return false };
        view::set_group_panel(window, view::group_panel(&ui.groups));
        super::details::fill(window, group, &texts, badge.as_deref(), &permissions, |node| crate::windows::text_height(ui, cache, node));
        crate::windows::autosize(window, ui, &mut ctx.state.text);
        self.group = Some(group.clone());
        true
    }

    pub fn on_relationships(&mut self, ctx: &Ctx, info: &RelationshipStatusInfo) {
        if self.data.is_none() || !self.relationship_update_expected {
            return;
        }
        self.relationships = Some(info.clone());
        self.refresh_relationships(ctx);
        self.relationship_update_expected = false;
    }

    pub fn on_badges(&mut self, badges: &UserBadges) {
        let Some(data) = self.data.as_ref() else { return };
        if !self.badge_update_expected || self.dialog.window.is_none() || data.user_id != badges.user_id {
            return;
        }
        self.badges = worn_slots(badges);
        if let Some(window) = self.dialog.window.as_mut() {
            for (slot, badge) in self.badges.iter().enumerate() {
                view::set_badge(window, slot, badge.as_ref().map(|b| b.code.as_str()));
            }
        }
        self.badge_update_expected = false;
    }

    fn refresh(&mut self, ctx: &mut Ctx, refreshing: bool, images: &mut BadgeImages) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(user_id) = self.data.as_ref().map(|d| d.user_id) else { return };
        if self.dialog.window.is_none() {
            self.dialog.window = Some(view::build(&boot.content.ui.groups));
            self.dialog.placed = false;
        }
        if !refreshing {
            self.clear_badges();
        }
        self.relationship_update_expected = true;
        self.badge_update_expected = true;
        ctx.post(&GetRelationshipStatusInfo(user_id));
        ctx.post(&GetSelectedBadges(user_id));
        self.refresh_header(ctx);
        self.refresh_groups(ctx, images);
    }

    fn clear_badges(&mut self) {
        self.badges = Default::default();
        self.hovered = None;
        if let Some(window) = self.dialog.window.as_mut() {
            for slot in 0..BADGE_SLOTS {
                view::set_badge(window, slot, None);
            }
        }
    }

    fn can_ask(&self, ctx: &Ctx) -> bool {
        let Some(data) = self.data.as_ref() else { return false };
        ctx.state.social.can_ask_for_friend(data.user_id, ctx.state.friends.contains_key(&data.user_id))
    }

    fn refresh_header(&mut self, ctx: &mut Ctx) {
        let Some(texts) = texts(ctx) else { return };
        let own = self.own(ctx);
        let can_ask = self.can_ask(ctx);
        let (Some(data), Some(window)) = (self.data.as_ref(), self.dialog.window.as_mut()) else { return };
        let header = Header {
            texts: &texts,
            own,
            can_ask,
            blocked: ctx.state.social.is_blocked(data.user_id),
            activity_points: texts.flag(ACTIVITY_POINTS),
            last_login: last_login(&texts, data.last_access_seconds),
        };
        view::fill_header(window, data, &header);
        self.avatar.set(&data.figure);
        if let Some(boot) = ctx.state.boot.as_ref() {
            crate::windows::autosize(window, &boot.content.ui, &mut ctx.state.text);
        }
        window.arrange();
    }

    fn refresh_groups(&mut self, ctx: &mut Ctx, images: &mut BadgeImages) {
        let (Some(boot), Some(texts)) = (ctx.state.boot.clone(), texts(ctx)) else { return };
        let own = self.own(ctx);
        let (Some(data), Some(window)) = (self.data.as_ref(), self.dialog.window.as_mut()) else { return };
        view::fill_groups(window, &boot.content.ui.groups, data, own, |code| images.asset(ctx, code), &texts);
        if data.groups.is_empty() {
            self.group = None;
        }
        view::select_group(window, data, self.selected);
        crate::windows::autosize(window, &boot.content.ui, &mut ctx.state.text);
    }

    fn refresh_relationships(&mut self, ctx: &Ctx) {
        let Some(texts) = texts(ctx).filter(|t| t.flag(RELATIONSHIPS_ENABLED)) else { return };
        let (Some(info), Some(window)) = (self.relationships.as_ref(), self.dialog.window.as_mut()) else { return };
        view::fill_relationships(window, info, &texts);
        for (figure, (status, _)) in self.heads.iter_mut().zip(RELATIONSHIPS) {
            if let Some(entry) = info.get(status).filter(|e| e.friend_count > 0) {
                figure.set(&entry.random_friend_figure);
            }
        }
    }

    pub fn close(&mut self) {
        self.hovered = None;
        self.dialog.close();
    }

    pub fn on_confirmed(&mut self, ctx: &mut Ctx, action: ConfirmAction) {
        let Some(user_id) = self.data.as_ref().map(|d| d.user_id) else { return };
        match action {
            ConfirmAction::BlockUser(id) if id == user_id => {
                ctx.post(&BlockUser(id));
                if let Some(w) = self.dialog.window.as_mut() {
                    w.show("blocked_container", true);
                }
            }
            ConfirmAction::UnblockUser(id) if id == user_id => {
                ctx.post(&UnblockUser(id));
                if let Some(w) = self.dialog.window.as_mut() {
                    w.show("blocked_container", false);
                }
            }
            ConfirmAction::FindFriends => {
                ctx.send("FindNewFriends", |_| {});
                event_log(ctx, FRIEND_BAR_CATEGORY, FRIEND_BAR_TYPE, FIND_FRIENDS_ACTION);
                self.close();
            }
            _ => {}
        }
    }

    pub fn act(&mut self, ctx: &mut Ctx, action: Action) {
        let Some(data) = self.data.clone() else { return };
        let confirm = |ctx: &mut Ctx, kind: AlertKind, key: &str| {
            ctx.emit(Event::Alert(Alert { kind, title: format!("${{{key}.title}}"), summary: format!("${{{key}.desc}}") }));
        };
        match action {
            Action::Close => self.close(),
            Action::AddFriend => {
                if self.can_ask(ctx) {
                    ctx.emit(Event::AskForFriend { id: data.user_id, name: data.name.clone() });
                    if let Some(d) = self.data.as_mut() {
                        d.friend_request_sent = true;
                    }
                    self.refresh_header(ctx);
                }
            }
            Action::Rooms => ctx.emit(Event::NavigatorSearchFilter { code: ROOMS_SEARCH, filter: format!("owner:{}", data.name) }),
            Action::Block => confirm(ctx, AlertKind::ConfirmThen(ConfirmAction::BlockUser(data.user_id)), "extendedprofile.block_player"),
            Action::Unblock => {
                confirm(ctx, AlertKind::ConfirmThen(ConfirmAction::UnblockUser(data.user_id)), "extendedprofile.unblock_player")
            }
            Action::Relationship(status) => {
                let friend = self.relationships.as_ref().and_then(|r| r.get(status)).map_or(0, |e| e.random_friend_id);
                if friend > 0 {
                    ctx.post(&GetExtendedProfile { user_id: friend, open: true });
                } else {
                    ctx.emit(Event::Alert(Alert {
                        kind: AlertKind::AlertThen(ConfirmAction::FindFriends),
                        title: "${extendedprofile.add.friends.alert.title}".into(),
                        summary: "${extendedprofile.add.friends.alert.body}".into(),
                    }));
                }
            }
            Action::SelectGroup(i) => {
                let Some(group) = data.groups.get(i) else { return };
                self.selected = group.group_id;
                ctx.post(&GetGroupDetails { group_id: group.group_id, open: false });
                event_log(ctx, TRACKING_CATEGORY, &group.group_id.to_string(), "select");
                if let Some(w) = self.dialog.window.as_mut() {
                    view::select_group(w, &data, self.selected);
                }
            }
            Action::MakeFavourite(i) => {
                let Some(group) = data.groups.get(i) else { return };
                ctx.post(&SelectFavouriteGroup(group.group_id));
                event_log(ctx, TRACKING_CATEGORY, &group.group_id.to_string(), "make favourite");
                self.selected = group.group_id;
            }
            Action::ClearFavourite(i) => {
                let Some(group) = data.groups.get(i) else { return };
                ctx.post(&DeselectFavouriteGroup(group.group_id));
                event_log(ctx, TRACKING_CATEGORY, &group.group_id.to_string(), "clear favourite");
                self.selected = group.group_id;
            }
            Action::ChangeName if !self.own(ctx) => {}
            Action::ChangeName => ctx.emit(Event::ClientLink(NAME_CHANGE_LINK.into())),
            Action::ChangeLooks => ctx.emit(Event::ClientLink(AVATAR_EDITOR_LINK.into())),
            Action::ChangeBadges => ctx.emit(Event::ClientLink(BADGES_LINK.into())),
            Action::BadgeCount => ctx.emit(Event::ClientLink(super::badge_leaderboard_link(
                super::LEADERBOARD_TOTAL_BADGES,
                super::LEADERBOARD_DEFAULT_RARITY,
                super::LEADERBOARD_DEFAULT_PAGE,
            ))),
            Action::ViewGroups => ctx.emit(Event::NavigatorSearch { code: super::GUILD_BASE_SEARCH }),
        }
    }

    pub fn hover_badge(&mut self, ctx: &Ctx, slot: Option<usize>) {
        let Some(slot) = slot.filter(|&s| self.badges[s].is_some()) else {
            self.hovered = None;
            return;
        };
        if self.hovered.as_ref().is_some_and(|h| h.slot == slot) {
            return;
        }
        let (Some(boot), Some(texts), Some(badge)) = (ctx.state.boot.as_ref(), texts(ctx), self.badges[slot].as_ref()) else { return };
        let lookup = |k: &str| boot.gamedata.texts.get(k);
        let uncommon = texts.flag(UNCOMMON_ENABLED);
        let rarity = texts.get(rarity_label_key(badge.rarity, uncommon));
        let details = Details {
            name: badge_name(lookup, &badge.code),
            description: badge_description(lookup, &ctx.state.badge_limits, &badge.code),
            rarity: Some(Rarity { label: texts.with(crate::session::badges::RARITY_BADGE, &[("rarity", &rarity)]), color: rarity_tag_color(badge.rarity, uncommon) }),
            owners: shows_owner_count(badge.owner_count)
                .then(|| texts.with(crate::session::badges::OWNER_COUNT, &[("count", &format_owner_count(badge.owner_count))])),
        };
        self.hovered = Some(Hovered { slot, window: view::badge_details(&boot.content.ui.groups, &details), placed: false });
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.dialog.press(x, y);
    }

    pub fn release(&mut self) {
        self.dialog.drag = None;
    }

    pub fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        self.dialog.hover(x, y);
        let slot = self.window().and_then(|w| w.hit(x, y)).and_then(|p| view::badge_slot(&p));
        self.hover_badge(ctx, slot);
    }

    fn draw_figures(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let template = &boot.content.ui.groups.profile.root;
        let head_names = RELATIONSHIPS.map(|(_, n)| view::head_slot(n));
        let mut placed: Vec<(&str, HeadImage)> = Vec::new();
        let avatar = &mut self.avatar;
        let size = faces.at_origin(&mut self.composer, &avatar.parsed, AVATAR, &mut avatar.quads);
        if size != (0, 0) && size != avatar.size {
            avatar.size = size;
            if let (Some(window), Some(base)) = (self.dialog.window.as_mut(), template.find(view::AVATAR_SLOT).map(|n| n.rect)) {
                view::fit_figure(window, view::AVATAR_SLOT, base, size);
            }
        }
        for (head, name) in self.heads.iter_mut().zip(&head_names) {
            if head.source.is_empty() {
                head.set(DEFAULT_FIGURE);
            }
            let size = faces.at_origin(&mut self.composer, &head.parsed, HEAD, &mut head.quads);
            if size == (0, 0) || (size, head.quads.len()) == (head.size, head.parts) {
                continue;
            }
            (head.size, head.parts) = (size, head.quads.len());
            placed.extend(faces.head_image(&mut self.composer, &head.parsed, HEAD).map(|image| (name.as_str(), image)));
        }
        if let Some(window) = self.dialog.window.as_mut() {
            for (name, image) in placed {
                if let Some(slot) = template.find(name).map(|n| n.rect) {
                    view::place_head(window, name, slot, image);
                }
            }
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.visible() {
            return;
        }
        self.draw_figures(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let screen = ctx.state.screen.size();
        self.dialog.center(screen);
        let group_pending = self.selected > 0 && self.group.as_ref().is_none_or(|g| g.group_id != self.selected);
        if let Some(w) = self.dialog.window.as_mut() {
            view::set_loading(w, self.badge_update_expected, self.relationship_update_expected, group_pending);
        }
        let badge_rect = self.hovered.as_ref().and_then(|h| self.dialog.window.as_ref()?.rect_of(&format!("badge_{}", h.slot)));
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let head_names: [String; RELATIONSHIPS.len()] = RELATIONSHIPS.map(|(_, n)| view::head_slot(n));
        let mut slots: Vec<(&str, &[Quad])> = vec![(view::AVATAR_SLOT, self.avatar.quads.as_slice())];
        slots.extend(head_names.iter().zip(&self.heads).map(|(n, f)| (n.as_str(), f.quads.as_slice())));
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        if let Some(w) = self.dialog.window.as_mut() {
            painter.window(w, &mut state.ui);
            if self.activate {
                state.ui.activate(w.id());
                self.activate = false;
            }
        }
        if let (Some(hovered), Some(rect)) = (self.hovered.as_mut(), badge_rect) {
            if !hovered.placed {
                crate::windows::autosize(&mut hovered.window, ui, painter.text);
                crate::session::badges::fit_details(&mut hovered.window);
                hovered.placed = true;
            }
            let h = hovered.window.root.rect.h;
            hovered.window.origin = (rect.x + rect.w, rect.y + (rect.h - h) / 2);
            painter.window(&mut hovered.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worn_badges_keep_their_details_by_slot() {
        let badge = |slot: i32, code: &str| WornBadge { slot, code: code.into(), owner_count: 9, rarity: 2 };
        let slots = worn_slots(&UserBadges { user_id: 1, badges: vec![badge(2, "ACH_B"), badge(6, "OUT")] });
        assert_eq!(slots[1].as_ref().map(|b| (b.code.as_str(), b.rarity)), Some(("ACH_B", 2)));
        assert!(slots[0].is_none() && slots[4].is_none());
    }

    #[test]
    fn last_login_uses_the_three_unit_threshold() {
        let mut gamedata = assets::gamedata::Gamedata {
            variables: Default::default(),
            texts: Default::default(),
            furnidata: Default::default(),
            resources: Default::default(),
            pets: Default::default(),
        };
        gamedata.texts.set("friendlytime.minutes.ago", "%amount% min");
        let texts = Texts(std::sync::Arc::new(gamedata));
        assert_eq!(last_login(&texts, -1), "-");
        assert_eq!(last_login(&texts, 7200), "120 min");
    }
}
