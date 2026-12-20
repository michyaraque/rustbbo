use proto::messages::{CreateGuild, GroupEditorData, UpdateGuildBadge, UpdateGuildColors, UpdateGuildIdentity, UpdateGuildSettings};
use ui::window::Window;

use super::colors::{ColorGrid, matching_color_id};
use super::data::{Data, MAX_DESCRIPTION_LENGTH, MAX_NAME_LENGTH, RIGHTS_ADMINS, Settings, Step, TYPE_REGULAR};
use super::editor::BadgeEditor;
use super::editor_view;
use super::pictures::Pictures;
use super::view::{self, Texts};
use crate::content::UiContent;
use crate::windows::dropdown::{DropPopup, populate};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event};

pub const NAME_FIELD: &str = "name_txt";
pub const DESC_FIELD: &str = "desc_txt";
pub const BASE_MENU: &str = "base_dropmenu";
pub const PRIMARY_GRID: &str = "guild_primary_color_selector";
pub const SECONDARY_GRID: &str = "guild_secondary_color_selector";
const PRIMARY_SWATCHES: [&str; 2] = ["guild_color_primary_color_top", "badge_preview_primary_color_top"];
const SECONDARY_SWATCHES: [&str; 2] = ["guild_color_secondary_color_top", "badge_preview_secondary_color_top"];
const BADGE_HOST: &str = "step_cont_2";

pub struct Manage {
    pub window: Option<Window>,
    pub data: Option<Data>,
    pub step: Step,
    pub editor: BadgeEditor,
    pub primary: ColorGrid,
    pub secondary: ColorGrid,
    pub settings: Option<Settings>,
    pub name: String,
    pub description: String,
    pub alert_shown: bool,
    warned_room: i32,
    pub popup: Option<DropPopup>,
    pub pictures: Pictures,
    pub built: u32,
    pub dirty: bool,
    pub placed: bool,
    pub drag: Option<(i32, i32)>,
    pub active: bool,
    pub vip: bool,
}

impl Default for Manage {
    fn default() -> Self {
        Self {
            window: None,
            data: None,
            step: Step::Identity,
            editor: BadgeEditor::default(),
            primary: ColorGrid::new(),
            secondary: ColorGrid::new(),
            settings: None,
            name: String::new(),
            description: String::new(),
            alert_shown: false,
            warned_room: 0,
            popup: None,
            pictures: Pictures::default(),
            built: 0,
            dirty: false,
            placed: false,
            drag: None,
            active: false,
            vip: false,
        }
    }
}

pub fn texts(ctx: &Ctx) -> Option<Texts> {
    ctx.state.boot.as_ref().map(|b| Texts(b.gamedata.clone()))
}

impl Manage {
    pub fn visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    pub fn exists(&self) -> bool {
        self.data.as_ref().is_some_and(|d| d.exists)
    }

    fn prepare(&mut self, ui: &UiContent) {
        if self.window.is_none() {
            let mut window = Window::new(ui.group_manage.window.root.clone());
            window.visible = false;
            self.window = Some(window);
            self.placed = false;
        }
    }

    pub fn open(&mut self, ctx: &mut Ctx, data: Data, editor: Option<&GroupEditorData>) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.prepare(&boot.content.ui);
        self.data = Some(data);
        self.step = Step::Identity;
        self.warned_room = 0;
        self.refresh(ctx, editor);
        self.setup_inputs(ctx, editor);
        if let Some(w) = self.window.as_mut() {
            w.visible = true;
            ctx.state.ui.activate(w.id());
        }
        self.active = true;
        self.dirty = true;
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        if let Some(w) = self.window.as_mut() {
            w.visible = false;
        }
        self.popup = None;
        self.drag = None;
        self.active = false;
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == super::NAME) {
            ctx.state.focus = None;
        }
        self.pictures.clear(&mut ctx.state.assets);
    }

    pub fn refresh(&mut self, ctx: &mut Ctx, editor_data: Option<&GroupEditorData>) {
        let (Some(boot), Some(texts)) = (ctx.state.boot.clone(), texts(ctx)) else { return };
        let ui = &boot.content.ui;
        self.prepare(ui);
        let (Some(window), Some(data)) = (self.window.as_mut(), self.data.as_ref()) else { return };
        view::frame(window, data, self.step, &texts);
        match self.step {
            Step::Badge => {
                if !self.editor.initialized() {
                    self.editor.create(true, Some(&data.badge), editor_data);
                    self.editor.reset(&data.badge, editor_data);
                }
            }
            Step::Colors => self.attach_colors(ui, editor_data),
            Step::Settings if self.settings.is_none() => self.settings = Some(Settings::new(data)),
            _ => {}
        }
        self.dirty = true;
    }

    fn attach_colors(&mut self, ui: &UiContent, editor_data: Option<&GroupEditorData>) {
        let (Some(window), Some(data), Some(editor_data)) = (self.window.as_mut(), self.data.as_ref(), editor_data) else { return };
        let template = &ui.group_manage.color_item.root;
        let pairs = [
            (
                &mut self.primary,
                PRIMARY_GRID,
                &editor_data.primary_colors,
                data.primary_color_id,
                self.editor.primary_color_index(Some(editor_data)),
            ),
            (
                &mut self.secondary,
                SECONDARY_GRID,
                &editor_data.secondary_colors,
                data.secondary_color_id,
                self.editor.secondary_color_index(),
            ),
        ];
        for (grid, name, colors, saved, badge_index) in pairs {
            if grid.initialized() {
                continue;
            }
            grid.attach(colors);
            view::attach_colors(window, name, template, grid);
            let id = if data.exists { saved } else { matching_color_id(&editor_data.badge_colors, badge_index, colors) };
            grid.select_id(id);
        }
    }

    pub fn setup_inputs(&mut self, ctx: &mut Ctx, editor_data: Option<&GroupEditorData>) {
        let Some(texts) = texts(ctx) else { return };
        let Some(data) = self.data.clone() else { return };
        self.name = data.name.clone();
        self.description = data.description.clone();
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == super::NAME) {
            ctx.state.focus = None;
        }
        self.prepare_room_selection(&texts);
        self.editor.reset(&data.badge, editor_data);
        self.primary.select_id(data.primary_color_id);
        self.secondary.select_id(data.secondary_color_id);
        self.settings = Some(Settings::new(&data));
        self.dirty = true;
    }

    pub fn prepare_room_selection(&mut self, texts: &Texts) {
        let (Some(window), Some(data)) = (self.window.as_mut(), self.data.as_ref()) else { return };
        let mut items = vec![texts.get("group.edit.base.select.room")];
        items.extend(data.rooms.iter().map(|r| r.name.clone()));
        populate(window, BASE_MENU, items, data.room_selection() as i32);
    }

    pub fn on_flat_created(&mut self, ctx: &Ctx, room_id: i32, name: String) {
        let Some(texts) = texts(ctx) else { return };
        if !self.visible() || self.exists() {
            return;
        }
        let Some(data) = self.data.as_mut() else { return };
        data.rooms.insert(0, proto::messages::OwnedRoom { room_id, name, has_controllers: false });
        self.prepare_room_selection(&texts);
        if let Some(menu) = self.window.as_mut().and_then(|w| w.node_mut(BASE_MENU)) {
            ui::dropmenu::select(menu, 0);
        }
    }

    fn base_room(&self) -> Option<&proto::messages::OwnedRoom> {
        let selection = self.window.as_ref()?.root.find(BASE_MENU).and_then(ui::dropmenu::selection);
        self.data.as_ref()?.room_at(selection)
    }

    fn show_alert(&mut self, ctx: &mut Ctx, title: &str, summary: &str) {
        if !self.alert_shown {
            self.alert_shown = true;
            let kind = AlertKind::AlertThen(ConfirmAction::GroupManageAlertClosed);
            ctx.emit(Event::Alert(Alert { kind, title: title.into(), summary: summary.into() }));
        }
    }

    pub fn validate(&mut self, ctx: &mut Ctx) -> bool {
        let Some(exists) = self.data.as_ref().map(|d| d.exists) else { return false };
        match self.step {
            Step::Identity => {
                if !exists {
                    let room = self.base_room().map(|r| (r.room_id, r.has_controllers));
                    match room {
                        Some((id, _)) if self.name.is_empty() || id == 0 => {
                            self.show_alert(ctx, "${group.edit.error.title}", "${group.edit.error.no.name.or.room.selected}");
                            return false;
                        }
                        None => {
                            self.show_alert(ctx, "${group.edit.error.title}", "${group.edit.error.no.name.or.room.selected}");
                            return false;
                        }
                        Some((id, true)) if self.warned_room != id => {
                            self.warned_room = id;
                            self.show_alert(ctx, "${group.edit.error.warning}", "${group.edit.error.controllers}");
                            return false;
                        }
                        _ => {}
                    }
                }
                if self.name.encode_utf16().count() > MAX_NAME_LENGTH {
                    self.show_alert(ctx, "${group.edit.error.title}", "${group.edit.error.name.length}");
                    return false;
                }
                if self.description.encode_utf16().count() >= MAX_DESCRIPTION_LENGTH {
                    self.show_alert(ctx, "${group.edit.error.title}", "${group.edit.error.desc.length}");
                    return false;
                }
                true
            }
            Step::Badge => {
                self.editor.view_change();
                self.dirty = true;
                true
            }
            Step::Colors => {
                if self.primary.selected_color().is_none() || self.secondary.selected_color().is_none() {
                    self.show_alert(ctx, "${group.edit.error.title}", "${group.edit.error.no.color.selected}");
                    return false;
                }
                true
            }
            Step::Confirm | Step::Settings => true,
        }
    }

    pub fn save(&mut self, ctx: &mut Ctx, editor_data: Option<&GroupEditorData>) {
        let Some(data) = self.data.as_ref() else { return };
        let (group_id, owner) = (data.group_id, data.is_owner);
        match self.step {
            Step::Identity if owner => {
                ctx.post(&UpdateGuildIdentity { group_id, name: self.name.clone(), description: self.description.clone() })
            }
            Step::Badge if owner => {
                let badge = if self.editor.initialized() { self.editor.settings(editor_data) } else { Vec::new() };
                ctx.post(&UpdateGuildBadge { group_id, badge });
            }
            Step::Colors if owner => {
                let primary_color_id = if self.primary.initialized() { self.primary.selected_id() } else { data.primary_color_id };
                let secondary_color_id = if self.secondary.initialized() { self.secondary.selected_id() } else { data.secondary_color_id };
                ctx.post(&UpdateGuildColors { group_id, primary_color_id, secondary_color_id });
            }
            Step::Settings => {
                if owner {
                    let kind = self.settings.map_or(TYPE_REGULAR, |s| s.kind);
                    let rights_level = self.settings.map_or(RIGHTS_ADMINS, |s| s.rights_level);
                    ctx.post(&UpdateGuildSettings { group_id, kind, rights_level });
                }
                if let Some(s) = self.settings.as_mut() {
                    s.modified = false;
                }
            }
            _ => {}
        }
    }

    pub fn create_guild(&mut self, ctx: &mut Ctx, editor_data: Option<&GroupEditorData>) {
        let Some(data) = self.data.as_ref() else { return };
        let Some(room) = self.base_room().map(|r| r.room_id) else { return };
        let badge = if self.editor.initialized() { self.editor.settings(editor_data) } else { Vec::new() };
        let primary_color_id = if self.primary.initialized() { self.primary.selected_id() } else { data.primary_color_id };
        let secondary_color_id = if self.secondary.initialized() { self.secondary.selected_id() } else { data.secondary_color_id };
        self.warned_room = 0;
        ctx.post(&CreateGuild {
            name: self.name.clone(),
            description: self.description.clone(),
            base_room_id: room,
            primary_color_id,
            secondary_color_id,
            badge,
        });
    }

    pub fn go_to(&mut self, ctx: &mut Ctx, step: Step, editor_data: Option<&GroupEditorData>) {
        if !self.validate(ctx) {
            return;
        }
        self.step = step;
        self.refresh(ctx, editor_data);
    }

    pub fn tab(&mut self, ctx: &mut Ctx, step: Step, editor_data: Option<&GroupEditorData>) {
        if step == self.step || !self.validate(ctx) {
            return;
        }
        self.save(ctx, editor_data);
        self.step = step;
        self.refresh(ctx, editor_data);
    }

    pub fn track_subscription(&mut self, vip: bool) {
        if self.vip != vip {
            self.vip = vip;
            self.dirty |= self.step == Step::Confirm && !self.exists();
        }
    }

    pub fn sync(&mut self, ctx: &mut Ctx, editor_data: Option<&GroupEditorData>) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(texts) = texts(ctx) else { return };
        let ui = &boot.content.ui;
        let focus = ctx.state.focus.as_ref().filter(|f| f.owner == super::NAME);
        let focused = |field: &str| focus.is_some_and(|f| f.field == field);
        let fields = [(NAME_FIELD, self.name.as_str(), focused(NAME_FIELD)), (DESC_FIELD, self.description.as_str(), focused(DESC_FIELD))];
        let Some(window) = self.window.as_mut() else { return };
        view::inputs(window, fields);
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let Some(data) = self.data.as_ref() else { return };
        self.pictures.begin();
        if self.editor.created {
            let host = window.node_mut(BADGE_HOST);
            if let Some(host) = host.filter(|h| h.children.is_empty())
                && let Some(editor_data) = editor_data
            {
                host.children.push(editor_view::build(&ui.group_manage, editor_data));
            }
            if let Some(host) = window.node_mut(BADGE_HOST) {
                let mut applied =
                    editor_view::Applied { data: editor_data, part_item: &ui.group_manage.part_item.root, built: &mut self.built };
                editor_view::apply(&self.editor, host, &mut self.pictures, &mut applied);
            }
        }
        view::colors(window, PRIMARY_GRID, &self.primary, &PRIMARY_SWATCHES);
        view::colors(window, SECONDARY_GRID, &self.secondary, &SECONDARY_SWATCHES);
        if let Some(settings) = self.settings.as_ref() {
            view::settings(window, settings);
        }
        if self.step == Step::Confirm {
            let badge = self.editor.initialized().then(|| editor_view::badge_preview(&self.editor, editor_data, &mut self.pictures));
            let vip = self.vip;
            let confirm = view::Confirm { badge: badge.as_deref(), vip, name: &self.name, cost: data.cost };
            view::confirm(window, &confirm, &texts);
        }
        self.pictures.end(&mut ctx.state.assets);
        window.arrange();
    }
}
