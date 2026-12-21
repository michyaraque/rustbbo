use super::list;
use crate::messages::users::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredContextMenuItem {
    pub id: i32,
    pub name: String,
    pub enabled: bool,
}

fn parse_menu(r: &mut Reader) -> WireResult<Vec<WiredContextMenuItem>> {
    list(r, |r| Ok(WiredContextMenuItem { id: r.int()?, name: r.string()?, enabled: r.bool()? }))
}

fn write_menu(w: &mut Writer, menu: &[WiredContextMenuItem]) {
    w.int(menu.len() as i32);
    for item in menu {
        w.int(item.id).str(&item.name).bool(item.enabled);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredClickUserResponse {
    pub index: i32,
    pub open_menu: bool,
    pub menu: Vec<WiredContextMenuItem>,
}

impl WiredClickUserResponse {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { index: r.int()?, open_menu: r.bool()?, menu: parse_menu(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.index).bool(self.open_menu);
        write_menu(w, &self.menu);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredFurniContextMenu {
    pub id: i32,
    pub menu: Vec<WiredContextMenuItem>,
}

impl WiredFurniContextMenu {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, menu: parse_menu(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id);
        write_menu(w, &self.menu);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WiredContextMenuOptionSelected {
    pub user: bool,
    pub target: i32,
    pub option: i32,
}

impl Outgoing for WiredContextMenuOptionSelected {
    const NAME: &'static str = "WiredContextMenuOptionSelected";
    fn write(&self, w: &mut Writer) {
        w.bool(self.user).int(self.target).int(self.option);
    }
}
