use proto::messages::{WiredDefinition, WiredKind, WiredVariable, parse_wired_definition};
use proto::wire::Reader;
use ui::layout::localize;
use ui::window::Window;

use super::style::StyleKind;
use super::editor::{self, Confirmation, Editor, SaveStep, element_name};
use super::form::Caption;
use super::frame_menu::{FrameMenu, MenuAction};
use super::{ConfirmDialog, ERROR_TITLE, NAME, UpdateMode, Wired, alert, toast};
use crate::host::{Ctx, Event};
use crate::modules::game_wired::menu::MenuLink;
use crate::modules::game_wired::variables::{Answer, Listener};

const DESCRIPTION: &str = "DESCRIPTION";
const RESET_ACTION_CODE: i32 = 1;
const PLAY_TRAX_SOUND_CODE: i32 = 85;
const ERASE_HUNT: &str = "wf15";
const ACTION_HOLDER: &str = "action";
const CONTEXT_VISIBLE: &str = "wired.variables.context_visible";
const GUILD_REQUEST_TIMEOUT_MS: f64 = 5000.0;
const TIMEZONES: &str = "wired.timezones";
const DARKEN_LEVELS: &str = "wired.furni_highlight.darken_levels";
const DEFAULT_DARKEN_LEVELS: &str = "0,10,20,30,40,50,60,70,80,90,100";
const MENU_ENABLED: &str = "wired.menu.enabled";

impl Wired {
    pub(super) fn close(&mut self, ctx: &mut Ctx) {
        if let Some(window) = self.window.take() {
            self.saved_position = Some(window.origin);
        }
        self.detached.clear();
        self.placements.clear();
        self.fx_player.clear(&mut ctx.state.assets);
        if let Some(editor) = self.editor.take() {
            self.requests.push(editor.element.closed());
        }
        self.mode_menu = None;
        self.hierarchy_popup = None;
        self.confirm = None;
        self.menu_open = false;
        self.menu_window = None;
        self.knob = None;
        self.drawn_floor = None;
        self.drag = None;
        self.selection = None;
        self.popup = None;
        if self.searching.take().is_some() && ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
        super::highlight::apply(None, &mut ctx.state.furni_filters);
        if self.focused.take().is_some() && ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    pub(super) fn can_write(&self, ctx: &Ctx) -> bool {
        ctx.state.wired_write()
    }

    pub(super) fn open(&mut self, ctx: &mut Ctx, kind: WiredKind, r: &mut Reader) {
        let Ok(def) = parse_wired_definition(r, kind) else { return };
        if self.menu.copy_into
            && let Some(editor) = self.editor.as_ref()
        {
            if editor.same_element(&def) {
                self.send(ctx, UpdateMode::SaveIntoOther, Some(def.id));
            } else {
                toast(ctx, "${notification.wired.pasted_into_fail}");
            }
            return;
        }
        let name = ctx.state.boot.as_ref().and_then(|b| b.gamedata.furnidata.floor(def.stuff_type_id).map(|f| f.name.to_string()));
        let name = element_name(name.as_deref(), def.stuff_type_id);
        let Some(hash) = def.context.room_variables_hash else { return self.edit(ctx, def, name, None) };
        self.pending = None;
        let now = ctx.time() * 1000.0;
        match ctx.state.wired_variables.get_all(Listener::Editor, true, hash, now) {
            Answer::Now(list) => {
                let list = list.to_vec();
                self.edit(ctx, def, name, Some(list));
            }
            Answer::Later(request) => {
                if let Some(request) = request {
                    crate::modules::game_wired::variables::send(ctx, request);
                }
                self.pending = Some((def, name));
            }
        }
    }

    fn request_guilds(&mut self, ctx: &mut Ctx) {
        if !self.editor.as_ref().is_some_and(|e| e.element.wants_guilds()) {
            return;
        }
        let now = ctx.time() * 1000.0;
        if self.guilds_requested.is_none_or(|t| now > t + GUILD_REQUEST_TIMEOUT_MS) {
            self.guilds_requested = Some(now);
            ctx.send("GetGuildMemberships", |_| {});
        }
    }

    pub(super) fn guild_memberships(&mut self, guilds: Vec<proto::messages::GroupEntry>) {
        if let Some(editor) = self.editor.as_mut() {
            editor.element.guilds(&mut editor.form, &guilds);
            self.dirty = true;
        }
        self.guilds = guilds;
    }

    pub(super) fn variables_ready(&mut self, ctx: &mut Ctx) {
        let Some((def, name)) = self.pending.take() else { return };
        let list = ctx.state.wired_variables.sorted().to_vec();
        self.edit(ctx, def, name, Some(list));
    }

    fn edit(&mut self, ctx: &mut Ctx, def: WiredDefinition, name: String, variables: Option<Vec<WiredVariable>>) {
        if self.editor.is_some() {
            self.close(ctx);
        }
        let can_write = self.can_write(ctx);
        let erase = def.kind() == WiredKind::Action && def.code == RESET_ACTION_CODE;
        self.menu = FrameMenu::new(erase);
        let context_visible = ctx.state.boot.as_ref().is_some_and(|b| crate::session::activity_points::flag(&b.gamedata.variables, CONTEXT_VISIBLE));
        let timezones = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(TIMEZONES)).unwrap_or_default();
        let last_timezone = self.last_timezone.clone();
        let darken_levels = ctx
            .state
            .boot
            .as_ref()
            .and_then(|b| b.gamedata.variables.get(DARKEN_LEVELS))
            .unwrap_or_else(|| DEFAULT_DARKEN_LEVELS.to_string());
        let menu_enabled = ctx.state.boot.as_ref().is_some_and(|b| crate::session::activity_points::flag(&b.gamedata.variables, MENU_ENABLED));
        let plays_trax = def.kind() == WiredKind::Action && def.code == PLAY_TRAX_SOUND_CODE;
        let sound_packs = ctx.state.boot.as_ref().filter(|_| plays_trax).map(|b| super::trax::sound_packs(&b.gamedata.furnidata, &b.content.products)).unwrap_or_default();
        let achievements = ctx.state.wired_environment.enabled_achievements.clone();
        let class = ctx.state.boot.as_ref().and_then(|b| b.gamedata.furnidata.floor(def.stuff_type_id).map(|f| f.classname.clone()));
        let style = StyleKind::for_class(class.as_deref().unwrap_or_default(), ctx.state.wired_style);
        let neighborhood = self.neighborhood_sizes.get(&def.code).copied().unwrap_or_default();
        self.floor_bitmap.reset();
        let setup = editor::Setup {
            variables,
            context_visible,
            can_write,
            guilds: self.guilds.clone(),
            menu_enabled,
            timezones,
            last_timezone,
            achievements,
            darken_levels,
            sound_packs,
            neighborhood,
            style,
        };
        self.editor = Editor::open(def, name, can_write, setup);
        self.requests.extend(self.editor.as_ref().map(|e| e.element.opened()));
        self.request_guilds(ctx);
        if let (Some(editor), Some(boot)) = (self.editor.as_mut(), ctx.state.boot.as_ref()) {
            for picker in editor.form.pickers_mut() {
                picker.set_template(&boot.content.ui.wired_menu.picker.root);
            }
        }
        self.dirty = true;
    }

    fn is_owner(&self, ctx: &Ctx) -> bool {
        let Some(editor) = self.editor.as_ref() else { return false };
        let (Some(furni), Some(me)) = (ctx.state.furni.floor.get(&editor.def.id), ctx.state.me.as_ref()) else { return false };
        furni.object.owner_id == me.id
    }

    pub(super) fn save(&mut self, ctx: &mut Ctx) {
        let owner = self.is_owner(ctx);
        let Some(editor) = self.editor.as_ref() else { return };
        let step = editor.save(owner, self.change_confirmed);
        self.apply(ctx, step);
    }

    fn apply(&mut self, ctx: &mut Ctx, step: SaveStep) {
        match step {
            SaveStep::Confirm(kind) => self.ask(ctx, kind),
            SaveStep::Invalid(problem) => invalid(ctx, &problem),
            SaveStep::Send(_) => self.send(ctx, UpdateMode::Normal, None),
        }
    }

    fn send(&mut self, ctx: &mut Ctx, mode: UpdateMode, target: Option<i32>) {
        let Some(editor) = self.editor.as_mut() else { return };
        editor.refresh_sources();
        editor.finalize(&mut ctx.state.wired_variable_history);
        let mut update = match editor.update() {
            Ok(update) => update,
            Err(problem) => return invalid(ctx, &problem),
        };
        self.update_mode = mode;
        if editor.element.time_based() {
            self.last_timezone = update.string_param.clone();
        }
        update.id = target.unwrap_or(editor.def.id);
        editor.store(&update);
        editor.set_save_disabled(true);
        self.dirty = true;
        ctx.send(editor.def.kind().update_composer(), |w| update.write(w));
    }

    fn ask(&mut self, ctx: &mut Ctx, kind: Confirmation) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (title, body) = kind.keys();
        let texts = &boot.gamedata.texts;
        let mut root = boot.content.ui.confirm.root.clone();
        root.set_caption(&localize(title, |k| texts.get(k)));
        if let Some(summary) = root.find_tag_mut(DESCRIPTION) {
            summary.caption = localize(body, |k| texts.get(k));
        }
        let mut window = Window::new(root);
        window.arrange();
        self.confirm = Some(ConfirmDialog { window, placed: false, undo: None });
    }

    pub(super) fn confirmed(&mut self, ctx: &mut Ctx) {
        self.change_confirmed = true;
        let Some(step) = self.editor.as_ref().map(Editor::step) else { return };
        self.apply(ctx, step);
    }

    fn reopen(&mut self, ctx: &mut Ctx, change: impl FnOnce(&mut WiredDefinition)) {
        let Some(editor) = self.editor.as_ref() else { return };
        let (mut def, name, variables) = (editor.def.clone(), editor.name.clone(), editor.setup.variables.clone());
        change(&mut def);
        self.edit(ctx, def, name, variables);
    }

    pub(super) fn menu_action(&mut self, ctx: &mut Ctx, action: MenuAction) {
        match action {
            MenuAction::Copy => self.copy(ctx),
            MenuAction::Paste => {
                let Some(entry) = self.editor.as_ref().and_then(|e| self.clipboard.get(&e.clipboard_key())).cloned() else { return };
                self.reopen(ctx, |def| editor::paste(def, &entry));
            }
            MenuAction::PasteInto => {
                self.menu.copy_into = !self.menu.copy_into;
                self.dirty = true;
            }
            MenuAction::ClearPicks => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.clear_picks();
                    self.dirty = true;
                }
            }
            MenuAction::Reset => self.reopen(ctx, editor::reset),
            MenuAction::OpenMenu => ctx.emit(Event::WiredMenu(MenuLink::Open { tab: None, route: None })),
            MenuAction::Save => self.send(ctx, UpdateMode::Save, None),
            MenuAction::Close => self.close(ctx),
            MenuAction::Erase => {
                let progress = format!("{ACTION_HOLDER}{RESET_ACTION_CODE}");
                ctx.send("ProgressTreasureHunt", |w| {
                    w.str(ERASE_HUNT).str(&progress);
                });
                self.close(ctx);
            }
        }
    }

    fn copy(&mut self, ctx: &mut Ctx) {
        let Some(editor) = self.editor.as_ref() else { return };
        match editor.update() {
            Ok(entry) => {
                self.clipboard.insert(editor.clipboard_key(), entry);
                self.dirty = true;
                toast(ctx, "${notification.wired.copied}");
            }
            Err(problem) => invalid(ctx, &problem),
        }
    }
}

fn invalid(ctx: &mut Ctx, problem: &Caption) {
    let boot = ctx.state.boot.clone();
    let message = problem.localized(&|key: &str| boot.as_ref().and_then(|b| b.gamedata.texts.get(key)));
    alert(ctx, format!("${{{ERROR_TITLE}}}"), message);
}
