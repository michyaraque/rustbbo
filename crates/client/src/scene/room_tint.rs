#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomTint {
    pub color: u32,
    pub brightness: u8,
    pub background_only: bool,
    pub keeps_furni_lights: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimmerEvent {
    Preview(RoomTint),
    EndPreview,
    Switched { item_id: i32, on: bool },
    Removed { item_id: i32 },
}
