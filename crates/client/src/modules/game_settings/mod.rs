mod account;
mod changes;
mod config;
mod controls;
mod lines;
mod place;
mod preferences;
mod spotlight;
mod texts;
mod updates;
mod views;
mod window;

use crate::content::localization::Params;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    AddFilteredWord, GetFilteredWords, GetLinkedAccounts, RemoveFilteredWord, ResetPhoneNumberState, UnlinkResult, WordFilterChange,
    parse_account_preferences, parse_filtered_words, parse_linked_accounts,
};
use proto::wire::Reader;

use self::account::Account;
use self::changes::Stage;
use self::config::Config;
use self::controls::{Access, Button, Choice, Click, Page, Slider, WORD_FIELD};
use self::lines::{Model, PhoneRow};
pub use self::preferences::{Preferences, UiFlag};
use self::place::Place;
use self::spotlight::Spotlight;
use self::texts::Texts;
use self::updates::UpdateState;
use self::window::{Look, SettingsWindow};
use crate::engine::keybinds::Shortcut;
use crate::engine::options::Options;
use crate::additions::{AdditionUse, touched};
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Focus, Frame, OptOut, State};
use crate::modules::client_update::UpdateRequest;
use crate::modules::game_sound::Volumes;
use crate::session::phone::PhoneVerification;
use crate::windows::dropdown::DropPopup;
use crate::windows::{WindowPainter, panel};

const NAME: &str = "game_settings";
const PERFORMANCE_PERIOD: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
struct Seen {
    options: Options,
    preferences: Preferences,
    volumes: Volumes,
    translation: u32,
    account: Account,
    binding: Option<Shortcut>,
    refresh_hz: Option<u32>,
    window: (u32, u32),
    native_zoom: render::Magnification,
    cinematic: bool,
    editing: bool,
    phone: PhoneVerification,
    update: UpdateState,
}

impl Seen {
    fn is_current(&self, state: &State, account: &Account) -> bool {
        self.options == state.options
            && self.preferences == state.preferences
            && self.volumes == state.sound.volumes
            && self.translation == state.translation.revision()
            && self.account == *account
            && self.binding == state.binding
            && self.refresh_hz == state.screen.refresh_hz
            && self.window == state.screen.window
            && self.native_zoom == state.screen.native_zoom
            && self.cinematic == state.cinematic.controls_camera()
            && self.editing == editing_word(state)
            && self.phone == state.phone
            && self.update == UpdateState::of(state)
    }

    fn of(state: &State, account: &Account) -> Self {
        Self {
            options: state.options.clone(),
            preferences: state.preferences.clone(),
            volumes: state.sound.volumes,
            translation: state.translation.revision(),
            account: account.clone(),
            binding: state.binding,
            refresh_hz: state.screen.refresh_hz,
            window: state.screen.window,
            native_zoom: state.screen.native_zoom,
            cinematic: state.cinematic.controls_camera(),
            editing: editing_word(state),
            phone: state.phone,
            update: UpdateState::of(state),
        }
    }
}

#[derive(Default)]
pub struct Settings {
    view: Option<SettingsWindow>,
    popup: Option<DropPopup>,
    drag: panel::Drag,
    sliding: Option<Slider>,
    account: Account,
    devices: Vec<String>,
    seen: Option<Seen>,
    added: Option<u32>,
    performance_clock: f32,
    spotlight: Option<Spotlight>,
}

impl ModuleDef<Client> for Settings {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Settings window: graphics, sound, chat, controls, room, privacy and account")
        .autoload(38)
        .packets(&["AccountPreferences", "LinkedAccounts", "UnlinkAccountResult", "GetCustomFilterResult", "ModifyCustomFilterResult"])
        .layer(120);
}

fn texts(state: &State) -> &'static Texts {
    texts::for_hotel(state.language_hotel())
}

fn editing_word(state: &State) -> bool {
    state.focus.as_ref().is_some_and(|focus| focus.is(NAME, WORD_FIELD))
}

impl Settings {
    fn toggle(&mut self, ctx: &mut Ctx) {
        if self.view.is_some() {
            return self.close(ctx);
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        let texts = texts(state);
        let Some(mut view) = SettingsWindow::new(&mut state.views, &boot.content.ui, &boot.gamedata.texts, &mut state.text, texts) else {
            return;
        };
        view.fit(state.screen.size());
        view.window.center(state.screen.size());
        view.show_performance(&state.stats, texts);
        state.ui.activate(view.window.id());
        self.view = Some(view);
        self.seen = None;
    }

    fn reopen(&mut self, ctx: &mut Ctx) {
        let Some((page, origin)) = self.view.as_ref().map(|view| (view.page(), view.window.origin)) else { return };
        self.close(ctx);
        self.toggle(ctx);
        self.turn(ctx, page);
        if let Some(view) = self.view.as_mut() {
            view.window.origin = origin;
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        (self.view, self.spotlight) = (None, None);
        self.turn_added(ctx, None);
        self.popup = None;
        self.sliding = None;
        ctx.state.binding = None;
        self.account.status = None;
        if editing_word(ctx.state) {
            ctx.state.focus = None;
        }
        ctx.emit(Event::WiredWarningOptOut(OptOut::Dismiss));
    }

    fn turn_added(&mut self, ctx: &mut Ctx, tab: Option<u32>) {
        let added = &mut ctx.state.additions.settings;
        if added.open == tab {
            return;
        }
        (added.open, added.is_shown) = (tab, tab.is_some());
        if let Some(shown) = added.shown_mut() {
            shown.revision = 0;
        }
        self.added = None;
        if let (Some(view), Some(tab)) = (self.view.as_mut(), tab) {
            view.turn_added(tab);
        }
        ctx.emit(Event::Addition(AdditionUse::TabTurned));
    }

    fn refresh_added(&mut self, state: &mut State) -> bool {
        let Some(view) = self.view.as_mut() else { return false };
        view.set_added(&state.additions.settings.tabs);
        view.fit(state.screen.size());
        if view.open_added().is_none() {
            return false;
        }
        let Some(tab) = state.additions.settings.shown() else {
            (state.additions.settings.open, self.seen) = (None, None);
            view.turn(view.page(), texts(state));
            return false;
        };
        if self.added != Some(tab.revision) {
            self.added = Some(tab.revision);
            view.show_added(&tab.body);
            let (x, y) = state.ui.mouse;
            view.window.hover(x, y, false);
        }
        true
    }

    fn turn(&mut self, ctx: &mut Ctx, page: Page) {
        self.turn_added(ctx, None);
        self.spotlight = None;
        let Some(view) = self.view.as_mut() else { return };
        view.turn(page, texts(ctx.state));
        self.seen = None;
        match page {
            Page::Sound => self.devices = sound::device::names(),
            Page::Account => {
                self.account.status = None;
                ctx.post(&GetLinkedAccounts);
                if ctx.state.boot.as_ref().is_some_and(|boot| lines::word_filter_enabled(&Config::new(&boot.gamedata.variables))) {
                    ctx.post(&GetFilteredWords);
                }
            }
            _ => {}
        }
    }

    fn picked(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(popup) = self.popup.take() else { return false };
        let inside = popup.window.contains(x, y);
        let Some(index) = popup.picked(x, y) else { return inside };
        if let Some(choice) = Choice::named(popup.menu) {
            changes::choose(ctx, choice, index, &self.devices);
        }
        true
    }

    fn unlink(&mut self, ctx: &mut Ctx, index: usize) {
        let texts = texts(ctx.state);
        let Some(account) = self.account.ask_unlink(index) else { return };
        ctx.emit(Event::Alert(Alert {
            kind: AlertKind::ConfirmThen(ConfirmAction::UnlinkAccount),
            title: texts.unlink_title.into(),
            summary: texts.unlink_confirm.fill_param("provider", account.provider.name()),
        }));
    }

    fn add_word(&mut self, ctx: &mut Ctx) {
        if let Some(word) = self.account.take_new_word() {
            ctx.post(&AddFilteredWord(word));
            ctx.state.focus = Some(Focus::new(NAME, WORD_FIELD, ""));
        }
    }

    fn push(&mut self, ctx: &mut Ctx, button: Button) {
        match button {
            Button::LogOut => ctx.emit(Event::ExitRequested),
            Button::VerifyPhone => {
                self.account.phone_reset = true;
                ctx.post(&ResetPhoneNumberState);
            }
            Button::Unlink(index) => self.unlink(ctx, index),
            Button::AddWord => self.add_word(ctx),
            Button::LookForUpdates => ctx.emit(Event::Update(UpdateRequest::Look)),
            Button::ShowUpdate => ctx.emit(Event::Update(UpdateRequest::Show)),
            Button::GoBack => ctx.emit(Event::Update(UpdateRequest::GoBack)),
            Button::OfferAgain => ctx.state.options.updates.skipped = None,
            Button::RemoveWord(index) => {
                if let Some(word) = self.account.words.get(index) {
                    ctx.post(&RemoveFilteredWord(word.clone()));
                }
            }
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.picked(ctx, x, y) {
            return;
        }
        let Some(view) = self.view.as_ref() else { return };
        let path = panel::clicked(&view.window, &ctx.state.ui, x, y);
        let added = path.as_ref().filter(|_| view.open_added().is_some()).and_then(|path| touched(&view.window, path));
        if let Some((name, at)) = added {
            return ctx.emit(Event::Addition(AdditionUse::Clicked { name, at }));
        }
        let click = path.and_then(|path| Click::of(&path));
        let binding = ctx.state.binding.take();
        match click {
            None | Some(Click::Slider(_)) => {}
            Some(Click::Close) => self.close(ctx),
            Some(Click::Reset) => changes::reset(ctx, view.page()),
            Some(Click::Page(page)) => self.turn(ctx, page),
            Some(Click::Added(tab)) => self.turn_added(ctx, Some(tab)),
            Some(Click::Menu(choice)) => {
                let Some(boot) = ctx.state.boot.clone() else { return };
                self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &view.window, choice.name(), ctx.state.ui.desktop);
            }
            Some(Click::Segment(segments, index)) => changes::pick_segment(ctx, segments, index),
            Some(Click::Switch(switch)) => changes::flip(ctx, switch),
            Some(Click::Key(shortcut)) => ctx.state.binding = (binding != Some(shortcut)).then_some(shortcut),
            Some(Click::Button(button)) => self.push(ctx, button),
            Some(Click::WordField) => ctx.state.focus = Some(Focus::new(NAME, WORD_FIELD, self.account.draft.clone())),
        }
    }

    fn slide(&mut self, ctx: &mut Ctx, x: i32, stage: Stage) {
        let (Some(slider), Some(view)) = (self.sliding, self.view.as_ref()) else { return };
        if let Some(position) = view.slider_value(&Click::Slider(slider).name(), x) {
            changes::slide(ctx, slider, position, stage);
        }
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|_| self.popup.is_none()) else { return };
        let path = panel::clicked(&view.window, &ctx.state.ui, x, y);
        let added = path.as_ref().filter(|_| view.open_added().is_some()).and_then(|path| touched(&view.window, path));
        if let Some((name, at)) = added {
            ctx.emit(Event::Addition(AdditionUse::Pressed { name, at, x }));
        }
        let pressed = path.and_then(|path| Click::of(&path));
        if let Some(Click::Slider(slider)) = pressed {
            self.sliding = Some(slider);
            self.slide(ctx, x, Stage::Moving);
        } else {
            self.drag.press(&view.window, &ctx.state.ui, x, y);
        }
    }

    fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        self.slide(ctx, x, Stage::Moving);
        if let Some(popup) = self.popup.as_mut() {
            popup.window.hover(x, y, false);
        }
        if let Some(view) = self.view.as_mut() {
            self.drag.hover(&mut view.window, x, y);
        }
    }

    fn refresh(&mut self, state: &mut State) {
        if self.refresh_added(state) {
            return;
        }
        let (Some(view), Some(boot)) = (self.view.as_mut(), state.boot.clone()) else { return };
        view.fit(state.screen.size());
        if self.seen.as_ref().is_some_and(|seen| seen.is_current(state, &self.account)) {
            return;
        }
        let model = Model {
            texts: texts(state),
            config: Config::new(&boot.gamedata.variables),
            options: &state.options,
            preferences: &state.preferences,
            lent: state.lent,
            volumes: state.sound.volumes,
            translation: state.translation.own(),
            account: &self.account,
            devices: &self.devices,
            binding: state.binding,
            refresh_hz: state.screen.refresh_hz,
            window: state.screen.window,
            native_zoom: state.screen.native_zoom,
            camera: Access::open_if(!state.cinematic.controls_camera()),
            update: UpdateState::of(state),
            lighting: state.lighting(),
            phone: if state.phone.can_restart(&boot.gamedata.variables) { PhoneRow::Shown } else { PhoneRow::Hidden },
        };
        let lines = model.lines(view.page());
        self.seen = Some(Seen::of(state, &self.account));
        let editing_word = editing_word(state);
        view.fill(&lines, &mut Look { ui: &boot.content.ui, cache: &mut state.text, draft: &self.account.draft, editing_word });
        let (x, y) = state.ui.mouse;
        view.window.hover(x, y, false);
    }
}

impl Settings {
    fn show(&mut self, ctx: &mut Ctx, place: Place) {
        if self.view.is_none() {
            self.toggle(ctx);
        }
        self.turn(ctx, place.page);
        self.spotlight = place.section.map(Spotlight::on);
    }

    fn point_out(&mut self) {
        let (Some(spotlight), Some(view)) = (self.spotlight.as_mut(), self.view.as_mut()) else { return };
        if spotlight.is_new() {
            view.scroll_to(spotlight.section);
        }
        view.paint_rows(spotlight.section, spotlight.color);
        if spotlight.is_over() {
            self.spotlight = None;
        }
    }
}

impl Module<Client> for Settings {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "AccountPreferences" => {
                if let Ok(preferences) = parse_account_preferences(r) {
                    ctx.state.preferences.apply(&preferences);
                }
            }
            "LinkedAccounts" => {
                if let Ok(linked) = parse_linked_accounts(r) {
                    self.account.linked = Some(linked);
                }
            }
            "UnlinkAccountResult" => {
                if let Ok(result) = UnlinkResult::parse(r) {
                    self.account.unlinked(result, texts(ctx.state));
                }
            }
            "GetCustomFilterResult" => {
                if let Ok(words) = parse_filtered_words(r) {
                    self.account.known_words(words);
                }
            }
            _ => {
                if let Ok(change) = WordFilterChange::parse(r) {
                    self.account.changed(change);
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if let Some(focus) = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, WORD_FIELD))
            && self.account.draft != focus.text
        {
            self.account.draft.clone_from(&focus.text);
        }
        if let Some(spotlight) = self.spotlight.as_mut() {
            spotlight.advance(dt);
        }
        let Some(view) = self.view.as_mut().filter(|view| view.page() == Page::Graphics) else { return };
        self.performance_clock -= dt;
        if self.performance_clock <= 0.0 {
            self.performance_clock = PERFORMANCE_PERIOD;
            view.show_performance(&ctx.state.stats, texts(ctx.state));
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ToggleSettings => self.toggle(ctx),
            Event::ClientLink(link) => {
                if let Some(place) = Place::linked(link) {
                    self.show(ctx, place);
                }
            }
            Event::LanguageChanged => self.reopen(ctx),
            Event::WiredWarningOptOut(OptOut::Accepted) => changes::ignore_wired_warning(ctx),
            Event::Confirmed(ConfirmAction::UnlinkAccount) => {
                if let Some(request) = self.account.confirm_unlink() {
                    ctx.post(&request);
                }
            }
            Event::Dismissed(ConfirmAction::UnlinkAccount) => self.account.dismiss_unlink(),
            Event::Submit { focus } if focus.is(NAME, WORD_FIELD) => self.add_word(ctx),
            &Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            &Event::Release { x, .. } => {
                self.slide(ctx, x as i32, Stage::Settled);
                self.sliding = None;
                self.drag.release();
            }
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Wheel { steps, x, y } => {
                if let Some(view) = self.view.as_mut().filter(|_| self.popup.is_none()) {
                    panel::wheel(&mut view.window, steps, x as i32, y as i32);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        self.refresh(state);
        self.point_out();
        let Some(view) = self.view.as_mut() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        let bitmaps: Vec<(&str, &[render::Quad])> = match state.additions.settings.shown() {
            Some(tab) => tab.bitmaps.iter().map(|(name, quads)| (name.as_str(), quads.as_slice())).collect(),
            None => Vec::new(),
        };
        painter.bitmaps = &bitmaps;
        painter.window(&mut view.window, &mut state.ui);
        painter.bitmaps = &[];
        if let Some(popup) = self.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
