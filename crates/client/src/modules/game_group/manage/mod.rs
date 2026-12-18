mod colors;
mod data;
mod dialogs;
mod editor;
mod editor_view;
mod input;
mod layers;
mod window;
mod parts;
mod pictures;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GroupEditorData, GuildCreated, GuildCreationInfo, GuildEditInfo};
use proto::wire::Reader;

use self::data::{Data, RIGHTS_ADMINS, RIGHTS_MEMBERS, Step};
use self::dialogs::{Dialog, DialogClick};
use self::input::Click;
use self::window::{Manage, texts};
use crate::dropdown::DropPopup;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Focus, Frame, tab_next};
use crate::windows::WindowPainter;

pub const NAME: &str = "game_group_manage";
const EDIT_FAIL_CLUB: i32 = 2;
const WHEEL_STEP: i32 = 21;
const PARTS_URL: &str = "image.library.badgepart.url";
const FIELDS: [&str; 2] = [window::NAME_FIELD, window::DESC_FIELD];

#[derive(Default)]
pub struct GroupManage {
    manage: Manage,
    editor_data: Option<GroupEditorData>,
    created: Dialog,
    created_group: i32,
    club: Dialog,
    room_id: i32,
}

impl ModuleDef<Client> for GroupManage {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("Group creation and management window with the badge editor")
        .deps(&["game_room"])
        .autoload(41)
        .layer(113)
        .packets(&[
            "GuildCreationInfo",
            "GuildEditInfo",
            "GuildEditorData",
            "GuildCreated",
            "GuildEditFailed",
            "FlatCreated",
            "RoomEntryInfo",
        ]);
}

impl GroupManage {
    fn open(&mut self, ctx: &mut Ctx, data: Data) {
        self.manage.open(ctx, data, self.editor_data.as_ref());
        if self.editor_data.is_none() {
            ctx.send("GetGuildEditorData", |_| {});
        }
    }

    fn on_editor_data(&mut self, data: GroupEditorData) {
        self.manage.editor.create(false, None, Some(&data));
        self.editor_data = Some(data);
        self.manage.dirty = true;
    }

    fn on_created(&mut self, ctx: &mut Ctx, created: GuildCreated) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.created_group = created.group_id;
        self.created.show(&boot.content.ui.group_manage.created.root);
        self.manage.close(ctx);
        ctx.emit(Event::GroupCreated { group_id: created.group_id });
        if self.room_id != created.base_room_id {
            ctx.send("GetGuestRoom", |w| {
                w.int(created.base_room_id).int(0).int(1);
            });
        }
    }

    fn on_edit_failed(&mut self, ctx: &mut Ctx, reason: i32) {
        let Some(texts) = texts(ctx) else { return };
        if reason == EDIT_FAIL_CLUB {
            let Some(boot) = ctx.state.boot.clone() else { return };
            let window = self.club.show(&boot.content.ui.groups.club_required.root);
            window.caption("info_txt", texts.get("group.hcrequired.info.manage"));
            return;
        }
        let summary = texts.get(&format!("group.edit.fail.{reason}"));
        ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: "${group.edit.fail.title}".into(), summary }));
    }

    fn close_window(&mut self, ctx: &mut Ctx) {
        if self.manage.exists() {
            if !self.manage.validate(ctx) {
                return;
            }
            self.manage.save(ctx, self.editor_data.as_ref());
        }
        self.manage.close(ctx);
    }

    fn act(&mut self, ctx: &mut Ctx, click: Click, at: (i32, i32)) {
        let data = self.editor_data.as_ref();
        let m = &mut self.manage;
        match click {
            Click::Close => return self.close_window(ctx),
            Click::Cancel => m.close(ctx),
            Click::Tab(step) => m.tab(ctx, step, data),
            Click::Next => m.go_to(ctx, Step::limited(m.step.id() + 1), data),
            Click::Previous => m.go_to(ctx, Step::limited(m.step.id() - 1), data),
            Click::Buy => m.create_guild(ctx, data),
            Click::Vip => log::info!("group management: the club center is not ported yet"),
            Click::CreateRoom => ctx.emit(Event::StartRoomCreation),
            Click::Members => {
                if let Some(d) = m.data.as_ref().filter(|d| d.exists) {
                    ctx.emit(Event::OpenGroupMembers { group_id: d.group_id });
                }
            }
            Click::ResetBadge => {
                if let (true, Some(d)) = (m.editor.initialized(), m.data.as_ref()) {
                    let saved = d.badge.clone();
                    m.editor.reset(&saved, data);
                }
            }
            Click::ResetColors => {
                if let Some(d) = m.data.as_ref() {
                    let (primary, secondary) = (d.primary_color_id, d.secondary_color_id);
                    m.primary.select_id(primary);
                    m.secondary.select_id(secondary);
                }
            }
            Click::Input(field) => {
                let text = if field == window::NAME_FIELD { m.name.clone() } else { m.description.clone() };
                ctx.state.focus = Some(Focus::new(NAME, field, text));
            }
            Click::BaseMenu => {
                let (Some(boot), Some(window)) = (ctx.state.boot.clone(), m.window.as_ref()) else { return };
                m.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, window, window::BASE_MENU, ctx.state.ui.desktop);
            }
            Click::LayerPart(layer) => m.editor.show_select(layer, data),
            Click::LayerPosition(layer) => {
                let name = format!("{}{layer}", editor_view::LAYER_PREFIX);
                if let Some(rect) = m.window.as_ref().and_then(|w| w.rect_at(&[name.as_str(), "position_grid"])) {
                    m.editor.pick_position(layer, layers::pick_grid((at.0 - rect.x, at.1 - rect.y)));
                }
            }
            Click::LayerColor(layer, color) => m.editor.pick_color(layer, color as i32),
            Click::Part(item) => m.editor.click_part(item),
            Click::Primary(color) => m.primary.select_index(color as i32),
            Click::Secondary(color) => m.secondary.select_index(color as i32),
            Click::Type(kind) => {
                if let Some(s) = m.settings.as_mut() {
                    s.set_kind(kind);
                }
            }
            Click::Rights => {
                if let Some(s) = m.settings.as_mut() {
                    let rights = if s.rights_level == RIGHTS_MEMBERS { RIGHTS_ADMINS } else { RIGHTS_MEMBERS };
                    s.set_rights(rights);
                }
            }
        }
        self.manage.dirty = true;
    }

    fn commit_focus(&mut self, ctx: &mut Ctx) {
        let Some(focus) = ctx.state.focus.as_ref().filter(|f| f.owner == NAME) else { return };
        let target = match focus.field {
            window::NAME_FIELD => &mut self.manage.name,
            window::DESC_FIELD => &mut self.manage.description,
            _ => return,
        };
        if *target != focus.text {
            target.clone_from(&focus.text);
            self.manage.dirty = true;
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        self.commit_focus(ctx);
        if let Some(popup) = self.manage.popup.take() {
            if let Some(index) = popup.picked(x, y)
                && let Some(menu) = self.manage.window.as_mut().and_then(|w| w.node_mut(window::BASE_MENU))
            {
                ui::dropmenu::select(menu, index);
            }
            if popup.window.contains(x, y) {
                return;
            }
        }
        if let Some(click) = dialog_click(&mut self.created, ctx, (x, y), &["ok_button"], &["header_button_close"]) {
            if click.is_some() {
                let group_id = self.created_group;
                ctx.send("GetGroupDetails", |w| {
                    w.int(group_id).bool(false);
                });
            }
            return;
        }
        let club_confirm = ["join_button", "more_info_link_region"];
        if let Some(click) = dialog_click(&mut self.club, ctx, (x, y), &club_confirm, &["header_button_close", "cancel_link_region"]) {
            if click == Some(DialogClick::Confirm) {
                log::info!("group management: the club center is not ported yet");
            }
            return;
        }
        let inside = self.manage.window.as_ref().filter(|w| w.visible).is_some_and(|w| w.accepts(&ctx.state.ui, x, y));
        if !inside {
            if self.manage.active && self.manage.visible() && self.manage.exists() {
                self.manage.save(ctx, self.editor_data.as_ref());
            }
            self.manage.active = false;
            if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
                ctx.state.focus = None;
            }
            return;
        }
        self.manage.active = true;
        let click = self.manage.window.as_ref().and_then(|w| w.hit(x, y)).and_then(|p| input::classify(&p));
        if !matches!(click, Some(Click::Input(_))) && ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
        if let Some(click) = click {
            self.act(ctx, click, (x, y));
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        self.created.hover(x, y);
        self.club.hover(x, y);
        if let Some(popup) = self.manage.popup.as_mut() {
            popup.window.hover(x, y, false);
        }
        let Some(window) = self.manage.window.as_mut().filter(|w| w.visible) else { return };
        if let Some((dx, dy)) = self.manage.drag {
            window.origin = (x - dx, y - dy);
        }
        window.hover(x, y, false);
        if self.manage.editor.selecting
            && let Some(item) = window.hit(x, y).as_deref().and_then(input::hovered_part)
            && self.manage.editor.grid.hovered != Some(item)
        {
            self.manage.editor.hover_part(item);
            self.manage.dirty = true;
        }
    }

    fn press(&mut self, x: i32, y: i32) {
        self.created.press(x, y);
        self.club.press(x, y);
        if let Some(w) = self.manage.window.as_ref().filter(|w| w.visible && w.drag_handle(x, y)) {
            self.manage.drag = Some((x - w.origin.0, y - w.origin.1));
        }
    }
}

fn dialog_click(dialog: &mut Dialog, ctx: &Ctx, at: (i32, i32), confirm: &[&str], close: &[&str]) -> Option<Option<DialogClick>> {
    let window = dialog.window.as_ref().filter(|w| w.visible && w.accepts(&ctx.state.ui, at.0, at.1))?;
    let click = window.hit(at.0, at.1).and_then(|p| Dialog::classify(&p, confirm, close));
    if click.is_some() {
        dialog.close();
    }
    Some(click)
}

impl Module<Client> for GroupManage {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "GuildCreationInfo" => {
                if let Ok(info) = GuildCreationInfo::parse(r) {
                    self.open(ctx, Data::from(info));
                }
            }
            "GuildEditInfo" => {
                if let Ok(info) = GuildEditInfo::parse(r) {
                    self.open(ctx, Data::from(info));
                }
            }
            "GuildEditorData" => {
                if let Ok(data) = GroupEditorData::parse(r) {
                    self.on_editor_data(data);
                }
            }
            "GuildCreated" => {
                if let Ok(created) = GuildCreated::parse(r) {
                    self.on_created(ctx, created);
                }
            }
            "GuildEditFailed" => {
                let reason = r.int().unwrap_or(0);
                self.on_edit_failed(ctx, reason);
            }
            "FlatCreated" => {
                let (id, name) = (r.int().unwrap_or(0), r.string().unwrap_or_default());
                self.manage.on_flat_created(ctx, id, name);
                self.manage.dirty = true;
            }
            "RoomEntryInfo" => self.room_id = r.int().unwrap_or(0),
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Hover { x, y } => self.hover(x as i32, y as i32),
            &Event::Press { x, y } => self.press(x as i32, y as i32),
            Event::Release { .. } => {
                self.manage.drag = None;
                self.created.release();
                self.club.release();
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(w) = self.manage.window.as_mut().filter(|w| w.visible) {
                    w.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            Event::Confirmed(ConfirmAction::GroupManageAlertClosed) | Event::Dismissed(ConfirmAction::GroupManageAlertClosed) => {
                self.manage.alert_shown = false;
            }
            &Event::FocusNext { owner, field, backward } if owner == NAME => {
                self.commit_focus(ctx);
                let Some(next) = tab_next(&FIELDS, field, backward) else { return };
                let text = if next == window::NAME_FIELD { self.manage.name.clone() } else { self.manage.description.clone() };
                ctx.state.focus = Some(Focus::tabbed(NAME, next, text));
            }
            Event::Submit { focus } | Event::Cancel { focus } if focus.owner == NAME => {
                match focus.field {
                    window::NAME_FIELD => self.manage.name = focus.text.clone(),
                    window::DESC_FIELD => self.manage.description = focus.text.clone(),
                    _ => {}
                }
                ctx.state.focus = None;
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if !self.manage.visible() {
            return;
        }
        self.commit_focus(ctx);
        self.manage.track_subscription(ctx.state.me.as_ref().is_some_and(|m| m.has_vip()));
        if let Some(data) = self.manage.data.as_ref().filter(|d| d.exists && !d.badge_code.is_empty()) {
            let code = data.badge_code.clone();
            if !ctx.state.social.group_badge_assets.contains_key(&code) {
                ctx.emit(Event::GroupBadgeImage { code });
            }
        }
        let base = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(PARTS_URL)).unwrap_or_default();
        self.manage.pictures.update(&mut ctx.state.assets, &base, self.editor_data.as_ref());
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let screen = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        if self.manage.visible() {
            if let Some(data) = self.manage.data.as_ref() {
                let asset = ctx.state.social.group_badge_assets.get(&data.badge_code).map(String::as_str);
                if let Some(w) = self.manage.window.as_mut() {
                    view::badge_image(w, data, asset);
                }
            }
            self.manage.sync(ctx, self.editor_data.as_ref());
            if let Some(w) = self.manage.window.as_mut().filter(|_| !self.manage.placed) {
                let b = w.root.rect;
                w.origin = ((screen.0 - b.w) / 2 - b.x, (screen.1 - b.h) / 2 - b.y);
                self.manage.placed = true;
            }
        }
        self.created.center(screen);
        self.club.center(screen);
        let state = &mut *ctx.state;
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        if let Some(w) = self.manage.window.as_mut() {
            painter.window(w, &mut state.ui);
        }
        if let Some(popup) = self.manage.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
        for dialog in [&mut self.created, &mut self.club] {
            if let Some(w) = dialog.window.as_mut() {
                painter.window(w, &mut state.ui);
            }
        }
    }
}
