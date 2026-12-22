#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rights {
    pub owner: bool,
    pub room_owner: bool,
    pub read: bool,
    pub write: bool,
}

impl Rights {
    pub fn can_read(self) -> bool {
        self.owner || self.read
    }

    pub fn can_edit(self) -> bool {
        self.owner || self.write
    }
}
