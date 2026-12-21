mod chat;
mod config;
mod menu;
mod other;
mod preferences;
mod sound;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{OnlineIndicator, parse_account_preferences};
use proto::wire::Reader;
use ui::window::Window;

use self::chat::ChatView;
use self::config::Config;
use self::menu::Category;
use self::other::{KEYBOARD_LAYOUT, Lock, OtherClick, OtherView, Toggle};
pub use self::preferences::{Preferences, UiFlag};
use self::sound::{SliderDrag, SoundClick, SoundView};
use crate::windows::dropdown::{DropPopup, Menus};
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame, OptOut};
use crate::modules::game_sound::SoundRequest;
use crate::windows::WindowPainter;

const SETTINGS_SLOT: usize = 1;
const PANEL_RIGHT: i32 = 200;
const SAVED_VOLUME_SETTERS: usize = 4;

enum Panel {
    Sound(SoundView),
    Chat(ChatView),
    Other(OtherView),
}

impl Panel {
    fn window(&self) -> &Window {
        match self {
            Self::Sound(v) => &v.window,
            Self::Chat(v) => &v.window,
            Self::Other(v) => &v.window,
        }
    }

    fn window_mut(&mut self) -> &mut Window {
        match self {
            Self::Sound(v) => &mut v.window,
            Self::Chat(v) => &mut v.window,
            Self::Other(v) => &mut v.window,
        }
    }

    fn menu_at(&self, path: &[String]) -> Option<&'static str> {
        match self {
            Self::Sound(_) => None,
            Self::Chat(v) => v.menu_at(path),
            Self::Other(v) => v.menu_at(path),
        }
    }
}

#[derive(Default)]
pub struct Settings {
    menu: Option<Window>,
    visible: bool,
    panels: Vec<Panel>,
    popup: Option<DropPopup>,
    slider: Option<(usize, SliderDrag)>,
}

impl ModuleDef<Client> for Settings {
    const MANIFEST: Manifest = Manifest::new("game_settings").views(views::VIEWS)
        .describe("Settings dropdown below the purse with sound, chat and other preferences")
        .autoload(38)
        .packets(&["AccountPreferences"])
        .layer(120);
}

impl Settings {
    fn open(&mut self, ctx: &mut Ctx, category: Category) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (layouts, config) = (&boot.content.ui.settings, Config::of(&boot.gamedata));
        let panel = match category {
            Category::Sound => Panel::Sound(SoundView::new(&layouts.sound.root, ctx.state.sound.volumes)),
            Category::Chat => Panel::Chat(ChatView::new(&layouts.chat.root, &config, ctx.state.preferences.chat)),
            Category::Other => Panel::Other(OtherView::new(&layouts.other.root, &config, &ctx.state.preferences)),
            Category::AccountConnections | Category::WordFilter => {
                log::info!("settings: {category:?} is not ported yet");
                self.visible = !self.visible;
                return;
            }
        };
        let mut panel = panel;
        let window = panel.window_mut();
        crate::windows::autosize(window, &boot.content.ui, &mut ctx.state.text);
        let root = window.root.rect;
        window.origin = (ctx.state.screen.width as i32 - root.w - PANEL_RIGHT - root.x, 0);
        self.panels.push(panel);
        self.visible = !self.visible;
    }

    fn close(&mut self, ctx: &mut Ctx, index: usize) {
        if index >= self.panels.len() {
            return;
        }
        match self.panels.remove(index) {
            Panel::Sound(view) => {
                for _ in 0..SAVED_VOLUME_SETTERS {
                    ctx.emit(Event::Sound(SoundRequest::SetVolumes(view.volumes())));
                }
            }
            Panel::Chat(view) => save_chat(ctx, &view),
            Panel::Other(_) => ctx.emit(Event::WiredWarningOptOut(OptOut::Dismiss)),
        }
        self.slider = None;
    }

    fn picked(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(popup) = self.popup.take() else { return false };
        let inside = popup.window.contains(x, y);
        let Some(index) = popup.picked(x, y) else { return inside };
        let Some(panel) = self.panels.iter_mut().find(|p| p.window().id() == popup.owner) else { return true };
        match panel {
            Panel::Chat(view) => {
                if view.select(popup.menu, index) {
                    save_chat(ctx, view);
                }
            }
            Panel::Other(view) => {
                if popup.menu == KEYBOARD_LAYOUT {
                    if view.select(popup.menu, index) {
                        let layout = index as i32;
                        ctx.state.preferences.keyboard_layout = layout;
                        ctx.send("SetKeyboardLayout", |w| {
                            w.int(layout);
                        });
                    }
                } else if view.select(popup.menu, index) {
                    let indicator = OnlineIndicator::from_wire(index as i32);
                    ctx.state.preferences.online_indicator = indicator;
                    ctx.send("SetOnlineIndicatorPreference", |w| {
                        w.int(indicator.wire());
                    });
                }
            }
            Panel::Sound(_) => {}
        }
        true
    }

    fn click_panel(&mut self, ctx: &mut Ctx, index: usize, path: &[String]) {
        if let Some(menu) = self.panels[index].menu_at(path) {
            let Some(boot) = ctx.state.boot.clone() else { return };
            self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, self.panels[index].window(), menu, ctx.state.ui.desktop);
            return;
        }
        match &mut self.panels[index] {
            Panel::Sound(view) => match view.click(path) {
                Some(SoundClick::Back) => self.close(ctx, index),
                Some(SoundClick::Off(kind)) => ctx.emit(Event::Sound(SoundRequest::PreviewVolumes(view.save_volume(kind, 0.0)))),
                Some(SoundClick::On(kind)) => ctx.emit(Event::Sound(SoundRequest::PreviewVolumes(view.save_volume(kind, 1.0)))),
                None => {}
            },
            Panel::Chat(_) if path.last().is_some_and(|n| n == "back_btn") => self.close(ctx, index),
            Panel::Chat(_) => {}
            Panel::Other(view) => match view.click(path) {
                Some(OtherClick::Back) => self.close(ctx, index),
                Some(OtherClick::Toggle(toggle, on)) => toggled(ctx, toggle, on),
                Some(OtherClick::ConfirmWarningOptOut) => ctx.emit(Event::WiredWarningOptOut(OptOut::Ask)),
                Some(OtherClick::ResetPhoneNumber) => ctx.send("ResetPhoneNumberState", |_| {}),
                None => {}
            },
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.picked(ctx, x, y) {
            return;
        }
        let frame = &ctx.state.ui;
        if let Some(index) = self.panels.iter().rposition(|p| p.window().accepts(frame, x, y)) {
            if let Some(path) = self.panels[index].window().hit(x, y) {
                self.click_panel(ctx, index, &path);
            }
            return;
        }
        let Some(menu) = self.menu.as_ref().filter(|m| self.visible && m.accepts(frame, x, y)) else { return };
        if let Some(category) = menu.hit(x, y).as_deref().and_then(Category::classify) {
            self.open(ctx, category);
        }
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let frame = &ctx.state.ui;
        let Some(index) = self.panels.iter().rposition(|p| p.window().accepts(frame, x, y)) else { return };
        if let Panel::Sound(view) = &self.panels[index] {
            self.slider = view.grab(x, y).map(|drag| (index, drag));
        }
    }

    fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some((index, drag)) = self.slider
            && let Some(Panel::Sound(view)) = self.panels.get_mut(index)
        {
            ctx.emit(Event::Sound(SoundRequest::PreviewVolumes(view.drag(&drag, x))));
        }
        for panel in &mut self.panels {
            panel.window_mut().hover(x, y, false);
        }
        if let Some(menu) = self.menu.as_mut().filter(|_| self.visible) {
            menu.hover(x, y, false);
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.window.hover(x, y, false);
        }
    }
}

fn save_chat(ctx: &mut Ctx, view: &ChatView) {
    if chat::update(&mut ctx.state.preferences.chat, view.preferences()) {
        let preferences = ctx.state.preferences.chat;
        ctx.send("SetChatPreferences", |w| preferences.write(w));
    }
}

fn set_ui_flag(ctx: &mut Ctx, flag: UiFlag, on: bool) {
    if let Some(flags) = ctx.state.preferences.set_flag(flag, on) {
        ctx.send("SetUIFlags", |w| {
            w.int(flags);
        });
    }
}

fn toggled(ctx: &mut Ctx, toggle: Toggle, on: bool) {
    let preferences = &mut ctx.state.preferences;
    match toggle {
        Toggle::IgnoreRoomInvites => {
            preferences.room_invites_ignored = on;
            ctx.send("SetIgnoreRoomInvites", |w| {
                w.bool(on);
            });
        }
        Toggle::DisableWiredWhisper => {
            preferences.wired.whisper_disabled = on;
            let wired = preferences.wired.clone();
            ctx.send("WiredSetPreferences", |w| wired.write(w));
        }
        Toggle::IgnoreWiredWarning => set_ui_flag(ctx, UiFlag::WiredWarningIgnored, on),
        Toggle::CollapseAvatarActions => preferences.avatar_actions_collapsed = on,
        Toggle::DisableCameraFollow if ctx.state.cinematic.controls_camera() => {}
        Toggle::DisableCameraFollow => {
            ctx.send("SetRoomCameraPreferences", |w| {
                w.bool(on);
            });
            ctx.state.preferences.camera_follow_disabled = on;
        }
    }
}

impl Module<Client> for Settings {
    fn packet(&mut self, ctx: &mut Ctx, _name: &str, r: &mut Reader) {
        if let Ok(p) = parse_account_preferences(r) {
            ctx.state.preferences.apply(&p);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ToggleSettings => self.visible = !self.visible,
            Event::WiredWarningOptOut(OptOut::Accepted) => {
                set_ui_flag(ctx, UiFlag::WiredWarningIgnored, true);
                for panel in &mut self.panels {
                    if let Panel::Other(view) = panel {
                        view.warning_ignored();
                    }
                }
            }
            Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Release { .. } => self.slider = None,
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        if !self.visible {
            state.extensions.detach(Extension::Settings);
        }
        if self.visible && self.menu.is_none() {
            let config = Config::of(&boot.gamedata);
            let settings = &ui.settings;
            let mut menu = menu::build(&settings.menu.root, &settings.category.root, &config, &menu::categories(&config));
            crate::windows::autosize(&mut menu, ui, &mut state.text);
            self.menu = Some(menu);
        }
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        if let Some(menu) = self.menu.as_mut().filter(|_| self.visible) {
            state.extensions.attach_at(Extension::Settings, menu.root.rect.h, SETTINGS_SLOT);
            let top = state.extensions.top(Extension::Settings).unwrap_or_default();
            menu.origin = (Extensions::left(state.screen.width) - menu.root.rect.x, top - menu.root.rect.y);
            menu.anchored = true;
            painter.window(menu, &mut state.ui);
        }
        let lock = if state.cinematic.controls_camera() { Lock::Cinematic } else { Lock::Free };
        for panel in &mut self.panels {
            if let Panel::Other(view) = panel {
                view.lock_camera(lock);
            }
            painter.window(panel.window_mut(), &mut state.ui);
        }
        if let Some(popup) = self.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
