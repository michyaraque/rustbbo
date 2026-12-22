use assets::gamedata::Variables;
use proto::messages::{GetGroupDetails, RoomUser, ToggleStaffPick};
use ui::layout::Node;

use super::confirm::{Confirm, ConfirmAction, ConfirmClick};
use super::info::{self, EMBED_SOURCE, Embed, Flags, InfoClick, InfoView, StaffPick, Thumbnail};
use super::save::{Field, Tab};
use super::editor::{self, RowTemplates, SettingsClick};
use super::users::UserList;
use super::{Focused, NAME, RoomSettings};
use crate::content::UiContent;
use crate::windows::dropdown::{DropPopup, Menus};
use crate::engine::text::TextCache;
use crate::host::{Alert, AlertKind, Ctx, Event, Focus};
use crate::content::localization::fill;
use crate::imaging::room_thumbnail::ThumbnailSource;
use crate::session::notification::HelpRequest;

pub const WHEEL_STEP: i32 = 20;
const COMMUNITY: i32 = 7;
const GUILD_VIEW: &str = "guild_info";
const EMBED_ENABLED: &str = "embed.showInRoomInfo";
const RAID_PROTECTION_LINK: &str = "navigator/raidprotection/";
const THUMBNAIL_CAMERA_LINK: &str = "roomThumbnailCamera/open";

pub fn flag(ctx: &Ctx, key: &str) -> bool {
    let value = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key));
    value.is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
}

pub fn text(ctx: &Ctx, raw: &str) -> String {
    let Some(boot) = ctx.state.boot.as_ref() else { return raw.to_string() };
    ui::layout::localize(raw, |k| boot.gamedata.texts.get(k))
}

fn measure(ui: &UiContent, cache: &mut TextCache) -> impl FnMut(&Node) -> (i32, i32) {
    move |node: &Node| (crate::windows::text_width(ui, cache, node), crate::windows::text_height(ui, cache, node))
}

fn vip(ctx: &Ctx) -> bool {
    ctx.state.me.as_ref().is_some_and(|m| m.has_vip())
}

fn friends(ctx: &Ctx) -> Vec<RoomUser> {
    let mut list: Vec<RoomUser> = ctx.state.friends.values().map(|f| RoomUser { id: f.id, name: f.name.clone() }).collect();
    list.sort_by_cached_key(|u| u.name.to_lowercase());
    list
}

impl RoomSettings {
    pub(super) fn reload_info(&mut self, ctx: &mut Ctx) {
        if self.info.is_none() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        self.nav.controller_level = ctx.state.controller_level();
        let security = ctx.state.me.as_ref().map_or(0, |m| m.security_level);
        let flags = Flags {
            can_edit: self.nav.can_edit(security),
            custom_filter: flag(ctx, "room.custom.filter.enabled"),
            report: flag(ctx, "room.report.enabled"),
            mute_all: flag(ctx, "room_moderation.mute_all.enabled"),
            raid_protection: self.raid_protection,
            staff_pick: self.nav.entered.as_ref().filter(|_| security >= COMMUNITY).map_or(StaffPick::Hidden, |e| StaffPick::shown(e.staff_pick)),
            embed: self.embed(ctx),
            thumbnail: self.thumbnail(&boot.gamedata.variables),
        };
        let texts = &boot.gamedata.texts;
        let localize = |raw: &str| ui::layout::localize(raw, |k| texts.get(k));
        let Some(view) = self.info.as_mut() else { return };
        let tag = &ui.room_settings.tag.root;
        view.refresh(&self.nav, &flags, tag, &localize, &mut measure(ui, &mut ctx.state.text));
        crate::windows::autosize(&mut view.window, ui, &mut ctx.state.text);
        view.refresh(&self.nav, &flags, tag, &localize, &mut measure(ui, &mut ctx.state.text));
    }

    fn embed(&self, ctx: &Ctx) -> Embed {
        if !flag(ctx, EMBED_ENABLED) {
            return Embed::Hidden;
        }
        if !self.embed_expanded {
            return Embed::Collapsed;
        }
        Embed::Expanded { source: self.embed_source(ctx) }
    }

    fn embed_source(&self, ctx: &Ctx) -> String {
        let Some(boot) = ctx.state.boot.as_ref() else { return String::new() };
        let variables = &boot.gamedata.variables;
        let source = variables.expand(&boot.gamedata.texts.get("navigator.embed.src").unwrap_or_default());
        let source = fill(&fill(&source, "roomType", "private"), "embedCode", &variables.get("user.hash").unwrap_or_default());
        fill(&source, "roomId", &self.nav.entered_id().to_string())
    }

    pub(super) fn set_raid_protection(&mut self, ctx: &mut Ctx, available: bool) {
        self.raid_protection = available;
        self.reload_info(ctx);
    }

    fn toggle_staff_pick(&mut self, ctx: &mut Ctx) {
        let Some(entered) = self.nav.entered.as_ref() else { return };
        let (room_id, picked) = (entered.room.id, entered.staff_pick);
        if let Some(view) = self.info.as_mut() {
            view.show_staff_pick(StaffPick::shown(picked).toggled(), &|raw| text(ctx, raw));
        }
        ctx.post(&ToggleStaffPick { room_id, picked });
    }

    fn thumbnail(&self, variables: &Variables) -> Thumbnail {
        let room = self.nav.entered.as_ref().filter(|_| self.thumbnails).map(|entered| &entered.room);
        room.map_or(Thumbnail::Hidden, |room| Thumbnail::Shown { url: ThumbnailSource::new(variables).popup(room) })
    }

    fn add_thumbnail(&mut self, ctx: &mut Ctx) {
        ctx.emit(Event::ClientLink(THUMBNAIL_CAMERA_LINK.into()));
        self.info = None;
        let variables = ctx.state.boot.as_ref().map(|boot| self.thumbnail(&boot.gamedata.variables));
        if let Some(Thumbnail::Shown { url }) = variables {
            ctx.state.assets.release(&url);
        }
    }

    pub(super) fn toggle_info(&mut self, ctx: &mut Ctx) {
        if self.info.take().is_some() || self.nav.entered.is_none() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let guild = ctx.state.instantiate(GUILD_VIEW);
        self.info = Some(InfoView::new(&boot.content.ui.room_settings.info.root, guild));
        self.reload_info(ctx);
        let screen = ctx.state.screen.size();
        if let Some(view) = self.info.as_mut() {
            view.window.center(screen);
        }
    }

    fn click_info(&mut self, ctx: &mut Ctx, path: &[String]) {
        let flat = self.nav.entered_id();
        match info::classify(path) {
            Some(InfoClick::Close) => self.info = None,
            Some(InfoClick::RoomSettings) => {
                self.start_edit(ctx, flat, self.nav.group_id());
                self.info = None;
            }
            Some(InfoClick::MakeHome) => ctx.send("UpdateHomeRoom", |w| {
                w.int(flat);
            }),
            Some(InfoClick::AddFavourite) if self.nav.favourites_full() => {
                let (title, body) = (text(ctx, "${navigator.favouritesfull.title}"), text(ctx, "${navigator.favouritesfull.body}"));
                ctx.emit(Event::NavigatorAlert { title, text: body });
            }
            Some(InfoClick::AddFavourite) => ctx.send("AddFavouriteRoom", |w| {
                w.int(flat);
            }),
            Some(InfoClick::RemoveFavourite) => ctx.send("DeleteFavouriteRoom", |w| {
                w.int(flat);
            }),
            Some(InfoClick::MuteAll) => ctx.send("MuteAllInRoom", |_| {}),
            Some(InfoClick::RemoveRights) => {
                ctx.send("RemoveOwnRoomRightsRoom", |w| {
                    w.int(flat);
                });
                if let Some(view) = self.info.as_mut() {
                    view.window.show("remove_rights_region", false);
                }
            }
            Some(InfoClick::OwnerName) => {
                let owner = self.nav.entered.as_ref().map_or(0, |e| e.room.owner_id);
                ctx.send("GetExtendedProfile", |w| {
                    w.int(owner).bool(true);
                });
            }
            Some(InfoClick::FloorPlanEditor) => {
                ctx.emit(Event::OpenFloorPlanEditor);
                self.info = None;
            }
            Some(InfoClick::ReportRoom) => {
                if let Some(entered) = self.nav.entered.as_ref() {
                    let (room_id, name) = (entered.room.id, entered.room.name.clone());
                    ctx.emit(Event::Help(HelpRequest::ReportRoom { room_id, name }));
                    self.info = None;
                }
            }
            Some(InfoClick::AddThumbnail) => self.add_thumbnail(ctx),
            Some(InfoClick::RoomFilter) => {
                ctx.emit(Event::EditRoomFilter { room_id: flat });
                self.info = None;
            }
            Some(InfoClick::RaidProtection) => {
                ctx.emit(Event::ClientLink(format!("{RAID_PROTECTION_LINK}{flat}")));
                self.info = None;
            }
            Some(InfoClick::StaffPick) => self.toggle_staff_pick(ctx),
            Some(InfoClick::Group) => ctx.post(&GetGroupDetails { group_id: self.nav.group_id(), open: true }),
            Some(InfoClick::Embed) => {
                self.embed_expanded = !self.embed_expanded;
                self.reload_info(ctx);
            }
            Some(InfoClick::EmbedSource) => {
                ctx.state.focus = Some(Focus::tabbed(NAME, EMBED_SOURCE, self.embed_source(ctx)));
                ctx.state.text.field.ignore_press();
            }
            None => {}
        }
    }

    pub(super) fn start_edit(&mut self, ctx: &mut Ctx, flat: i32, group: i32) {
        self.close_settings();
        self.flat_id = flat;
        self.group_id = group;
        ctx.send("GetRoomSettings", |w| {
            w.int(flat);
        });
    }

    pub(super) fn refresh_settings(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let friends = friends(ctx);
        let layouts = &boot.content.ui.room_settings;
        let templates =
            RowTemplates { rights: &layouts.flat_controller.root, friend: &layouts.friend.root, banned: &layouts.banned_user.root };
        let entered = self.nav.entered.is_some();
        let Some(editor) = self.editor.as_mut() else { return };
        editor.form.refresh_tabs();
        let flat = editor.data().room_id;
        if editor.form.tab == Tab::RoomRights && entered {
            if editor.lists.controllers.is_none() {
                editor.lists.controllers = Some(Vec::new());
                ctx.send("GetFlatControllers", |w| {
                    w.int(flat);
                });
            }
            let controllers = editor.lists.controllers.clone().unwrap_or_default();
            let others = editor.friends_without_rights(&friends);
            editor.lists.refresh(&mut editor.form.window, UserList::Rights, &controllers, &templates);
            editor.lists.refresh(&mut editor.form.window, UserList::Friends, &others, &templates);
            let texts = &boot.gamedata.texts;
            for (node, key, shown, total) in [
                ("users_with_rights_txt", "navigator.flatctrls.userswithrights", editor.lists.shown[0].len(), controllers.len()),
                ("friends_txt", "navigator.flatctrls.friends", editor.lists.shown[1].len(), others.len()),
            ] {
                let template = texts.get(key).unwrap_or_else(|| key.to_string());
                editor.form.window.caption(node, fill(&fill(&template, "displayed", &shown.to_string()), "total", &total.to_string()));
            }
        }
        if editor.form.tab == Tab::Moderation {
            if editor.lists.banned.is_none() {
                ctx.send("GetBannedUsersFromRoom", |w| {
                    w.int(flat);
                });
            }
            let banned = editor.lists.banned.clone().unwrap_or_default();
            editor.lists.refresh(&mut editor.form.window, UserList::Banned, &banned, &templates);
        }
        editor.group_disclaimer(&self.nav);
        editor.form.window.arrange();
    }

    pub(super) fn save(&mut self, ctx: &mut Ctx) {
        let vip = vip(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(editor) = self.editor.as_mut() else { return };
        editor.clear_errors();
        match editor.build_save(vip) {
            Ok(save) => ctx.send("SaveRoomSettings", |w| save.write(w)),
            Err(error) => {
                editor.form.switch_to(error.tab);
                let message = text(ctx, error.message);
                self.show_error(ctx, &boot.content.ui, error.field, message);
            }
        }
    }

    pub(super) fn show_error(&mut self, ctx: &mut Ctx, ui: &UiContent, field: Field, message: String) {
        let template = &ui.room_settings.error.root;
        let mut probe = template.find("error_text").cloned().unwrap_or_default();
        probe.caption = message.clone();
        let width = crate::windows::text_width(ui, &mut ctx.state.text, &probe);
        if let Some(editor) = self.editor.as_mut() {
            editor.show_error(template, field, message, width);
        }
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(popup) = self.popup.take() {
            let inside = popup.window.contains(x, y);
            if let (Some(index), Some(editor)) = (popup.picked(x, y), self.editor.as_mut())
                && editor.form.select(popup.menu, index)
            {
                self.save(ctx);
            }
            if inside {
                return;
            }
        }
        let frame = &ctx.state.ui;
        if let Some(confirm) = self.confirm.as_ref().filter(|c| c.window.accepts(frame, x, y)) {
            let (click, action) = (confirm.window.hit(x, y).and_then(|p| Confirm::click(&p)), confirm.action);
            match click {
                Some(ConfirmClick::Ok) => self.confirmed(ctx, action),
                Some(ConfirmClick::Cancel) => self.confirm = None,
                None => {}
            }
            return;
        }
        if let Some(path) = self.editor.as_ref().filter(|e| e.form.window.accepts(frame, x, y)).and_then(|e| e.form.window.hit(x, y)) {
            let click = self.editor.as_ref().and_then(|e| editor::classify(&e.form, &path));
            if let Some(click) = click {
                self.click_settings(ctx, click);
            }
            return;
        }
        if let Some(path) = self.info.as_ref().filter(|i| i.window.accepts(frame, x, y)).and_then(|i| i.window.hit(x, y)) {
            self.click_info(ctx, &path);
        }
    }

    fn confirmed(&mut self, ctx: &mut Ctx, action: ConfirmAction) {
        self.confirm = None;
        match action {
            ConfirmAction::DeleteRoom => {
                let room = self.editor.as_ref().map_or(0, |e| e.data().room_id);
                ctx.send("DeleteRoom", |w| {
                    w.int(room);
                });
                self.close_settings();
            }
            ConfirmAction::RemoveAllRights => {
                let flat = self.flat_id;
                ctx.send("RemoveAllRights", |w| {
                    w.int(flat);
                });
            }
        }
    }

    fn open_confirm(&mut self, ctx: &mut Ctx, action: ConfirmAction, title: &str, message: String) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let title = text(ctx, title);
        self.confirm = Some(Confirm::new(&boot.content.ui.room_settings.confirm.root, action, title, message, ctx.state.screen.size()));
    }

    fn focus(&mut self, ctx: &mut Ctx, focused: Focused) {
        let Some(editor) = self.editor.as_ref() else { return };
        let current = match focused {
            Focused::Field(field) if field.digits_only() && !editor.form.timeout_enabled(field) => return,
            Focused::Field(field) => editor.form.texts[field as usize].clone(),
            Focused::Filter => editor.lists.filter.clone(),
        };
        ctx.state.focus = Some(Focus::new(NAME, focused.input(), current));
        self.focused = Some(focused);
    }

    fn click_settings(&mut self, ctx: &mut Ctx, click: SettingsClick) {
        let vip = vip(ctx);
        let Some(editor) = self.editor.as_mut() else { return };
        match click {
            SettingsClick::Close => self.close_settings(),
            SettingsClick::Tab(tab) if !editor.form.tab_hidden(tab) => {
                editor.form.tab = tab;
                self.refresh_settings(ctx);
            }
            SettingsClick::Tab(_) => {}
            SettingsClick::Input(field) => self.focus(ctx, Focused::Field(field)),
            SettingsClick::Filter => self.focus(ctx, Focused::Filter),
            SettingsClick::Door(door) => {
                editor.form.select_door(door);
                self.save(ctx);
            }
            SettingsClick::Check(check) => {
                if !editor.form.toggle(check) {
                    return;
                }
                if check.behaviour() {
                    editor.form.refresh_behaviour(vip);
                    if editor.form.values().behaviour_ready(vip) {
                        self.save(ctx);
                    }
                } else {
                    self.save(ctx);
                }
            }
            SettingsClick::Menu(menu) => {
                let Some(boot) = ctx.state.boot.clone() else { return };
                self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &editor.form.window, menu, ctx.state.ui.desktop);
            }
            SettingsClick::Delete => self.delete(ctx),
            SettingsClick::RemoveAllRights => {
                let message = text(ctx, "${navigator.flatctrls.removeconfirm.info}");
                self.open_confirm(ctx, ConfirmAction::RemoveAllRights, "${navigator.flatctrls.removeconfirm.title}", message);
            }
            SettingsClick::Unban => {
                let user = editor.lists.selected_ban.and_then(|row| editor.lists.user(UserList::Banned, row)).unwrap_or(0);
                let flat = self.flat_id;
                if user > 0 {
                    ctx.send("UnbanUserFromRoom", |w| {
                        w.int(user).int(flat);
                    });
                }
            }
            SettingsClick::User(list, row) => {
                let Some(user) = editor.lists.user(list, row) else { return };
                match list {
                    UserList::Friends => ctx.send("AssignRights", |w| {
                        w.int(user);
                    }),
                    UserList::Rights => ctx.send("RemoveRights", |w| {
                        w.int(1).int(user);
                    }),
                    UserList::Banned => {
                        editor.lists.selected_ban = Some(row);
                        editor.lists.hover(&mut editor.form.window, UserList::Banned, None);
                    }
                }
            }
            SettingsClick::UserInfo(list, row) => {
                if let Some(user) = editor.lists.user(list, row).filter(|u| *u > 0) {
                    ctx.send("GetExtendedProfile", |w| {
                        w.int(user).bool(true);
                    });
                }
            }
            SettingsClick::BuildersFaq => log::info!("room settings: builders club faq is not ported yet"),
        }
    }

    fn delete(&mut self, ctx: &mut Ctx) {
        let alert = |title: &str, body: &str| Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: body.into() });
        if self.flat_id == self.nav.home_room {
            ctx.emit(alert("${navigator.delete.homeroom.title}", "${navigator.delete.homeroom.body}"));
            return;
        }
        if self.group_id > 0 {
            ctx.emit(alert("${group.deletebase.title}", "${group.deletebase.body}"));
            return;
        }
        let Some(name) = self.editor.as_ref().map(|e| e.data().name.clone()) else { return };
        let message = fill(&text(ctx, "${navigator.roomsettings.deleteroom.confirm.message}"), "room_name", &name);
        self.open_confirm(ctx, ConfirmAction::DeleteRoom, "${navigator.roomsettings}", message);
    }
}
