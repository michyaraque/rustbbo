mod art;
mod backdrop;
mod clouds;
mod editor;
mod figures;
mod green;
mod ink;
mod look;
mod name;
mod pad;
mod portraits;
mod rooms;

use std::hash::{BuildHasher, Hasher, RandomState};

use crossbeam_channel::Receiver;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ChangeUserName, CheckUserName, InitialRoomSelected, LoginActions, NameCheck, NameResult, SelectInitialRoom, UpdateFigureData,
};
use proto::wire::{Reader, WireResult};
use render::DrawList;
use ui::desktop::Pointer;
use ui::skin::Rect;

use self::art::{LOGO, Loaded, TILE};
use self::editor::{Editor, HALO_AT};
use self::ink::WHITE;
use self::look::{Gender, Thumb};
use self::name::{Appearance, FIELD_HEIGHT, FIELD_WIDTH, NameDialog};
use self::pad::Pad;
use self::rooms::Rooms;
use crate::engine::assets::{AssetStore, Decoded};
use crate::engine::text::{Style, TextCache};
use crate::host::{Client, Ctx, Event, Focus, Frame, State};

const NAME: &str = "game_nux_onboarding";
const FIELD: &str = "name";
const CHECK_RESULT: &str = "CheckUserNameResult";
const CHANGE_RESULT: &str = "ChangeUserNameResult";
const HALO_KEY: &str = "onboarding_halo";
const LOGO_AT: (f32, f32) = (40.0, 40.0);
const TITLE_STYLE: Style = ink::heading(40, WHITE);
const TITLE_AT: (f32, f32) = (185.0, 45.0);
const TITLE_WIDTH: f32 = 650.0;
const MAIN_TOP: f32 = 95.0;
const MAIN_PADDING: f32 = 20.0;
const NAME_AT: (f32, f32) = (-200.0, 45.0);
const ROOMS_TOP: f32 = 95.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Field,
    Gender(Gender),
    Dice,
    Thumb(Thumb),
    Color(usize),
    Save,
    Room(usize),
    Select,
}

fn random() -> f64 {
    let bits = RandomState::new().build_hasher().finish();
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

enum Stage {
    Name { editor: Box<Editor>, dialog: Box<NameDialog>, name_area: f32 },
    Rooms,
}

struct Screen {
    art: Loaded,
    stage: Stage,
    title: String,
    rooms: Option<Rooms>,
    main_x: f32,
    size: (u32, u32),
    halo_at: Option<(u32, u32)>,
    pad: Pad<Target>,
    ready: bool,
    saving: bool,
}

#[derive(Default)]
pub struct Onboarding {
    loading: Option<Receiver<Result<Loaded, String>>>,
    screen: Option<Screen>,
}

impl ModuleDef<Client> for Onboarding {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .describe("First steps of a new user over the hotel view: looks, name and first room")
        .deps(&["game_nux"])
        .autoload(43)
        .packets(&["CheckUserNameResult", "ChangeUserNameResult", "SelectInitialRoom"])
        .layer(190);
}

fn rooms_title(state: &State) -> String {
    ink::text(state, "onboarding.choose.your.room", "Choose your room")
}

impl Screen {
    fn open(state: &mut State, art: Loaded, actions: LoginActions) -> Option<Self> {
        let (stage, title) = if actions.change_name {
            let editor = Box::new(Editor::new(state)?);
            let dialog = Box::new(NameDialog::new(state));
            (Stage::Name { editor, dialog, name_area: 0.0 }, ink::text(state, "onboarding.choose.your.style", "My looks"))
        } else {
            (Stage::Rooms, rooms_title(state))
        };
        let rooms = actions.select_room.then(|| Rooms::new(state));
        Some(Self { art, stage, title, rooms, main_x: 0.0, size: (0, 0), halo_at: None, pad: Pad::default(), ready: false, saving: false })
    }

    fn arrange(&mut self, cache: &mut TextCache, assets: &AssetStore, size: (u32, u32)) {
        self.size = size;
        let width = match &mut self.stage {
            Stage::Name { editor, name_area, .. } => {
                *name_area = editor.name_area(cache, assets);
                editor.width(cache, assets)
            }
            Stage::Rooms => self.rooms.as_ref().map_or(0.0, |rooms| rooms.width(assets, cache)),
        };
        self.main_x = ((size.0 as f32 - width - MAIN_PADDING) / 2.0).trunc().max(0.0);
    }

    fn show_rooms(&mut self, state: &mut State) {
        self.stage = Stage::Rooms;
        self.title = rooms_title(state);
        self.arrange(&mut state.text, &state.assets, (state.screen.width, state.screen.height));
    }

    fn bake_halo(&mut self, assets: &mut AssetStore) {
        let at = ((self.main_x + HALO_AT.0) as u32, (MAIN_TOP + HALO_AT.1) as u32);
        if self.halo_at.replace(at) != Some(at) {
            assets.release(HALO_KEY);
            assets.adopt(HALO_KEY, Decoded::Image(backdrop::overlaid(&self.art.halo, &self.art.tile, at)));
        }
    }

    fn request(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref() else { return };
        let ready = self.art.request(&mut state.assets, &boot.content.ui);
        let arrived = self.rooms.as_mut().filter(|_| self.ready).is_some_and(|rooms| rooms.request(&mut state.assets));
        if ready && (arrived || !self.ready || self.size != (state.screen.width, state.screen.height)) {
            self.arrange(&mut state.text, &state.assets, (state.screen.width, state.screen.height));
        }
        self.ready |= ready;
    }

    fn draw(&mut self, out: &mut DrawList, state: &mut State, look: Appearance) {
        self.pad.clear();
        let size = (state.screen.width as f32, state.screen.height as f32);
        backdrop::draw(out, look.white, TILE.texture(&state.assets), size);
        ink::picture(out, LOGO.texture(&state.assets), LOGO_AT, u8::MAX);
        ink::wrapped(&mut state.text, out, TITLE_STYLE, &self.title, TITLE_AT, TITLE_WIDTH);
        if matches!(self.stage, Stage::Name { .. }) {
            self.bake_halo(&mut state.assets);
        }
        let (x, y) = (self.main_x, MAIN_TOP);
        match &mut self.stage {
            Stage::Name { editor, dialog, name_area } => {
                editor.refresh(state);
                ink::picture(out, state.assets.peek_image(HALO_KEY), (x + HALO_AT.0, y + HALO_AT.1), u8::MAX);
                editor.draw(out, &mut state.text, &state.assets, (x, y), &mut self.pad);
                let at = (x + *name_area + NAME_AT.0, y + NAME_AT.1);
                dialog.draw(out, &mut state.text, &state.assets, at, look);
                self.pad.place(Rect::new(at.0 as i32, at.1 as i32, FIELD_WIDTH as i32, FIELD_HEIGHT as i32), Target::Field, Pointer::Text);
            }
            Stage::Rooms => {
                if let Some(rooms) = &self.rooms {
                    rooms.draw(out, &mut state.text, &state.assets, (x, y + ROOMS_TOP), &mut self.pad);
                }
            }
        }
    }
}

fn typed(state: &State) -> Option<&Focus> {
    state.focus.as_ref().filter(|focus| focus.is(NAME, FIELD))
}

impl Onboarding {
    fn begin(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.as_ref().filter(|_| !ctx.state.net.login_actions.is_empty()) else { return };
        let assets = ctx.state.settings.client_assets.clone();
        self.loading = Some(art::load(ctx.state.assets.http.clone(), assets, &boot.content.ui));
    }

    fn receive_art(&mut self, ctx: &mut Ctx) {
        let Some(loaded) = self.loading.as_ref().and_then(|loading| loading.try_recv().ok()) else { return };
        self.loading = None;
        let actions = ctx.state.net.login_actions;
        self.screen = match loaded {
            Ok(art) => Screen::open(ctx.state, art, actions),
            Err(e) => {
                log::error!("onboarding: {e}");
                None
            }
        };
        if self.screen.is_none() {
            self.finish(ctx);
        }
    }

    fn finish(&mut self, ctx: &mut Ctx) {
        self.screen = None;
        ctx.state.assets.release(HALO_KEY);
        if typed(ctx.state).is_some() {
            ctx.state.focus = None;
        }
        ctx.state.net.login_actions = LoginActions::default();
        ctx.emit(Event::OnboardingFinished);
    }

    fn proceed(&mut self, ctx: &mut Ctx) {
        let Some(screen) = self.screen.as_mut() else { return };
        if screen.rooms.is_none() {
            return self.finish(ctx);
        }
        if typed(ctx.state).is_some() {
            ctx.state.focus = None;
        }
        screen.show_rooms(ctx.state);
    }

    fn save(&mut self, ctx: &mut Ctx) {
        let Some(screen) = self.screen.as_mut().filter(|screen| !screen.saving) else { return };
        let Stage::Name { editor, dialog, .. } = &mut screen.stage else { return };
        let Some(name) = dialog.chosen().map(str::to_owned) else {
            dialog.judged(name::complain(ctx.state, NameResult::TooShort));
            editor.save_visible = !dialog.tips;
            return;
        };
        let look = editor.look();
        ctx.post(&UpdateFigureData { figure: look.figure_text(), gender: look.gender.code().to_owned() });
        ctx.post(&ChangeUserName(name));
        screen.saving = true;
    }

    fn click(&mut self, ctx: &mut Ctx, target: Target) {
        let Some(screen) = self.screen.as_mut() else { return };
        match (target, &mut screen.stage) {
            (Target::Save, _) => self.save(ctx),
            (Target::Field, Stage::Name { dialog, .. }) => {
                dialog.focus();
                if typed(ctx.state).is_none() {
                    ctx.state.focus = Some(Focus::new(NAME, FIELD, dialog.text()));
                }
            }
            (Target::Gender(gender), Stage::Name { editor, .. }) => editor.choose(ctx.state, gender),
            (Target::Dice, Stage::Name { editor, .. }) => editor.randomize(ctx.state),
            (Target::Thumb(thumb), Stage::Name { editor, .. }) => editor.pick(ctx.state, thumb),
            (Target::Color(index), Stage::Name { editor, .. }) => editor.paint(ctx.state, index),
            (Target::Room(index), Stage::Rooms) => {
                if let Some(rooms) = screen.rooms.as_mut() {
                    rooms.choose(index);
                }
            }
            (Target::Select, Stage::Rooms) => {
                if let Some(kind) = screen.rooms.as_ref().and_then(Rooms::chosen) {
                    ctx.post(&SelectInitialRoom(kind.to_owned()));
                }
            }
            _ => {}
        }
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        let Some(screen) = self.screen.as_mut() else { return Ok(()) };
        match name {
            CHECK_RESULT => {
                let check = NameCheck::parse(r)?;
                if let Stage::Name { editor, dialog, .. } = &mut screen.stage
                    && dialog.checked(&check.name, name::complain(ctx.state, check.result))
                {
                    editor.save_visible = !dialog.tips;
                }
            }
            CHANGE_RESULT => {
                let check = NameCheck::parse(r)?;
                screen.saving = false;
                let Some(complaint) = name::complain(ctx.state, check.result) else {
                    self.proceed(ctx);
                    return Ok(());
                };
                if let Stage::Name { editor, dialog, .. } = &mut screen.stage {
                    dialog.judged(Some(complaint));
                    editor.save_visible = !dialog.tips;
                }
            }
            _ if screen.rooms.is_some() => {
                let selected = InitialRoomSelected::parse(r)?;
                if selected.room_id > 0 {
                    ctx.send("UpdateHomeRoom", |w| {
                        w.int(selected.room_id);
                    });
                }
                self.finish(ctx);
            }
            _ => {}
        }
        Ok(())
    }
}

impl Module<Client> for Onboarding {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event {
            return self.begin(ctx);
        }
        let Some(screen) = self.screen.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => screen.pad.hover((x as i32, y as i32)),
            Event::Press { x, y } if !ctx.state.ui.window_on_top(x as i32, y as i32) => screen.pad.press((x as i32, y as i32)),
            Event::Release { x, y } => {
                if let Some(target) = screen.pad.release((x as i32, y as i32)) {
                    self.click(ctx, target);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.receive_art(ctx);
        let Some(screen) = self.screen.as_mut() else { return };
        let was_ready = screen.ready;
        screen.request(ctx.state);
        if screen.ready && !was_ready {
            ctx.emit(Event::HotelViewReady);
        }
        let Stage::Name { editor, dialog, .. } = &mut screen.stage else { return };
        editor.advance(f64::from(dt));
        if let Some(focus) = typed(ctx.state) {
            dialog.typed(&focus.text);
        }
        if let Some(name) = dialog.advance(dt) {
            ctx.post(&CheckUserName(name.to_owned()));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        let Some(screen) = self.screen.as_mut().filter(|screen| screen.ready) else { return };
        let look = Appearance { white: ctx.state.screen.white, focused: typed(ctx.state).is_some(), now };
        screen.draw(&mut frame.overlay, ctx.state, look);
        let ui = &mut ctx.state.ui;
        ui.claim_rect(Rect::new(0, 0, ctx.state.screen.width as i32, ctx.state.screen.height as i32), Pointer::Arrow);
        for (area, pointer) in screen.pad.claims() {
            ui.claim_rect(area, pointer);
        }
    }
}
