use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, PartialEq)]
pub struct NavigatorSettings {
    pub home_room: i32,
    pub room_to_enter: i32,
}

impl NavigatorSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { home_room: r.int()?, room_to_enter: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomReady {
    pub model: String,
    pub room_id: i32,
}

impl RoomReady {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { model: r.string()?, room_id: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomProperty {
    pub key: String,
    pub value: String,
}

impl RoomProperty {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { key: r.string()?, value: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloorHeightMap {
    pub small: bool,
    pub fixed_walls_height: i32,
    pub map: String,
    pub area_hides: Vec<AreaHide>,
    pub camera_init: Option<(i32, i32, f64)>,
}

impl FloorHeightMap {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (small, fixed_walls_height, map) = (r.bool()?, r.int()?, r.string()?);
        let mut area_hides = Vec::new();
        if r.remaining() > 0 {
            for _ in 0..r.int()?.max(0) {
                area_hides.push(AreaHide::parse(r)?);
            }
        }
        let camera_init = if r.remaining() > 0 { Some((r.int()?, r.int()?, f64::from(r.float()?))) } else { None };
        Ok(Self { small, fixed_walls_height, map, area_hides, camera_init })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AreaHide {
    pub furni_id: i32,
    pub on: bool,
    pub root_x: i32,
    pub root_y: i32,
    pub width: i32,
    pub length: i32,
    pub invert: bool,
}

impl AreaHide {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            furni_id: r.int()?,
            on: r.bool()?,
            root_x: r.int()?,
            root_y: r.int()?,
            width: r.int()?,
            length: r.int()?,
            invert: r.bool()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeightMap {
    pub width: i32,
    pub heights: Vec<i16>,
}

impl HeightMap {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let width = r.int()?;
        let count = r.int()?.max(0) as usize;
        let mut heights = Vec::with_capacity(count.min(r.remaining() / 2));
        for _ in 0..count {
            heights.push(r.short()?);
        }
        Ok(Self { width, heights })
    }

    pub fn height(raw: i16) -> Option<f64> {
        (raw >= 0).then(|| (raw & 0x3FFF) as f64 / 256.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomVisualizationSettings {
    pub walls_hidden: bool,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
}

impl RoomVisualizationSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { walls_hidden: r.bool()?, wall_thickness: r.int()?, floor_thickness: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomEntryTile {
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl RoomEntryTile {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { x: r.int()?, y: r.int()?, direction: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HotelAvailability {
    pub open: bool,
    pub shutting_down: bool,
    pub authentic: bool,
}

impl HotelAvailability {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (open, shutting_down) = (r.bool()?, r.bool()?);
        Ok(Self { open, shutting_down, authentic: r.remaining() > 0 && r.bool()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConfigurationItemStates {
    pub hand_items_blocked: bool,
    pub chooser_disabled: bool,
    pub free_furni_movements: bool,
    pub invisible_furni: bool,
    pub camera_blocked: bool,
}

impl ConfigurationItemStates {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut out = Self { hand_items_blocked: r.bool()?, ..Self::default() };
        if r.remaining() > 0 {
            out.chooser_disabled = r.bool()?;
        }
        if r.remaining() > 0 {
            out.free_furni_movements = r.bool()?;
        }
        if r.remaining() > 0 {
            out.invisible_furni = r.bool()?;
        }
        if r.remaining() > 0 {
            r.bool()?;
        }
        if r.remaining() > 0 {
            out.camera_blocked = r.bool()?;
        }
        Ok(out)
    }
}
