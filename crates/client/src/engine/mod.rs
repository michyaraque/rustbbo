pub mod browser;
pub mod extensions;
pub mod input;
pub mod keybinds;

pub mod assets;
pub mod compose;
pub mod options;
pub mod pace;
pub mod pick;
pub mod text;

const CONNECTING: &str = "Connecting to game";

use ::assets::cache::ResponseCache;
use ::assets::fetch::Http;
use platform::clock::{Duration, Instant};
use platform::notice::{Failure, failed};
use platform::socket::{NetEvent, Transport};
use proto::crypto::OsRandom;
use proto::session::{Incoming, Notice, Session};
use render::{AvatarVolume, DrawList, Renderer, Timing};

use self::assets::AssetStore;
use self::keybinds::{Action, Binding, Key, Mods, Press, Shortcut};
use crate::scene::lighting::{Wishes, projection, turn_on};
use self::options::{InterfaceScale, Switch, Options, OptionsFile};
use crate::host::{Access, Event, Frame, Link, Modules, Net, NetCommand, Phase, Screen, Settings, State, ToolbarIcon};
use crate::windows::editing::{FieldId, FieldMemory};
use crate::windows::panel::wheel_distance;
use ui::edit::Selection;

const GPU_MEMORY_PERIOD: f32 = 0.5;
const DOWNLOADS: usize = 16;

struct Connection {
    heard: Instant,
    session: Session,
    transport: Transport,
}

pub struct Engine {
    pub state: State,
    pub modules: Modules,
    connection: Option<Connection>,
    rng: OsRandom,
    frame: Frame,
    stacking: Vec<render::Quad>,
    pub list: DrawList,
    gpu_memory_clock: f32,
    caret_key: (FieldId, usize, Selection),
    blurred: bool,
    is_click_given: bool,
    fields: FieldMemory,
    options_file: OptionsFile,
    offered: Option<(Key, bool)>,
    refilling: bool,
}

enum Pumped {
    Opened,
    Notice(Notice),
    Message(Incoming),
    Closed(String),
}

impl Engine {
    pub fn new(settings: Settings, register: impl FnOnce(&mut Modules)) -> Self {
        let disk = settings.cache_dir.clone().map(ResponseCache::new);
        let (options_file, options) = OptionsFile::load(settings.cache_dir.as_deref());
        let mut state = State {
            assets: AssetStore::new(Http::new(disk), DOWNLOADS, options.display.image_bytes()),
            options,
            updates: Default::default(),
            binding: None,
            settings,
            net: Net::default(),
            screen: Screen::default(),
            boot: None,
            views: Default::default(),
            badge_limits: Default::default(),
            item_overlays: None,
            local_server: None,
            room: None,
            units: Default::default(),
            text: Default::default(),
            input: String::new(),
            input_selection: Default::default(),
            stats: Default::default(),
            hits: Default::default(),
            selected: None,
            ui: Default::default(),
            me: None,
            furni: Default::default(),
            furni_filters: Default::default(),
            holder_highlights: Default::default(),
            chooser: Default::default(),
            dressing: Default::default(),
            lent: Default::default(),
            spectator: Default::default(),
            spotlight: Default::default(),
            rests_lights: false,
            cinematic: Default::default(),
            wired_effects: Default::default(),
            wired_environment: Default::default(),
            wired_clicks: Default::default(),
            wired_style: Default::default(),
            compositions: Default::default(),
            capture: Default::default(),
            furni_labels: Default::default(),
            area_selection: Default::default(),
            wired_permissions: Default::default(),
            placing: None,
            placing_unit: None,
            placing_class: String::new(),
            placing_look: crate::host::CarriedLook::default(),
            purchase_ghost: None,
            menus_minimized: false,
            social: Default::default(),
            hud: Default::default(),
            hidden_parts: Default::default(),
            unlocked_windows: Default::default(),
            focus: None,
            loading: Default::default(),
            chat_style: Default::default(),
            modifiers: Default::default(),
            hover_tile: None,
            hover_wall: None,
            pointer_captured: false,
            extensions: Default::default(),
            sound: Default::default(),
            friends: Default::default(),
            wallet: Default::default(),
            unseen: Default::default(),
            pending: Default::default(),
            owned_furni: Default::default(),
            recycling: Default::default(),
            additions: Default::default(),
            language: None,
            habbicons: Default::default(),
            stacked_additions: Default::default(),
            sent_lines: Default::default(),
            room_settings: None,
            home_room: 0,
            chat_block: Default::default(),
            chat_dress: Default::default(),
            chat_history: Default::default(),
            added_commands: Vec::new(),
            preferences: Default::default(),
            hotel: Default::default(),
            phone: Default::default(),
            exit: None,
            raise_window: false,
            clipboard: None,
            leaderboard_edit: None,
            wired_variables: Default::default(),
            wired_values: Default::default(),
            wired_variable_history: Default::default(),
            variable_fx_assets: None,
            avatar_effects: Default::default(),
            moderation: Default::default(),
            builders_club: Default::default(),
            snow_war: Default::default(),
            quiet_placing: None,
            floor_draft: None,
            club: Default::default(),
            translation: Default::default(),
        };
        let mut modules = Modules::new();
        register(&mut modules);
        state.views = crate::views::Views::new(crate::views::Library::new(modules.manifests().flat_map(|(m, _)| m.views.iter())));
        Self {
            state,
            modules,
            connection: None,
            rng: OsRandom,
            frame: Frame::default(),
            stacking: Vec::new(),
            list: DrawList::default(),
            gpu_memory_clock: 0.0,
            caret_key: (FieldId::Chat, 0, Selection::default()),
            blurred: false,
            is_click_given: false,
            fields: FieldMemory::default(),
            offered: None,
            options_file,
            refilling: false,
        }
    }

    pub fn start(&mut self) {
        self.modules.autoload(&mut self.state);
    }

    pub fn emit(&mut self, event: Event) {
        match event {
            Event::Press { x, y } => {
                self.tell(event);
                self.is_click_given = self.state.ui.writes_at(x as i32, y as i32);
                if self.is_click_given {
                    self.tell(Event::Click { x, y });
                }
            }
            Event::Click { .. } if std::mem::take(&mut self.is_click_given) => {}
            _ => self.tell(event),
        }
    }

    fn tell(&mut self, event: Event) {
        match event {
            Event::Press { x, y } => {
                self.state.ui.press(x as i32, y as i32);
                self.state.text.field.press(x, y, self.modules.bus.time, self.state.modifiers.shift);
            }
            Event::Hover { x, y } => self.state.text.field.hover(x, y, self.state.ui.down),
            Event::Release { .. } => {
                self.state.ui.release();
                self.state.text.field.release();
            }
            Event::Wheel { steps, x, y } => self.state.ui.turn_wheel((x as i32, y as i32), wheel_distance(steps)),
            _ => {}
        }
        let aimed = match event {
            Event::Press { x, y }
            | Event::Click { x, y }
            | Event::RightClick { x, y }
            | Event::MiddlePress { x, y }
            | Event::DoubleClick { x, y }
            | Event::Release { x, y }
            | Event::Hover { x, y }
            | Event::Wheel { x, y, .. } => Some((x as i32, y as i32)),
            _ => None,
        };
        if let Some((x, y)) = aimed {
            self.state.ui.aim(x, y);
        }
        let clicked = matches!(event, Event::Click { .. });
        let kept = self.state.focus.as_ref().filter(|_| clicked).map(|f| (f.owner, f.field, f.text.clone(), f.selection));
        self.modules.emit(&mut self.state, event);
        if aimed.is_some() {
            self.state.ui.unaim();
        }
        if let Some((owner, field, text, selection)) = kept
            && let Some(focus) = self.state.focus.as_mut().filter(|f| f.is(owner, field) && f.text == text)
        {
            focus.selection = selection;
        }
    }

    pub fn forget_options(&mut self) {
        self.options_file = OptionsFile::default();
        self.state.options = Options::default();
    }

    pub fn offers_key(&mut self, key: Key, mods: Mods, press: Press) -> bool {
        if press == Press::Repeated
            && let Some((_, is_taken)) = self.offered.filter(|(last, _)| *last == key)
        {
            return is_taken;
        }
        let shift = self.state.modifiers.shift;
        let is_taken = self.state.binding.is_none() && !self.modules.admits(&mut self.state, &mut Event::KeyChord { key, mods, shift });
        self.offered = Some((key, is_taken));
        is_taken
    }

    pub fn key(&mut self, key: Key, mods: Mods) -> Option<Action> {
        self.state.options.shortcuts.action(key, mods)
    }

    pub fn bind(&mut self, key: Key, mods: Mods) -> bool {
        let Some(shortcut) = self.state.binding else { return false };
        match Binding::of(key, mods) {
            Binding::Refused => return true,
            Binding::Cancelled => {}
            Binding::Cleared => self.state.options.shortcuts.set(shortcut, None),
            Binding::Bound(chord) => self.state.options.shortcuts.set(shortcut, Some(chord)),
        }
        self.state.binding = None;
        true
    }

    fn scale_interface(&mut self, scale: Option<InterfaceScale>) {
        if let Some(scale) = scale {
            self.state.options.display.scale = scale;
        }
    }

    fn shortcut(&mut self, shortcut: Shortcut) {
        let (zoom, room) = (self.state.screen.zoom, self.state.screen.window);
        let window = match shortcut {
            Shortcut::Fullscreen => return self.state.options.display.fullscreen = !self.state.options.display.fullscreen,
            Shortcut::ZoomIn => return self.scale_interface(InterfaceScale::above(zoom, room)),
            Shortcut::ZoomOut => return self.scale_interface(InterfaceScale::below(zoom)),
            Shortcut::Performance => return self.state.show_performance(!self.state.is_on(Switch::Performance)),
            Shortcut::Navigator => ToolbarIcon::Navigator,
            Shortcut::Inventory => ToolbarIcon::Inventory,
            Shortcut::Catalog => ToolbarIcon::Catalogue,
        };
        if self.state.me.is_some() {
            self.emit(Event::Toolbar(window));
        }
    }

    pub fn perform(&mut self, action: Action) {
        match action {
            Action::Cancel => self.cancel(),
            Action::Submit => match self.state.focus.clone() {
                Some(focus) => self.emit(Event::Submit { focus }),
                None if self.state.chat_block.blocked() || !self.state.shows_chat_input() => {}
                None => {
                    let line = std::mem::take(&mut self.state.input);
                    let shift = self.state.modifiers.shift;
                    self.emit(Event::Text { line, shift });
                }
            },
            Action::FocusNext => {
                let backward = self.state.modifiers.shift;
                self.tab(backward);
            }
            Action::Shortcut(shortcut) => self.shortcut(shortcut),
            Action::Paste => {}
        }
    }

    pub fn tab(&mut self, backward: bool) {
        if let Some(focus) = self.state.focus.as_ref() {
            let (owner, field) = (focus.owner, focus.field);
            self.emit(Event::FocusNext { owner, field, backward });
        } else if self.state.room.is_some() && self.state.shows_chat_input() {
            self.emit(Event::Complete { backward });
        }
    }

    fn cancel(&mut self) {
        if let Some(focus) = self.state.focus.take() {
            self.emit(Event::Cancel { focus });
            self.state.placing = None;
        } else if self.state.placing.is_some() {
            self.state.placing = None;
        } else {
            self.close_top_window();
        }
    }

    pub fn close_top_window(&mut self) -> bool {
        let Some((x, y)) = self.state.ui.close_target() else { return false };
        let (x, y) = (x as f32, y as f32);
        self.emit(Event::Press { x, y });
        self.emit(Event::Click { x, y });
        self.emit(Event::Release { x, y });
        true
    }

    pub fn blur(&mut self, x: f32, y: f32) {
        if self.state.focus.is_some() && self.state.text.field.holds(self.state.editing_field(), x, y) {
            return;
        }
        self.blurred |= self.state.focus.take().is_some();
    }

    fn begin_editing(&mut self) {
        let field = self.state.editing_field();
        let switched = self.fields.current() != Some(field);
        let refocused = std::mem::take(&mut self.blurred);
        let tabbed = self.state.focus.as_mut().is_some_and(|f| std::mem::take(&mut f.tabbed));
        if switched || refocused {
            self.fields.leave();
        }
        let (text, selection) = self.state.editing();
        let recalled = (switched || refocused).then(|| self.fields.recall(field, text)).flatten().filter(|_| !tabbed);
        if let Some(r) = recalled {
            *selection = r.selection;
        }
        let clamped = selection.clamp(text.chars().count());
        *selection = clamped;
        self.state.text.field.begin(field, clamped);
        self.state.text.field.access = self.state.focus.as_ref().map_or_else(Access::default, |focus| focus.access);
        if let Some(r) = recalled.filter(|_| switched) {
            self.state.text.field.restore(&r);
        }
    }

    fn end_editing(&mut self) {
        if let Some(resolved) = self.state.text.field.end() {
            *self.state.editing().1 = resolved;
        }
        let field = self.state.editing_field();
        let state = &self.state;
        let (text, selection) = match state.focus.as_ref() {
            Some(focus) => (focus.text.as_str(), focus.selection),
            None => (state.input.as_str(), state.input_selection),
        };
        self.fields.track(field, text, selection, &state.text.field.layout);
    }

    fn commands(&mut self) {
        for command in std::mem::take(&mut self.state.net.commands) {
            match command {
                NetCommand::Connect { endpoint, protocol, credentials } => {
                    log::info!("connecting to {}", endpoint.url);
                    self.connection = Some(Connection {
                        heard: Instant::now(),
                        session: Session::new(protocol, credentials),
                        transport: Transport::connect(endpoint),
                    });
                    self.state.net.link = Link::Connecting;
                }
                NetCommand::Disconnect => {
                    self.connection = None;
                    self.state.net.link = Link::Offline;
                }
            }
        }
    }

    pub fn server_silence(&self) -> Option<Duration> {
        self.connection.as_ref().filter(|_| self.state.net.link == Link::Online).map(|conn| conn.heard.elapsed())
    }

    fn collect(&mut self) -> Vec<Pumped> {
        let Some(conn) = self.connection.as_mut() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        while let Ok(event) = conn.transport.events.try_recv() {
            conn.heard = Instant::now();
            let before = conn.session.state();
            let failure = match event {
                NetEvent::Opened => {
                    out.push(Pumped::Opened);
                    conn.session.open().err().map(|e| e.to_string())
                }
                NetEvent::Data(bytes) => conn.session.receive(&bytes, &mut self.rng).err().map(|e| e.to_string()),
                NetEvent::Closed(reason) => Some(reason),
            };
            let after = conn.session.state();
            if after != before {
                log::info!("handshake: {before:?} -> {after:?}");
            }
            while let Some(n) = conn.session.poll_notice() {
                out.push(Pumped::Notice(n));
            }
            while let Some(m) = conn.session.poll_incoming() {
                out.push(Pumped::Message(m));
            }
            if let Some(reason) = failure {
                out.push(Pumped::Closed(reason));
                break;
            }
        }
        out
    }

    fn pump_network(&mut self) {
        for item in self.collect() {
            match item {
                Pumped::Opened => {
                    self.state.loading.step(CONNECTING.into());
                    self.state.net.link = Link::Handshaking;
                    self.emit(Event::Connected);
                }
                Pumped::Notice(Notice::Authenticated { account_id, login_actions }) => {
                    self.state.loading.step(CONNECTING.into());
                    self.state.net.link = Link::Online;
                    self.state.net.account_id = account_id;
                    self.state.net.login_actions = login_actions;
                    self.emit(Event::Authenticated { account_id });
                }
                Pumped::Notice(Notice::MachineId(id)) => {
                    crate::modules::client_login::identity::remember_machine_id(self.state.settings.cache_dir.as_deref(), &id)
                }
                Pumped::Notice(Notice::Disconnected { reason }) => {
                    log::warn!("server disconnect reason {reason}: {}", proto::session::disconnect_reason(reason).unwrap_or_default());
                    self.emit(Event::ServerDisconnect { reason });
                }
                Pumped::Message(m) => {
                    if log::log_enabled!(log::Level::Trace) {
                        log::trace!("in {} {}", m.name, proto::crypto::hex_encode(&m.frame.body));
                    }
                    self.modules.packet(&mut self.state, m.name, &m.frame.body)
                }
                Pumped::Closed(reason) => {
                    log::warn!("disconnected: {reason}");
                    if self.state.net.link != Link::Online {
                        failed(Failure::Connection, &reason);
                    }
                    self.connection = None;
                    self.state.net.link = Link::Offline;
                    self.emit(Event::Disconnected { reason });
                    return;
                }
            }
        }
    }

    pub fn send_at_once(&mut self) {
        if self.connection.is_some() {
            self.flush_outbox();
        }
    }

    fn flush_outbox(&mut self) {
        let Some(conn) = self.connection.as_mut() else {
            self.modules.bus.outbox.drain(|_, _| {});
            return;
        };
        let session = &mut conn.session;
        self.modules.flush(&mut self.state, |name, frame| {
            if let Err(e) = session.send_frame(name, frame) {
                log::debug!("not sent: {e}");
            }
        });
        while let Some(bytes) = conn.session.poll_transmit() {
            conn.transport.send(bytes);
        }
    }

    pub fn frame(&mut self, renderer: &mut Renderer, size: (u32, u32), dt: f32) {
        self.tick(renderer, size, dt);
        self.draw(renderer, dt);
    }

    pub fn tick(&mut self, renderer: &mut Renderer, size: (u32, u32), dt: f32) {
        let zoom = self.state.options.display.scale.zoom(self.state.screen.native_zoom, size);
        self.state.screen.zoom = zoom;
        self.state.screen.window = size;
        self.state.assets.gpu_budget = self.state.options.display.image_bytes();
        if !self.state.ui.down {
            self.options_file.store(&self.state.options);
        }
        (self.state.screen.width, self.state.screen.height) = zoom.shrink(size);
        self.state.screen.white = renderer.white();
        self.state.text.white = renderer.white();
        let avatar_volume = if self.state.is_on(Switch::AvatarVolume) { AvatarVolume::On } else { AvatarVolume::Off };
        renderer.shape_avatars(avatar_volume);
        if std::mem::replace(&mut self.state.compositions.avatar_volume, avatar_volume) != avatar_volume {
            self.forget_drawings(renderer);
        }
        let start = Instant::now();
        self.commands();
        self.pump_network();
        self.state.stats.record(Phase::Network, start);
        let start = Instant::now();
        self.state.assets.pump(renderer);
        if self.refilling && !self.state.assets.is_refilling() {
            self.refilling = false;
            self.forget_drawings(renderer);
        }
        self.state.stats.record(Phase::Assets, start);
        let start = Instant::now();
        self.modules.update(&mut self.state, dt);
        self.commands();
        self.flush_outbox();
        self.state.stats.record(Phase::Update, start);
    }

    pub fn is_refilling(&self) -> bool {
        self.refilling
    }

    pub fn refill(&mut self, renderer: &mut Renderer) {
        self.refilling = true;
        self.state.assets.refill_all(renderer);
        self.state.capture.lose_device();
        self.forget_drawings(renderer);
    }

    fn forget_drawings(&mut self, renderer: &mut Renderer) {
        self.state.assets.forget_drawings();
        self.state.text.forget_drawings();
        self.state.compositions.forget_drawings(renderer);
    }

    pub fn draw(&mut self, renderer: &mut Renderer, dt: f32) {
        self.frame.clear();
        self.state.ui.time = self.modules.bus.time;
        self.state.ui.desktop = self.state.screen.size();
        self.state.text.words.spots.begin(&self.state.ui);
        self.state.ui.begin();
        self.begin_editing();
        self.blink_caret();
        let start = Instant::now();
        let wishes = Wishes {
            lighting: self.state.lighting(),
            strength: self.state.options.display.light_strength,
            air: &self.state.dressing.air,
            has_own_lamps: !self.state.dressing.lamps.is_empty(),
            is_slow: self.state.refuses_lights(),
        };
        let room = self.state.room.as_ref().map(|room| room.room_id);
        self.frame.painter.room_lights.start(&wishes, room, dt);
        self.modules.draw(&mut self.state, &mut self.frame);
        if let Some(view) = self.state.room.as_ref() {
            let screen = &self.state.screen;
            self.frame.painter.room_lights.look_from(projection(view, screen.center(), screen.room_factor()));
            self.frame.painter.room_lights.rise((view.room_id, view.revision()), view.floor_map());
            turn_on(&mut self.frame.painter.room_lights, &self.state, self.modules.bus.time);
        }
        self.end_editing();
        self.state.stats.record(Phase::Draw, start);
        let start = Instant::now();
        self.state.ui.end();
        self.state.ui.restack(&mut self.frame.overlay.quads, &mut self.stacking);
        self.list.clear();
        self.state.capture.collect(&self.frame.painter);
        let shown = (!self.state.capture.is_aimed()).then(|| self.state.screen.extent());
        self.frame.painter.finish(&mut self.list, self.state.screen.center(), self.state.screen.room_factor(), shown);
        self.frame.painter.take_hits(&mut self.state.hits);
        self.state.compositions.dress(&mut self.frame.overlay.quads);
        self.list.append(&mut self.frame.overlay);
        self.state.text.upload(renderer);
        self.state.text.patch(&mut self.list);
        self.state.compositions.bake(renderer, &mut self.list);
        self.state.capture.run(renderer, &self.list, &self.state.screen);
        self.state.stats.record(Phase::Compose, start);
        self.state.stats.rank_modules(self.modules.costs());
        renderer.time_passes(if self.state.is_on(Switch::Performance) { Timing::On } else { Timing::Off });
        let stats = &mut self.state.stats;
        stats.fps = stats.fps * 0.95 + (1.0 / dt.max(1e-4)) * 0.05;
        stats.frame_ms = stats.frame_ms * 0.95 + dt * 1000.0 * 0.05;
        stats.gpu_ms = renderer.gpu_ms();
        self.gpu_memory_clock -= dt;
        if self.gpu_memory_clock <= 0.0 {
            self.gpu_memory_clock = GPU_MEMORY_PERIOD;
            stats.gpu_memory = renderer.gpu_memory();
        }
        stats.quads = self.list.quads.len();
        stats.draw_calls = renderer.last_draw_calls();
        stats.atlas_bytes = renderer.atlas.used_bytes();
        stats.atlas_pages = renderer.atlas.page_count();
    }

    fn blink_caret(&mut self) {
        let now = self.modules.bus.time;
        let field = self.state.editing_field();
        let len = self.state.focus.as_ref().map_or(self.state.input.len(), |f| f.text.len());
        let key = (field, len, self.state.text.field.selection);
        if self.caret_key != key {
            self.caret_key = key;
            self.state.text.reset_caret(now);
        } else {
            self.state.text.blink(now);
        }
    }

    pub fn shutdown(&mut self) {
        self.modules.unload_all(&mut self.state);
        self.connection = None;
    }

    pub fn leave(&mut self) {
        self.shutdown();
        self.options_file.store(&self.state.options);
        platform::storage::settle();
        self.state.updates.leave(&self.state.options.updates);
    }
}
