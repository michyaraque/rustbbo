use proto::messages::games::GameTokenOffer;
use snowwar::Desync;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaChat {
    pub user_id: i32,
    pub message: String,
    pub name: String,
    pub figure: String,
    pub gender: String,
    pub team: i32,
    pub offset_x: i32,
    pub color: u32,
    pub kind: ArenaChatKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaChatKind {
    Message,
    Notification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnowWarEvent {
    MainWindowChanged,
    DirectoryChanged,
    LobbyChanged,
    LoadingOpened,
    LoadingChanged,
    LoadingClosed,
    ArenaEntered,
    StageLoad,
    StageStarting { countdown: i32 },
    StageRunning { seconds: i32 },
    StageEnding,
    TimeLeft(i32),
    HumanRemoved { human: i32 },
    SnowballRemoved { snowball: i32, splash: Option<snowwar::Location> },
    OwnScoreGained,
    OwnScoreLost,
    SnowballWaitStarted,
    SnowballWaitOver,
    OutOfSync(Desync),
    ResultsOpened,
    ResultsChanged,
    ResultsClosed,
    ArenaLeft,
    Chat(Box<ArenaChat>),
    ScoresOpened,
    ScoresChanged,
    TokenPurchaseRequested(GameTokenOffer),
}
