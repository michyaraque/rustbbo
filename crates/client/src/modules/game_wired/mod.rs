mod advanced_sections;
mod area;
pub mod chests;
pub mod cinematics;
mod client_env;
pub mod contracts;
mod controls;
pub mod dialogs;
mod editor;
pub mod effects;
mod elements;
pub mod environment;
mod form;
mod form_window;
mod frame_menu;
mod fx_preview;
mod glow;
mod hierarchy;
mod highlight;
mod hit;
mod holidays;
mod input;
mod input_sources;
mod layout;
pub mod leaderboard;
pub mod leaderboard_edit;
mod level_up;
pub mod link;
pub mod menu;
mod message_editor;
mod neighborhood;
mod paint;
mod palette;
mod pickers;
mod remote;
mod requests;
mod restyle;
pub mod rewards;
mod search_menu;
mod session;
pub mod shades;
mod source_sections;
pub mod sources;
pub mod style;
mod surfaces;
mod texts;
pub mod trax;
mod value;
pub mod variable_fx;
pub mod variables;
pub mod varpick;
mod views;
mod widgets;

use std::collections::HashMap;

use avatar::compose::Composer;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{WiredKind, WiredUpdate, parse_object_remove, parse_wired_validation_error};
use proto::wire::Reader;
use ui::layout::localize;
use ui::window::Window;

use self::client_env::ClientEnv;
use self::editor::Editor;
use self::form::ControlId;
use self::frame_menu::{FrameMenu, Permissions};
use self::surfaces::{Placement, Surface, scroll_offset, set_scroll_offset};
use crate::content::localization::Params;
use crate::engine::pick::Target;
use crate::host::{Alert, AlertKind, Boot, Client, Ctx, Event, Frame};
use crate::session::notification::{Notification, NotificationStyle};
use crate::windows::panel::wheel_distance;
use crate::windows::question;

const NAME: &str = "game_wired";
const FIELD: &str = "field";
const ERROR_TITLE: &str = "wiredfurni.error.title";
const ERROR_TITLE_FALLBACK: &str = "Update failed";
const PRODUCT_DONATED: i32 = 6;
const BADGE_DONATED: i32 = 7;

struct ModeMenu {
    control: ControlId,
    window: Window,
    search: Option<search_menu::Search>,
}

struct ConfirmDialog {
    window: Window,
    placed: bool,
    undo: Option<(ControlId, i32)>,
}

impl ConfirmDialog {
    fn new(boot: &Boot, title: &str, body: &str, undo: Option<(ControlId, i32)>) -> Self {
        let text = |key: &str| localize(key, |k| boot.gamedata.texts.get(k));
        Self { window: question::window(&boot.content.ui.confirm.root, &text(title), &text(body)), placed: false, undo }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum UpdateMode {
    #[default]
    Normal,
    Save,
    SaveIntoOther,
}

#[derive(Default)]
pub struct Wired {
    editor: Option<Editor>,
    window: Option<Window>,
    dirty: bool,
    saved_position: Option<(i32, i32)>,
    fitted_to: (i32, i32),
    focused: Option<ControlId>,
    detached: Vec<Option<Window>>,
    placements: Vec<Option<Placement>>,
    knob: Option<ControlId>,
    drawn_floor: Option<ControlId>,
    floor_bitmap: neighborhood::bitmap::FloorBitmap,
    neighborhood_sizes: HashMap<i32, neighborhood::Size>,
    mode_menu: Option<ModeMenu>,
    hierarchy_popup: Option<(ControlId, Window)>,
    confirm: Option<ConfirmDialog>,
    change_confirmed: bool,
    menu: FrameMenu,
    menu_open: bool,
    menu_window: Option<Window>,
    clipboard: HashMap<(WiredKind, i32), WiredUpdate>,
    update_mode: UpdateMode,
    popup: Option<ControlId>,
    searching: Option<ControlId>,
    pending: Option<(proto::messages::WiredDefinition, String)>,
    glows: Vec<layout::IconGlow>,
    backdrop: Option<holidays::Backdrop>,
    guilds: Vec<proto::messages::GroupEntry>,
    guilds_requested: Option<f64>,
    last_timezone: String,
    requests: Vec<elements::custom::Request>,
    composer: Composer,
    pack_icons: trax::icons::PackIcons,
    fx_player: fx_preview::Player,
    selection: Option<(ControlId, ui::edit::Selection)>,
    message_preview: message_editor::PreviewBubble,
    remote: remote::Remote,
}

#[cfg(test)]
pub fn knows(kind: WiredKind, code: i32) -> bool {
    elements::find(kind, code).is_some()
}

impl ModuleDef<Client> for Wired {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Wired furni configuration windows").autoload(45).layer(150).packets(&[
            "WiredFurniTrigger",
            "WiredFurniAction",
            "WiredFurniCondition",
            "WiredFurniAddon",
            "WiredFurniSelector",
            "WiredFurniVariable",
            "Open",
            "WiredSaveSuccess",
            "WiredValidationError",
            "WiredRewardResult",
            "WiredPermissions",
            "ObjectRemove",
            "CloseConnection",
            "GuildMemberships",
            "WiredWebApiKeyResult",
        ]);
}

fn alert(ctx: &mut Ctx, title: impl Into<String>, summary: impl Into<String>) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

const TOAST_DISPLAY_MS: u32 = 2500;

fn toast(ctx: &mut Ctx, text: &str) {
    ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Wired).display_ms(TOAST_DISPLAY_MS)));
}

impl Wired {
    fn permissions(&self, ctx: &Ctx) -> Permissions {
        let Some(editor) = self.editor.as_ref() else { return Permissions::default() };
        Permissions {
            write: self.can_write(ctx),
            clipboard: self.clipboard.contains_key(&editor.clipboard_key()),
            picks: editor.has_picks(),
        }
    }

    fn validation_failed(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let Ok(error) = parse_wired_validation_error(r) else { return };
        let boot = ctx.state.boot.clone();
        let text = |key: &str| boot.as_ref().and_then(|b| b.gamedata.texts.get(key));
        let mut message = text(&error.localization_key).unwrap_or_else(|| error.localization_key.clone());
        for (key, value) in &error.parameters {
            message = message.fill_param(key, value);
        }
        if self.remote_saved(ctx, Err(message.clone())) {
            return;
        }
        let title = text(ERROR_TITLE).unwrap_or_else(|| ERROR_TITLE_FALLBACK.into());
        alert(ctx, title, message);
        if self.update_mode == UpdateMode::Save {
            self.update_mode = UpdateMode::Normal;
        }
        if let Some(editor) = self.editor.as_mut() {
            editor.set_save_disabled(false);
            self.dirty = true;
        }
    }

    fn saved(&mut self, ctx: &mut Ctx) {
        match self.update_mode {
            UpdateMode::Normal => self.close(ctx),
            UpdateMode::Save => toast(ctx, "${notification.wired.saved}"),
            UpdateMode::SaveIntoOther => toast(ctx, "${notification.wired.pasted_into}"),
        }
        self.update_mode = UpdateMode::Normal;
        if let Some(editor) = self.editor.as_mut() {
            editor.set_save_disabled(false);
            self.dirty = true;
        }
    }

    fn play_fx_preview(&mut self, ctx: &mut Ctx) {
        let now = ctx.time() * 1000.0;
        let Some(preview) = self.editor.as_mut().and_then(|e| e.form.fx_previews_mut().next()) else { return };
        let Some(assets) = ctx.state.variable_fx_assets.clone() else { return };
        if self.fx_player.tick(preview, &assets, &mut ctx.state.assets, now) == fx_preview::Tick::Rezoomed {
            self.dirty = true;
        }
    }

    fn sync_leaderboard_edit(&mut self, ctx: &mut Ctx) {
        let dragged = ctx.state.leaderboard_edit.as_mut().and_then(|e| e.dragged.take());
        let Some(editor) = self.editor.as_mut() else {
            ctx.state.leaderboard_edit = None;
            return;
        };
        if let Some(location) = dragged {
            editor.element.set_leaderboard_location(&mut editor.form, location);
            self.dirty = true;
        }
        let Some(revision) = editor.element.leaderboard_revision() else {
            ctx.state.leaderboard_edit = None;
            return;
        };
        if ctx.state.leaderboard_edit.as_ref().is_none_or(|e| e.revision != revision) {
            ctx.state.leaderboard_edit = editor.element.leaderboard_edit();
        }
    }
}

impl Module<Client> for Wired {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.serve_requests(ctx);
        self.sync_area(ctx);
        self.remote_goes_on(ctx);
        if self.dirty
            && let Some(editor) = self.editor.as_mut()
        {
            editor.refresh_sources();
        }
        self.sync_leaderboard_edit(ctx);
        self.play_fx_preview(ctx);
        if self.dirty {
            highlight::apply(self.editor.as_ref().map(Editor::picks).as_ref(), &mut ctx.state.furni_filters);
        }
        if let Some(text) = ctx.state.focus.as_ref().filter(|f| f.is(NAME, pickers::SEARCH)).map(|f| f.text.clone()) {
            self.searched(ctx, &text);
        } else {
            self.searching = None;
        }
        self.follow_search(ctx);
        let typed = ctx.state.focus.as_ref().filter(|f| f.is(NAME, FIELD)).map(|f| f.text.clone());
        match typed {
            Some(text) => {
                if let (Some(accepted), Some(focus)) = (self.typed(&text), ctx.state.focus.as_mut()) {
                    focus.text = accepted;
                }
                if let Some(focus) = ctx.state.focus.as_ref() {
                    self.remember_selection(focus);
                }
            }
            None if self.focused.is_some() => {
                self.focused = None;
                self.dirty = true;
            }
            None => {}
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Some(kind) = WiredKind::from_event(name) {
            return self.open(ctx, kind, r);
        }
        match name {
            "Open" => {
                let stuff = r.int().unwrap_or(0);
                ctx.send("Open", |w| {
                    w.int(stuff);
                });
            }
            "WiredSaveSuccess" => {
                if !self.remote_saved(ctx, Ok(())) {
                    self.saved(ctx);
                }
            }
            "WiredValidationError" => self.validation_failed(ctx, r),
            "WiredRewardResult" => {
                let reason = r.int().unwrap_or(0);
                match reason {
                    PRODUCT_DONATED => alert(ctx, "${wiredfurni.rewardsuccess.title}", "${wiredfurni.rewardsuccess.body}"),
                    BADGE_DONATED => alert(ctx, "${wiredfurni.badgereceived.title}", "${wiredfurni.badgereceived.body}"),
                    _ => alert(ctx, "${wiredfurni.rewardfailed.title}", format!("${{wiredfurni.rewardfailed.reason.{reason}}}")),
                }
            }
            "WiredPermissions" => {
                let (Ok(can_modify), Ok(can_read)) = (r.bool(), r.bool()) else { return };
                ctx.state.wired_permissions = crate::host::WiredPermissions { can_modify, can_read };
            }
            "ObjectRemove" => {
                let Ok(id) = parse_object_remove(r) else { return };
                match self.editor.as_mut() {
                    Some(editor) if editor.def.id == id => self.close(ctx),
                    Some(editor) => self.dirty |= editor.stuff_removed(id),
                    None => {}
                }
            }
            "CloseConnection" => self.close(ctx),
            "WiredWebApiKeyResult" => {
                let (Ok(id), Ok(read), Ok(key)) = (r.int(), r.bool(), r.string()) else { return };
                if let Some(editor) = self.editor.as_mut().filter(|e| e.def.id == id) {
                    editor.element.captured(&mut editor.form, elements::custom::Captured::ApiKey { read, key });
                    self.dirty = true;
                }
            }
            "GuildMemberships" => {
                if let Ok(guilds) = proto::messages::parse_guild_memberships(r) {
                    self.guild_memberships(guilds);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::WiredEditorReset => self.close(ctx),
            ref event if event.ends_room() => {
                self.pending = None;
                self.forget_remote(ctx);
                self.close(ctx);
            }
            Event::WiredVariablesReady => {
                self.variables_ready(ctx);
                self.remote_variables_ready(ctx);
            }
            Event::WiredSetup(ref order) => self.ordered(ctx, order),
            Event::Selected(Some(target)) => {
                let id = match target {
                    Target::Furni(id) => id,
                    Target::WallItem(id) => -id,
                    Target::Unit(_) => return,
                };
                if self.menu.copy_into {
                    return;
                }
                if let Some(editor) = self.editor.as_mut() {
                    self.dirty |= editor.stuff_selected(id);
                }
            }
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Release { .. } => {
                self.knob = None;
                self.release_floor();
                self.keep_searching(ctx);
            }
            Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::WiredStyleChanged => self.follow_style(ctx),
            Event::Wheel { steps, x, y } => self.wheel_hierarchy(ctx, x as i32, y as i32, wheel_distance(steps)),
            Event::Submit { ref focus } if focus.is(NAME, pickers::SEARCH) => self.search_submitted(ctx),
            Event::Submit { ref focus } if focus.is(NAME, search_menu::FIELD) => self.pick_first_found(ctx),
            Event::Submit { ref focus } if focus.is(NAME, FIELD) && self.focused_area() => {
                if let Some(f) = ctx.state.focus.as_mut() {
                    f.insert("\r");
                }
            }
            Event::Cancel { ref focus } if focus.is(NAME, pickers::SEARCH) => self.hide_picker(ctx),
            Event::Cancel { ref focus } if focus.is(NAME, search_menu::FIELD) => self.cancel_search(ctx),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.refresh_message_preview(ctx);
        self.paint(ctx, frame);
    }
}
