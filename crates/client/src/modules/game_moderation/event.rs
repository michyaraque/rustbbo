use ui::skin::Rect;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModerationEvent {
    Ready,
    ShowIssues,
    Toggle { tool: ToolKind, anchor: Option<Anchor> },
    ShowClassification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolKind {
    UserInfo { user_id: i32, issue_id: Option<i32> },
    RoomInfo { room_id: i32 },
    RoomChatlog { room_id: i32 },
    UserChatlog { user_id: i32 },
    RoomVisits { user_id: i32 },
    Message(Recipient),
    Action(Recipient),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipient {
    pub user_id: i32,
    pub name: String,
    pub issue_id: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Right,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub rect: Rect,
    pub side: Side,
}

impl Anchor {
    pub fn right_of(rect: Rect) -> Self {
        Self { rect, side: Side::Right }
    }

    pub fn below(rect: Rect) -> Self {
        Self { rect, side: Side::Below }
    }
}
