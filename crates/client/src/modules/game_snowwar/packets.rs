use proto::messages::games::{
    AccountGameStatus, EnterArena, EnterArenaError, FullGameStatus, GameChatFromPlayer, GameDirectoryStatus, GameEnding, GameLobby,
    GameStatus, GroupScoreList, JoinGameError, ScoreList, StageStarting, StageStillLoading, UserJoinedGame, WeeklyGroupScoreList,
    WeeklyScoreList, parse_game_token_offers,
};
use proto::wire::{Reader, WireResult};

use super::event::SnowWarEvent;
use super::scores::Board;
use super::{Environment, alert, emit};
use crate::host::{Ctx, Event};

pub const PACKETS: &[&str] = &[
    "ScrSendUserInfo",
    "RoomEntryInfo",
    "SnowWarGameTokens",
    "Game2GameDirectoryStatus",
    "Game2AccountGameStatus",
    "Game2GameCreated",
    "Game2GameLongData",
    "Game2GameStarted",
    "Game2GameCancelled",
    "Game2GameNotFound",
    "Game2InArenaQueue",
    "Game2UserJoinedGame",
    "Game2UserLeftGame",
    "Game2StartCounter",
    "Game2StopCounter",
    "Game2JoiningGameFailed",
    "Game2StartingGameFailed",
    "Game2UserBlocked",
    "Game2EnterArena",
    "Game2EnterArenaFailed",
    "Game2ArenaEntered",
    "Game2StageLoad",
    "Game2StageStillLoading",
    "Game2StageStarting",
    "Game2StageRunning",
    "Game2StageEnding",
    "Game2GameEnding",
    "Game2PlayerExitedGameArena",
    "Game2GameRejoin",
    "Game2PlayerRematches",
    "Game2GameChatFromPlayer",
    "Game2FullGameStatus",
    "Game2GameStatus",
    "Game2FriendsLeaderboard",
    "Game2TotalLeaderboard",
    "Game2TotalGroupLeaderboard",
    "Game2WeeklyFriendsLeaderboard",
    "Game2WeeklyLeaderboard",
    "Game2WeeklyGroupLeaderboard",
];

const GENERIC_ERROR: &str = "snowwar.error.generic";

pub fn receive(ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
    let (session, bus) = (&mut ctx.state.snow_war, &mut *ctx.bus);
    match name {
        "ScrSendUserInfo" => {
            let center = Environment::of(ctx.state).center;
            ctx.state.snow_war.subscription_changed(center, ctx.bus);
        }
        "RoomEntryInfo" => super::promote(ctx),
        "SnowWarGameTokens" => session.directory.token_offers = parse_game_token_offers(r)?,
        "Game2GameDirectoryStatus" => session.receive_directory(&GameDirectoryStatus::parse(r)?, bus),
        "Game2AccountGameStatus" => session.receive_account(&AccountGameStatus::parse(r)?, bus),
        "Game2GameCreated" | "Game2GameLongData" => session.create_lobby(GameLobby::parse(r)?, bus),
        "Game2GameStarted" => session.start_game(GameLobby::parse(r)?, bus),
        "Game2GameCancelled" => session.cancel_game(bus),
        "Game2InArenaQueue" => session.queue_at(r.int()?),
        "Game2UserJoinedGame" => session.user_joined(UserJoinedGame::parse(r)?.player, bus),
        "Game2UserLeftGame" => session.user_left(r.int()?, bus),
        "Game2StartCounter" => session.start_countdown(r.int()?, bus),
        "Game2StopCounter" => session.stop_countdown(bus),
        "Game2JoiningGameFailed" => {
            let key = match JoinGameError::parse(r)? {
                JoinGameError::ActiveInstance => "snowwar.error.has_active_instance",
                JoinGameError::NoFreeGamesLeft => "snowwar.error.no_free_games_left",
                JoinGameError::DuplicateMachine => "snowwar.error.duplicate_machineid",
                JoinGameError::Other(_) => GENERIC_ERROR,
            };
            alert(ctx, key);
        }
        "Game2StartingGameFailed" => alert(ctx, GENERIC_ERROR),
        "Game2UserBlocked" => session.block_player(r.int()?, bus),
        "Game2EnterArena" => {
            let entered = EnterArena::parse(r)?;
            let Environment { own_user, ghost, .. } = Environment::of(ctx.state);
            if ctx.state.room.take().is_some() {
                ctx.emit(Event::RoomLeft);
            }
            ctx.state.snow_war.enter_arena(entered, own_user, ghost, ctx.bus);
        }
        "Game2EnterArenaFailed" => {
            let key = match EnterArenaError::parse(r)? {
                EnterArenaError::AlreadyStarted => "snowwar.error.game_already_started",
                EnterArenaError::Other(_) => GENERIC_ERROR,
            };
            alert(ctx, key);
        }
        "Game2StageLoad" => session.load_stage(bus),
        "Game2StageStillLoading" => session.update_loading(&StageStillLoading::parse(r)?, bus),
        "Game2StageStarting" => session.start_stage(StageStarting::parse(r)?, bus),
        "Game2StageRunning" => session.run_stage(r.int()?, bus),
        "Game2StageEnding" => session.end_stage(r.int()?, bus),
        "Game2GameEnding" => session.end_game(GameEnding::parse(r)?, bus),
        "Game2GameRejoin" => session.rejoin(r.int()?, bus),
        "Game2PlayerRematches" => session.player_rematches(r.int()?, bus),
        "Game2GameChatFromPlayer" => session.receive_chat(GameChatFromPlayer::parse(r)?, bus),
        "Game2FullGameStatus" => session.receive_full_status(FullGameStatus::parse(r)?),
        "Game2GameStatus" => session.receive_status(GameStatus::parse(r)?),
        _ => receive_scores(ctx, name, r)?,
    }
    Ok(())
}

fn receive_scores(ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
    let Some(scores) = &mut ctx.state.snow_war.scores else { return Ok(()) };
    match name {
        "Game2FriendsLeaderboard" => scores.receive(Board::Friends, None, ScoreList::parse(r)?),
        "Game2TotalLeaderboard" => scores.receive(Board::Everyone, None, ScoreList::parse(r)?),
        "Game2TotalGroupLeaderboard" => scores.receive_groups(Board::Groups, None, GroupScoreList::parse(r)?),
        "Game2WeeklyFriendsLeaderboard" => {
            let weekly = WeeklyScoreList::parse(r)?;
            scores.receive(Board::WeeklyFriends, Some(weekly.week), weekly.scores);
        }
        "Game2WeeklyLeaderboard" => {
            let weekly = WeeklyScoreList::parse(r)?;
            scores.receive(Board::WeeklyEveryone, Some(weekly.week), weekly.scores);
        }
        "Game2WeeklyGroupLeaderboard" => {
            let weekly = WeeklyGroupScoreList::parse(r)?;
            scores.receive_groups(Board::WeeklyGroups, Some(weekly.week), weekly.groups);
        }
        _ => return Ok(()),
    }
    emit(ctx.bus, SnowWarEvent::ScoresChanged);
    Ok(())
}
