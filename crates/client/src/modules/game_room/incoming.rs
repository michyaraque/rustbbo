use glam::DVec3;
use proto::messages::{
    AreaHide, ConfigurationItemStates, FloorHeightMap, HeightMap, RoomEntryTile, RoomProperty, RoomReady, RoomVisualizationSettings,
    parse_guest_room_result,
};
use proto::wire::{Reader, WireResult};
use room::heightmap::FloorMap;

use super::stacking::StackingBits;
use super::{Room, RoomView};
use crate::host::{Ctx, Event};

impl Room {
    pub(super) fn packet_received(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        if name == "RoomReady" {
            let m = RoomReady::parse(r)?;
            if ctx.state.room.as_ref().is_some_and(|v| v.room_id == m.room_id) {
                return Ok(());
            }
            log::info!("entering room {} ({})", m.room_id, m.model);
            let mut view = RoomView::new(m.room_id, m.model);
            view.stacking = ctx.state.boot.as_ref().map_or_else(StackingBits::default, |b| StackingBits::of(&b.gamedata.variables));
            view.details = self.announced.take_if(|details| details.id == m.room_id);
            ctx.state.room = Some(view);
            self.reset_view(ctx);
            ctx.emit(Event::RoomEntered { room_id: m.room_id });
            return Ok(());
        }
        if name == "GetGuestRoomResult" {
            let details = Box::new(parse_guest_room_result(r)?.room);
            match ctx.state.room.as_mut().filter(|view| view.room_id == details.id) {
                Some(view) => view.details = Some(details),
                None => self.announced = Some(details),
            }
            return Ok(());
        }
        if name == "CloseConnection" {
            ctx.state.room = None;
            ctx.emit(Event::RoomLeft);
            return Ok(());
        }
        let Some(view) = ctx.state.room.as_mut() else {
            return Ok(());
        };
        match name {
            "RoomProperty" => {
                let p = RoomProperty::parse(r)?;
                match p.key.as_str() {
                    "floor" => view.floor_type = p.value,
                    "wallpaper" => view.wall_type = p.value,
                    "landscape" => view.landscape_type = p.value,
                    _ => {}
                }
            }
            "FloorHeightMap" => {
                let m = FloorHeightMap::parse(r)?;
                view.set_floor(FloorMap::parse(&m.map, m.small, m.fixed_walls_height));
                view.camera_init = m.camera_init.map(|(x, y, z)| DVec3::new(f64::from(x), f64::from(y), z));
                view.set_area_hides(&m.area_hides);
            }
            "AreaHide" => view.update_area_hide(AreaHide::parse(r)?),
            "HeightMap" => view.set_stack(HeightMap::parse(r)?),
            "HeightMapUpdate" => {
                for _ in 0..(r.byte()? as u8) {
                    let (x, y, v) = (r.byte()? as u8 as i32, r.byte()? as u8 as i32, r.short()?);
                    view.update_stack(x, y, v);
                }
            }
            "RoomVisualizationSettings" => {
                let s = RoomVisualizationSettings::parse(r)?;
                view.set_settings(s.walls_hidden, s.wall_thickness, s.floor_thickness);
            }
            "RoomEntryTile" => {
                let t = RoomEntryTile::parse(r)?;
                view.set_entry(t.x, t.y);
            }
            "YouAreOwner" => view.rights.owner = true,
            "YouAreController" => {
                r.int()?;
                view.rights.granted_level = r.int()?;
            }
            "YouArePlayingGame" => view.playing_game = r.bool()?,
            "YouAreNotController" => view.rights.granted_level = 0,
            "ConfigurationItemStates" => {
                let items = ConfigurationItemStates::parse(r)?;
                view.free_furni_movements = items.free_furni_movements;
                view.chooser_disabled = items.chooser_disabled;
                view.hand_items_blocked = items.hand_items_blocked;
            }
            _ => {}
        }
        Ok(())
    }
}
