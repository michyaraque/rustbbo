use proto::messages::{GetGroupDetails, GroupEntry, StuffValues};
use ui::layout::Node;
use ui::skin::Rect;

use super::attach;
use crate::host::{Boot, Ctx, Event, Frame, State};
use crate::imaging::group_badge::{self, BadgeAsset};
use crate::modules::game_catalog::Catalog;
use crate::windows::dropdown::DropPopup;
use crate::windows::{WindowPainter, droplist};

const SELECTOR: &str = "guildSelectorWidget";
const FORUM_SELECTOR: &str = "guildForumSelectorWidget";
const SELECTOR_VIEW: &str = "guild_selector_widget";
const ITEM_VIEW: &str = "guild_selector_widget_item";
const BADGE: &str = "guildBadgeViewWidget";
const BADGE_VIEW: &str = "guild_badge_view_widget";
const BADGE_IMAGE: &str = "badge";
const MENU: &str = "guild_selector";
const MEMBERS_ONLY: &str = "members_only";
const NAME: &str = "guild_name";
const COLORS: &str = "guild_colors";
const COLORS_BORDER: i32 = 1;
const FIND_GROUPS: &str = "find_groups_button";
const GROUP_BASES: &str = "groups";
const WARNING: &str = "warning_text";
const FORUM_WARNING: &str = "catalog.alert.group_has_forum";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Furni,
    Forum,
}

pub struct GuildSelector {
    purpose: Purpose,
    item: Node,
    groups: Vec<GroupEntry>,
    selected: Option<usize>,
    popup: Option<DropPopup>,
    shown_badge: Option<String>,
}

fn fill(rect: Rect, color: &str) -> Node {
    let color = u32::from_str_radix(color, 16).unwrap_or(0);
    Node { kind: "background".into(), rect, color: Some(color), background: true, params: ui::param::PARENT_CONTEXT, ..Node::default() }
}

fn colors(area: Rect, primary: &str, secondary: &str) -> Vec<Node> {
    let half = area.w / 2 + 1;
    let height = area.h - 2 * COLORS_BORDER;
    vec![
        fill(Rect::new(0, 0, area.w, area.h), "0"),
        fill(Rect::new(COLORS_BORDER, COLORS_BORDER, half - COLORS_BORDER, height), primary),
        fill(Rect::new(half, COLORS_BORDER, area.w - half - COLORS_BORDER, height), secondary),
    ]
}

fn values(group: &GroupEntry) -> StuffValues {
    let parts = ["0", &group.group_id.to_string(), &group.badge_code, &group.primary_color, &group.secondary_color];
    StuffValues::Strings(parts.map(str::to_owned).into())
}

impl GuildSelector {
    pub fn open(ctx: &mut Ctx, page: &mut Node) -> Option<Self> {
        if let Some(warning) = page.find_mut(WARNING) {
            warning.caption.clear();
        }
        attach(ctx, page, BADGE, BADGE_VIEW);
        let (purpose, holder) =
            [(Purpose::Furni, SELECTOR), (Purpose::Forum, FORUM_SELECTOR)].into_iter().find(|(_, holder)| page.find(holder).is_some())?;
        if !attach(ctx, page, holder, SELECTOR_VIEW) {
            return None;
        }
        for name in [MENU, MEMBERS_ONLY] {
            if let Some(node) = page.find_mut(name) {
                node.visible = false;
            }
        }
        ctx.send("GetGuildMemberships", |_| {});
        let item = ctx.state.instantiate(ITEM_VIEW)?;
        Some(Self { purpose, item, groups: Vec::new(), selected: None, popup: None, shown_badge: None })
    }

    pub fn badge(&self) -> Option<&str> {
        self.selected.and_then(|index| self.groups.get(index)).map(|group| group.badge_code.as_str())
    }

    fn receive(&mut self, groups: Vec<GroupEntry>, me: i32, employee: bool) {
        let forum = self.purpose == Purpose::Forum;
        self.groups = groups.into_iter().filter(|group| !forum || group.has_forum || group.owner_id == me || employee).collect();
        self.selected = match self.selected {
            Some(index) => Some(index).filter(|index| *index < self.groups.len()),
            None => self.groups.iter().rposition(|group| group.favourite).or((!self.groups.is_empty()).then_some(0)),
        };
    }

    fn entry(&self, group: &GroupEntry) -> Node {
        let mut node = self.item.clone();
        if let Some(name) = node.find_mut(NAME) {
            name.caption.clone_from(&group.name);
        }
        if let Some(bitmap) = node.find_mut(COLORS) {
            bitmap.kind = "container".into();
            bitmap.children = colors(bitmap.rect, &group.primary_color, &group.secondary_color);
        }
        node
    }

    fn open_popup(&mut self, boot: &Boot, owner: &ui::window::Window, desktop: (i32, i32)) {
        let items = self.groups.iter().map(|group| self.entry(group)).collect();
        self.popup = droplist::open(&boot.content.ui, owner, MENU, items, self.selected, desktop);
    }

    pub fn draw_popup(&mut self, state: &mut State, frame: &mut Frame) {
        let (Some(popup), Some(boot)) = (self.popup.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut popup.window, &mut state.ui);
    }
}

impl Catalog {
    pub(super) fn show_groups(&mut self, ctx: &mut Ctx, groups: Vec<GroupEntry>) {
        let Some(guild) = self.widgets.guild.as_mut() else { return };
        let member = !groups.is_empty();
        let me = ctx.state.me.as_ref();
        guild.receive(groups, me.map_or(-1, |me| me.id), me.is_some_and(|me| me.is_employee()));
        guild.popup = None;
        self.widgets.withheld = !member;
        if let Some(view) = self.view.as_mut() {
            view.window.show(MENU, member);
            view.window.show(MEMBERS_ONLY, !member);
        }
        self.pick_group(ctx);
        let offers = self.page.as_ref().map_or(0, |page| page.offers.len());
        self.select(ctx, (offers > 0).then_some(0));
    }

    fn pick_group(&mut self, ctx: &Ctx) {
        let (Some(guild), Some(view)) = (self.widgets.guild.as_ref(), self.view.as_mut()) else { return };
        let Some(group) = guild.selected.and_then(|index| guild.groups.get(index)) else { return };
        if let Some(menu) = view.window.node_mut(MENU) {
            droplist::show(menu, guild.entry(group));
        }
        if guild.purpose == Purpose::Forum {
            let warning = ctx.state.boot.as_ref().filter(|_| group.has_forum).and_then(|boot| boot.gamedata.texts.get(FORUM_WARNING));
            view.window.caption(WARNING, warning.unwrap_or_default());
        }
        view.window.arrange();
        let (extra, values) = (group.group_id.to_string(), values(group));
        self.choose(ctx, extra, Some(values));
    }

    pub(in crate::modules::game_catalog) fn click_guild_popup(&mut self, ctx: &Ctx, x: i32, y: i32) -> bool {
        let Some(guild) = self.widgets.guild.as_mut() else { return false };
        let Some(popup) = guild.popup.take() else { return false };
        if let Some(index) = popup.picked(x, y) {
            guild.selected = Some(index);
            self.pick_group(ctx);
            return true;
        }
        popup.window.contains(x, y)
    }

    pub(super) fn click_guild(&mut self, ctx: &mut Ctx, path: &[String]) -> bool {
        let (Some(guild), Some(view), Some(boot)) = (self.widgets.guild.as_mut(), self.view.as_ref(), ctx.state.boot.clone()) else {
            return false;
        };
        if path.iter().any(|name| name == BADGE) {
            if let Some(group) = guild.selected.and_then(|index| guild.groups.get(index)) {
                ctx.post(&GetGroupDetails { group_id: group.group_id, open: true });
            }
            return true;
        }
        if path.iter().any(|name| name == FIND_GROUPS) {
            ctx.emit(Event::NavigatorSearch { code: GROUP_BASES });
            return true;
        }
        if !path.iter().any(|name| name == MENU) {
            return false;
        }
        guild.open_popup(&boot, &view.window, ctx.state.ui.desktop);
        true
    }

    pub(in crate::modules::game_catalog) fn hover_guild_popup(&mut self, x: i32, y: i32) {
        if let Some(popup) = self.widgets.guild.as_mut().and_then(|guild| guild.popup.as_mut()) {
            popup.window.hover(x, y, false);
        }
    }

    pub(super) fn prepare_guild(&mut self, ctx: &mut Ctx) {
        let Some(guild) = self.widgets.guild.as_mut() else { return };
        let Some(code) = guild.badge() else { return };
        group_badge::ensure(ctx, code);
        let asset = ctx.state.social.group_badge_assets.get(code).map(BadgeAsset::key);
        if guild.shown_badge.as_deref() != asset
            && let Some(badge) =
                self.view.as_mut().and_then(|view| view.window.node_mut(BADGE)).and_then(|holder| holder.find_mut(BADGE_IMAGE))
        {
            badge.kind = "static_bitmap".into();
            badge.vars.insert("asset_uri".into(), asset.unwrap_or_default().into());
            guild.shown_badge = asset.map(str::to_owned);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(group_id: i32, favourite: bool, has_forum: bool, owner_id: i32) -> GroupEntry {
        GroupEntry { group_id, favourite, has_forum, owner_id, ..GroupEntry::default() }
    }

    fn selector(purpose: Purpose) -> GuildSelector {
        GuildSelector { purpose, item: Node::default(), groups: Vec::new(), selected: None, popup: None, shown_badge: None }
    }

    #[test]
    fn the_favourite_group_is_picked_first() {
        let mut furni = selector(Purpose::Furni);
        furni.receive(vec![group(4, false, false, 9), group(5, true, false, 9)], 1, false);
        assert_eq!(furni.selected, Some(1));
        let mut furni = selector(Purpose::Furni);
        furni.receive(vec![group(4, false, false, 9)], 1, false);
        assert_eq!(furni.selected, Some(0));
        furni.receive(Vec::new(), 1, false);
        assert_eq!(furni.selected, None);
    }

    #[test]
    fn forums_are_sold_to_owners_and_to_groups_that_have_one() {
        let mut forum = selector(Purpose::Forum);
        let groups = vec![group(4, false, false, 9), group(5, false, true, 9), group(6, false, false, 1)];
        forum.receive(groups.clone(), 1, false);
        assert_eq!(forum.groups.iter().map(|group| group.group_id).collect::<Vec<_>>(), [5, 6]);
        forum.receive(groups, 1, true);
        assert_eq!(forum.groups.len(), 3);
    }

    #[test]
    fn the_colours_share_a_bordered_box() {
        let boxes = colors(Rect::new(112, 4, 21, 14), "FFD601", "E8E8E8");
        assert_eq!(
            boxes.iter().map(|node| (node.rect.x, node.rect.w, node.rect.h)).collect::<Vec<_>>(),
            [(0, 21, 14), (1, 10, 12), (11, 9, 12)]
        );
        assert_eq!(boxes[1].color, Some(0xFF_D6_01));
    }
}
