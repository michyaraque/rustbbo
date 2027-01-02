mod acting;
mod answers;
mod assisting;
mod audience;
mod bubbles;
pub mod catalogue;
mod changes;
mod cover;
mod desk;
mod disk;
mod entrance;
mod fixtures;
mod friend_bar;
mod gates;
mod happenings;
#[cfg(test)]
mod hostile;
mod images;
mod interface;
mod kept;
mod labels;
pub mod manager;
mod opened;
mod orders;
mod overlay;
mod own_settings;
mod pages;
mod panels;

mod people;
mod places;
mod pointing;
mod reach;
mod records;
mod renewal;
mod roster;
mod routes;
mod running;
mod scenery;
pub(crate) mod shared;
mod sharing;
mod sight;
mod signals;
mod store;
mod strides;
mod talk;
mod telling;
mod theme;
mod translate;
mod usage;
mod variables;
mod window;
mod words;
mod workbench;

use std::borrow::Cow;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use framework::{Manifest, Module, ModuleDef};
use platform::clock::Instant;
use plugins::actions::{Argument, Place};
use plugins::events::{Event as Heard, EventKind};
use proto::messages::{GetCollectorScore, GetNftCollections};
use ui::window::WindowId;

use self::answers::Answers;
use self::audience::Audience;
use self::disk::Files;
use self::entrance::Entrance;
use self::fixtures::OpenMenu;
use self::happenings::{Happenings, RoomTurn};
use self::interface::{Interface, View};
use self::manager::handed::{self, Handed};
use self::manager::record::RecordPlaces;
use self::manager::shelf::{Shelf, Trust};
use self::manager::shop::Shop;
use self::manager::{Manager, Shown};
use self::overlay::Overlays;
use self::pages::OpenPages;

use self::pointing::Pointing;
use self::reach::Commands;
use self::records::Records;
use self::records::collectibles::Collectibles;
use self::routes::Routes;
use self::running::{Cause, Running};
use self::scenery::Scenery;
use self::theme::Themes;
use self::workbench::Workbench;
use crate::additions::adopt_pictures;
use crate::chat::dress::LineDress;
use crate::engine::browser;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame};
use crate::modules::game_walk;

const NAME: &str = "client_plugins";
pub const WINDOW: &str = window::FRAME;
const LOOK_AGAIN: f64 = 0.5;
const MOST_WISHES: usize = 64;
const SURPRISE: f64 = 0.6;

#[derive(Default)]
pub struct Plugins {
    folder: Option<PathBuf>,
    files: Files,
    was_focused: bool,
    running: Vec<Running>,
    interface: Interface,
    themes: Themes,
    overlays: Overlays,
    menu: OpenMenu,
    friend_menu: OpenMenu,
    friend_card: OpenMenu,
    pages: OpenPages,
    answers: Answers,
    written: String,
    happened: Vec<Heard>,
    untold: Vec<EventKind>,
    audience: Audience,
    looked: f64,
    shelf: Shelf,
    shop: Shop,
    manager: Manager,
    handed: Option<Handed>,
    frames: u32,
    measured: f64,
    pointing: Pointing,
    entrance: Entrance,
    happenings: Happenings,
    scenery: Scenery,
    routes: Routes,
    records: Rc<RefCell<Records>>,
    commands: Commands,
    visit: Option<(String, f64)>,
    shares: Vec<self::sharing::ShareAsk>,
    share_ids: u32,
    workbench: Workbench,
    pace: Pace,
    tip_owner: Option<WindowId>,
    are_variables_new: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Pace {
    #[default]
    Awake,
    Settling,
    Resting,
}

impl ModuleDef<Client> for Plugins {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(manager::views::VIEWS)
        .describe("Plugins: loads them, gives them what happens and shows their windows")
        .autoload(900)
        .guards()
        .layer(119);
}

impl Plugins {
    fn show_wanted(&mut self, ctx: &mut Ctx) {
        let is_ready = !self.running.is_empty() && ctx.state.room.as_ref().is_some_and(|room| room.is_ready());
        let Some(wanted) = ctx.state.settings.shown_view.take_if(|_| is_ready) else { return };
        let own = |(index, plugin): (usize, &Running)| -> Vec<(usize, usize, String)> {
            plugin.windows().map(|(action, name)| (index, action, name.to_owned())).collect()
        };
        let mut windows: Vec<_> = self.running.iter().enumerate().flat_map(own).collect();
        let is_opened_by_another = |&(index, action, _): &(usize, usize, String)| {
            self.running[index].action(action).is_some_and(|action| matches!(*action.places, [Place::Window { .. }]))
        };
        windows.sort_by_cached_key(is_opened_by_another);
        match windows.iter().find(|(.., name)| wanted.is_empty() || *name == wanted) {
            Some(&(index, action, _)) => self.open(ctx, index, action, Argument::Nothing),
            None if self.select_for_panel(ctx, &wanted) => {}
            None => {
                let known: Vec<&str> = windows.iter().map(|(.., name)| name.as_str()).chain(self.panels().map(|(name, _)| name)).collect();
                let known = if known.is_empty() { "none".to_owned() } else { known.join(", ") };
                self.workbench.refuse(&format!("no window is called \"{wanted}\". The windows are {known}"));
            }
        }
    }

    fn show_wanted_tab(&mut self, ctx: &mut Ctx) {
        let settings = &mut ctx.state.settings;
        if settings.shown_tabs.is_empty() || settings.shown_view.is_some() {
            return;
        }
        let Some(window) = self.interface.windows.len().checked_sub(1) else { return };
        let Some(wanted) = settings.shown_tabs.pop_front() else { return };
        match self.tab_of(ctx, window, &wanted) {
            Ok(touch) => self.touch(ctx, View::Window(window), Some(touch)),
            Err(known) => {
                let known = if known.is_empty() { "none".to_owned() } else { known.join(", ") };
                self.workbench.refuse(&format!("no tab is called \"{wanted}\". The tabs are {known}"));
            }
        }
    }

    fn follow_room(&mut self, ctx: &mut Ctx, now: f64) {
        let mut told = Vec::new();
        if self.happenings.follow_room(ctx.state, now, &mut told) == RoomTurn::Other {
            for plugin in &mut self.running {
                plugin.leave_room();
            }
            self.scenery.leave_room();
        }
        self.happenings.watch(ctx.state, &mut told, &self.audience);
        for event in told {
            self.tell(ctx, event);
        }
        let start = Instant::now();
        self.scenery.refresh(ctx, &self.running);
        let heaviest = self.running.iter_mut().filter(|plugin| plugin.is_well()).max_by_key(|plugin| plugin.decor().weight());
        if let Some(plugin) = heaviest.filter(|plugin| plugin.decor().weight() > 0) {
            plugin.count(start.elapsed());
        }
    }

    fn is_idle(&self) -> bool {
        self.running.is_empty() && !self.manager.is_open() && self.interface.is_idle() && self.workbench.is_idle()
    }

    fn settle_pace(&mut self) {
        self.pace = match self.pace {
            _ if !self.is_idle() => Pace::Awake,
            Pace::Awake => {
                self.interface.outdate();
                Pace::Settling
            }
            Pace::Settling | Pace::Resting => Pace::Resting,
        };
    }

    fn catch_up(&mut self, ctx: &Ctx) {
        self.happenings.follow_room(ctx.state, ctx.time(), &mut Vec::new());
        self.pages.follow(&ctx.state.ui.roll);
        (self.frames, self.measured) = (0, ctx.time());
    }

    fn ask_collections(&mut self, ctx: &mut Ctx) {
        let Some(wallet) = self.records.borrow_mut().collectibles.as_mut().and_then(Collectibles::next_wallet) else { return };
        if !wallet.is_empty() {
            ctx.post(&GetCollectorScore(wallet.clone()));
        }
        ctx.post(&GetNftCollections(wallet));
    }
}

impl Module<Client> for Plugins {
    fn load(&mut self, ctx: &mut Ctx) {
        adopt_pictures(&mut ctx.state.assets);
        let settings = &ctx.state.settings;
        self.folder.clone_from(&settings.plugins_dir);
        let trust = if settings.writes_plugins { Trust::Given } else { Trust::OfThePlayer };
        self.shelf = Shelf::load(&RecordPlaces::of(settings), trust);
        self.shop = Shop::open(&settings.variables);
        let trust = self.shelf.trust();
        self.files = self.folder.clone().map(|folder| Files::open(folder, trust)).unwrap_or_default();
        self.shelf.store(self.files.disk());
        self.workbench.start(ctx);
        self.follow_developer(ctx);
    }

    fn unload(&mut self, ctx: &mut Ctx) {
        self.leave_windows(ctx);
        for plugin in &mut self.running {
            plugin.save(ctx);
        }
        for plugin in std::mem::take(&mut self.running) {
            self.close_all(ctx, &plugin.about().id);
        }
        self.settle_variables(ctx);
        ctx.state.dressing = Default::default();
        ctx.state.additions.plugins_title = None;
        self.listen(ctx);
        self.let_go();
        self.shelf.store(self.files.disk());
        self.files.finish();
    }

    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        ctx.state.chat_dress.line = LineDress::default();
        ctx.state.additions.plugins_title = Some(manager::title(ctx.state));
        let now = ctx.time();
        if ctx.state.boot.is_none() {
            return;
        }
        if let Some(file) = ctx.state.settings.handed_plugin.take() {
            self.files.take(file, manager::language(ctx.state).tag());
        }
        self.look_at_folder(ctx, now);
        self.follow_files(ctx);
        if !(ctx.state.settings.demo && self.shop.is_official()) {
            self.shop.look_daily(&mut self.shelf.records);
        }
        self.follow_shop(ctx);
        self.tell_variables(ctx);
        self.settle_pace();
        self.show_assistant(ctx);
        if self.pace == Pace::Resting {
            return;
        }
        self.measure(ctx, now);
        self.manager.update(ctx, Shown { shelf: &self.shelf, shop: &self.shop, running: &self.running });
        self.tell_happened(ctx);
        self.show_texts(ctx);
        self.follow_writing(ctx);
        self.answer_variables(ctx);
        self.answer_boxes(ctx);
        self.ask_collections(ctx);
        for index in 0..self.running.len() {
            let wishes = self.running[index].errands(ctx, now);
            if !wishes.is_empty() {
                self.grant(ctx, index, wishes);
            }
            for action in self.running[index].due(now) {
                self.act_by(ctx, index, action, Argument::Nothing, Cause::Clock);
            }
        }
        self.advance_shared(ctx, now);
        self.follow_room(ctx, now);
        self.share_time(ctx);
        self.close_next_page(ctx);
        self.show_wanted(ctx);
        self.show_wanted_tab(ctx);
        let is_time = self.update_interface(ctx, now);
        self.workbench.update(ctx, &self.running, is_time);
        for plugin in &mut self.running {
            plugin.save_later(ctx, now);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Confirmed(ConfirmAction::VisitPage) => {
                if let Some((address, _)) = self.visit.take().filter(|(_, ready)| ctx.time() >= *ready) {
                    browser::open(&address);
                }
            }
            Event::StopAssistant(id) => self.stop_assistant(id),
            Event::FileDropped(path) if handed::is_plugin(path) => self.files.take(path.clone(), manager::language(ctx.state).tag()),
            Event::Dismissed(ConfirmAction::VisitPage) | Event::ConfirmWithdrawn(ConfirmAction::VisitPage) => self.visit = None,
            Event::Confirmed(ConfirmAction::ShareTools(id)) => self.answer_share(ctx, *id, true),
            Event::Dismissed(ConfirmAction::ShareTools(id)) | Event::ConfirmWithdrawn(ConfirmAction::ShareTools(id)) => self.answer_share(ctx, *id, false),
            _ => {}
        }
        self.follow_interface(ctx, event);
        self.keep_searching(ctx);
        self.workbench.event(ctx, &self.running, event);
        self.follow_manager(ctx, event);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.pace == Pace::Resting && self.is_idle() {
            return;
        }
        self.draw_interface(ctx, frame);
        self.workbench.draw(ctx, frame);
        self.draw_tip(ctx, frame);
        self.draw_manager(ctx, frame);
    }

    fn admits_event(&mut self, ctx: &mut Ctx, event: &mut Event) -> bool {
        self.admit_event(ctx, event)
    }

    fn admits_packet(&mut self, ctx: &mut Ctx, name: &str, body: &mut Cow<[u8]>) -> bool {
        self.admit_packet(ctx, name, body)
    }

    fn admits_message(&mut self, ctx: &mut Ctx, name: &'static str, body: &mut Cow<[u8]>) -> bool {
        let is_admitted = self.admit_message(ctx, name, body);
        if name == game_walk::MESSAGE {
            game_walk::keep_ways_of(ctx.state, is_admitted.then_some(&**body));
        }
        is_admitted
    }
}
