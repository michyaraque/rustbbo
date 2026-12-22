mod instructions;
mod lobby;
mod quick_play;
mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::layout::Node;

use self::instructions::Instructions;
use self::lobby::LobbyPlayers;
use super::pictures::{set_picture, show, show_default_pictures};
use super::{Environment, LeaveNotice, Page, SnowWarEvent, TokenPack};
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::club::open_center;
use crate::windows::view_panel::{Layer, Panel, has, is_close};
use proto::messages::games::GameMode;

const VIEW: &str = "games_main";
const QUICK_PLAY: &str = "quick_play_container";
const LOBBY: &str = "snowwar_lobby_cont";
const LEADERBOARD_LINK: &str = "leaderboard_link";
const HIGH_SCORES: &str = "games.highscores.enabled";
const VIP_CLICKED: &str = "gameFramework.getVip.clicked.frontView";
const HIGHLIGHT: &str = "_hi";
const PACKS: [(&str, TokenPack); 3] =
    [("btn_more_games_10", TokenPack::Small), ("btn_more_games_100", TokenPack::Medium), ("btn_more_games_300", TokenPack::Large)];
const MODES: [(&str, GameMode); 3] =
    [("team_mode", GameMode::Teams), ("deathmatch_mode", GameMode::DeathMatch), ("cooperative_mode", GameMode::Cooperative)];

struct View {
    panel: Panel,
    instructions: Instructions,
    lobby: Option<LobbyPlayers>,
    hovered: Option<&'static str>,
}

#[derive(Default)]
pub struct MainWindowView {
    view: Option<View>,
}

impl ModuleDef<Client> for MainWindowView {
    const MANIFEST: Manifest = Manifest::new("game_snowwar_main_window")
        .views(views::VIEWS)
        .describe("Quick play window and lobby of the snowball fight game")
        .deps(&["game_snowwar"])
        .autoload(49)
        .layer(112);
}

fn centre_child(parent: &mut Node, name: &str) -> bool {
    let (width, height) = (parent.rect.w, parent.rect.h);
    if let Some(child) = parent.children.iter_mut().find(|child| &*child.name == name) {
        (child.rect.x, child.rect.y) = ((width - child.rect.w) / 2, (height - child.rect.h) / 2);
        return true;
    }
    parent.children.iter_mut().any(|child| centre_child(child, name))
}

impl View {
    fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?.centred();
        show_default_pictures(&mut panel.window.root);
        centre_child(&mut panel.window.root, LOBBY);
        let has_scores = ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(HIGH_SCORES));
        panel.show(LEADERBOARD_LINK, has_scores);
        Some(Self { panel, instructions: Instructions::default(), lobby: None, hovered: None })
    }

    fn refresh(&mut self, ctx: &mut Ctx) {
        let session = &ctx.state.snow_war;
        let (Some(window), Some(boot)) = (session.main_window, ctx.state.boot.as_ref()) else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        self.panel.window.visible = window.is_visible;
        let root = &mut self.panel.window.root;
        show(root, QUICK_PLAY, window.page == Page::Directory);
        show(root, LOBBY, window.page == Page::Lobby);
        match (window.page, &session.lobby) {
            (Page::Directory, _) => {
                self.lobby = None;
                quick_play::refresh(&mut self.panel.window, &session.directory, text);
            }
            (Page::Lobby, Some(lobby)) => {
                let template = &mut ctx.state.views;
                let player = template.root(lobby::PLAYER_VIEW, &boot.content.ui, &boot.gamedata.texts, &mut ctx.state.text, &[]);
                let players = self.lobby.get_or_insert_with(|| LobbyPlayers::new(root, player, lobby.maximum_players));
                players.refresh(root, lobby, text);
            }
            (Page::Lobby, None) => {}
        }
        self.panel.resettle();
    }

    fn hover_packs(&mut self, over: Option<&'static str>) {
        if self.hovered == over {
            return;
        }
        for (name, picture) in [(self.hovered, ""), (over, HIGHLIGHT)] {
            if let Some((name, node)) = name.and_then(|name| Some((name, self.panel.window.node_mut(name)?))) {
                set_picture(node, &format!("{name}{picture}"));
            }
        }
        self.hovered = over;
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        let (state, bus) = (&mut *ctx.state, &mut *ctx.bus);
        if is_close(path) {
            return state.snow_war.close_main_window(LeaveNotice::Send, bus);
        }
        if has(path, "cancel_link_region") {
            let center = Environment::of(state).center;
            return state.snow_war.cancel_lobby(center, bus);
        }
        if has(path, "play.button") {
            return state.snow_war.play(bus);
        }
        if let Some((_, mode)) = MODES.iter().find(|(name, _)| has(path, name)) {
            return state.snow_war.select_mode(*mode, bus);
        }
        if let Some((_, pack)) = PACKS.iter().find(|(name, _)| has(path, name)) {
            return state.snow_war.click_token_pack(*pack, bus);
        }
        if has(path, "games_vip_region") {
            state.snow_war.log(VIP_CLICKED, bus);
            return bus.emit(open_center());
        }
        if has(path, LEADERBOARD_LINK) {
            return super::leaderboard::open(ctx);
        }
        if self.instructions.click(&mut self.panel.window, path, ctx.bus.time) {
            self.instructions.localize(&mut self.panel, ctx.state);
        }
    }
}

impl MainWindowView {
    fn sync(&mut self, ctx: &mut Ctx) {
        if ctx.state.snow_war.main_window.is_none() {
            self.view = None;
            return;
        }
        if self.view.is_none() {
            self.view = View::open(ctx);
        }
        if let Some(view) = self.view.as_mut() {
            view.refresh(ctx);
        }
    }
}

impl Module<Client> for MainWindowView {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::SnowWar(SnowWarEvent::MainWindowChanged | SnowWarEvent::DirectoryChanged | SnowWarEvent::LobbyChanged) => {
                return self.sync(ctx);
            }
            Event::Disconnected { .. } => return self.view = None,
            _ => {}
        }
        let Some(view) = self.view.as_mut().filter(|view| view.panel.window.visible) else { return };
        if let Some(path) = view.panel.clicked(&ctx.state.ui, event) {
            return view.click(ctx, &path);
        }
        if let Event::Hover { x, y } = *event {
            let path = view.panel.window.hit(x as i32, y as i32).unwrap_or_default();
            view.hover_packs(PACKS.iter().map(|(name, _)| *name).find(|name| has(&path, name)));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(view) = self.view.as_mut().filter(|view| view.panel.window.visible) else { return };
        let now_ms = ctx.time() * 1000.0;
        view.instructions.animate(&mut view.panel.window, now_ms);
        view.panel.settle(ctx.state);
        quick_play::centre_play_text(&mut view.panel.window);
        let Some(lobby) = view.lobby.as_mut() else { return view.panel.draw(ctx, frame, &[]) };
        lobby.animate(&mut view.panel.window.root, now_ms);
        lobby.heads.update(ctx.state);
        view.panel.draw(ctx, frame, &lobby.heads.bitmaps());
    }
}
