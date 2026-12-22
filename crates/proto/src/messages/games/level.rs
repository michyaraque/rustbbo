use super::parse_list;
use crate::messages::StuffData;
use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, PartialEq)]
pub struct FuseObject {
    pub name: String,
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub x_dimension: i32,
    pub y_dimension: i32,
    pub height: i32,
    pub direction: i32,
    pub altitude: i32,
    pub can_stand_on: bool,
    pub data: StuffData,
}

impl FuseObject {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            name: r.string()?,
            id: r.int()?,
            x: r.int()?,
            y: r.int()?,
            x_dimension: r.int()?,
            y_dimension: r.int()?,
            height: r.int()?,
            direction: r.int()?,
            altitude: r.int()?,
            can_stand_on: r.bool()?,
            data: StuffData::parse(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameLevel {
    pub width: i32,
    pub height: i32,
    pub height_map: String,
    pub fuse_objects: Vec<FuseObject>,
}

impl GameLevel {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { width: r.int()?, height: r.int()?, height_map: r.string()?, fuse_objects: parse_list(r, FuseObject::parse)? })
    }
}
