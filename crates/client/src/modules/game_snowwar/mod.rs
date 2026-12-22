pub mod arena;
mod bundle;
pub mod chat_input;
mod countdown;
mod directory;
pub mod ending;
mod event;
pub mod hud;
pub mod leaderboard;
mod lobby;
pub mod main_window;
mod packets;
mod pictures;
mod playing;
mod results;
mod scores;
mod session;
mod slots;
#[cfg(test)]
mod tests;
pub mod tokens;

pub use directory::{Directory, TokenPack};
pub use event::{ArenaChat, ArenaChatKind, SnowWarEvent};
pub use lobby::{ArenaName, Loading, Lobby, LobbyNotice};
pub use playing::{Match, SnowballButton};
pub use results::{ResultPlayer, Results, ResultsState};
pub use scores::{Board, ScoreTable, Scores, Sizes};
pub use session::{ArenaField, GameCenter, LeaveNotice, MainWindow, Page, Phase, SnowWar};

use framework::{Bus, Manifest, Module, ModuleDef};
use proto::messages::Outgoing;
use proto::wire::Reader;
use snowwar::GhostMode;

use crate::host::{Alert, AlertKind, Client, Ctx, Event, State, ToolbarIcon};
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::session::notification::HelpRequest;
use crate::session::welcome::{Anchor, Side, Target, WelcomePrompt};

const GAME_CENTER: &str = "game.center.enabled";
const GAME_CENTER_FOR_STAFF: &str = "game.center.enabled.forStaff";
const GHOST: &str = "snowwar.ghost.enabled";
const GHOST_IMMEDIATE: &str = "snowwar.ghost.immediate.enabled";
const NEW_IDENTITY: &str = "new.identity";
const WING: &str = "new.user.wing";
const GAME_WING: &str = "game";
const ALERT_TITLE: &str = "SnowWar Alert";
const PROMOTION: WelcomePrompt =
    WelcomePrompt { anchor: Anchor::Icon(ToolbarIcon::Games), text: "snowwar.promotion", side: Side::Left, target: Some(Target::Games) };

const DOMAIN: &str = "game_snowwar";
const ROOM_IN_GAME: [&str; 3] = ["game_room", "game_furni", "game_avatar"];
const SHELL_IN_GAME: [&str; 6] = ["client_alert", "client_disconnect", "client_exit", "client_loading", "client_stats", "game_chat"];

#[derive(Default)]
pub struct SnowWarGame {
    bundle: bundle::Loader,
}

pub fn is_touched_in_game(module: &str) -> bool {
    module.starts_with(DOMAIN) || SHELL_IN_GAME.contains(&module)
}

pub fn is_shown_in_game(module: &str) -> bool {
    is_touched_in_game(module) || ROOM_IN_GAME.contains(&module)
}

impl ModuleDef<Client> for SnowWarGame {
    const MANIFEST: Manifest =
        Manifest::new("game_snowwar").describe("Lobby and matches of the snowball fight game").autoload(48).packets(packets::PACKETS);
}

#[derive(Debug, Clone, Copy)]
pub struct Environment {
    pub own_user: i32,
    pub center: GameCenter,
    pub ghost: GhostMode,
}

impl Environment {
    pub fn of(state: &State) -> Self {
        let flag = |key: &str| state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(key));
        let is_staff = || state.me.as_ref().is_some_and(|me| me.is_employee());
        let has_center = flag(GAME_CENTER) || (flag(GAME_CENTER_FOR_STAFF) && is_staff());
        Self {
            own_user: state.me.as_ref().map_or(0, |me| me.id),
            center: if has_center { GameCenter::Enabled } else { GameCenter::Disabled },
            ghost: match (flag(GHOST), flag(GHOST_IMMEDIATE)) {
                (false, _) => GhostMode::Disabled,
                (true, false) => GhostMode::OnSchedule,
                (true, true) => GhostMode::Immediate,
            },
        }
    }
}

fn post<M: Outgoing>(bus: &mut Bus<Client>, message: &M) {
    bus.outbox.send(M::NAME, |w| message.write(w));
}

fn emit(bus: &mut Bus<Client>, event: SnowWarEvent) {
    bus.emit(Event::SnowWar(event));
}

fn play(bus: &mut Bus<Client>, cue: Cue) {
    bus.emit(Event::Sound(SoundRequest::Play(cue)));
}

fn alert(ctx: &mut Ctx, key: &str) {
    let text = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key));
    let summary = text.unwrap_or_else(|| key.to_owned());
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: ALERT_TITLE.to_owned(), summary }));
}

fn promote(ctx: &mut Ctx) {
    if !ctx.state.snow_war.takes_promotion() {
        return;
    }
    let variable = |key: &str| ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(key));
    let is_new = variable(NEW_IDENTITY).and_then(|value| value.parse::<i32>().ok()).is_some_and(|value| value > 0);
    if !is_new || variable(WING).as_deref() == Some(GAME_WING) {
        ctx.emit(Event::Help(HelpRequest::Welcome(PROMOTION)));
    }
}

impl Module<Client> for SnowWarGame {
    fn unload(&mut self, ctx: &mut Ctx) {
        ctx.state.snow_war = SnowWar::default();
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if !ctx.state.snow_war.is_idle() {
            self.bundle.advance(ctx.state);
            ctx.state.snow_war.update(dt, ctx.bus);
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, msg: &mut Reader) {
        if let Err(error) = packets::receive(ctx, name, msg) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Toolbar(ToolbarIcon::Games) => ctx.state.snow_war.open_from_toolbar(ctx.bus),
            Event::Disconnected { .. } => ctx.state.snow_war = SnowWar::default(),
            _ => {}
        }
    }
}
