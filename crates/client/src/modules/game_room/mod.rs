mod camera;
pub mod chooser;
pub mod click;
mod click_outcome;
pub mod color;
pub mod doorbell;
pub mod effects;
pub mod event;
mod events;
mod framing;
pub mod help_bubble;
mod incoming;
pub mod openings;
mod painted_floor;
mod planes;
mod pointing;
pub mod poll;
pub mod queue;
pub mod raid_protection;
pub mod settings;
pub mod spectator;
mod stacking;
mod state;
#[cfg(test)]
mod tests;
mod tile_cursor;
pub mod tools;
mod viewport;
pub mod word_filter;
pub mod word_quiz;
mod zoom;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;

use crate::host::{Client, Ctx, Event, Frame};
use camera::Camera;
pub use planes::{PlaneCache, PlanePainter};
use pointing::pointer_wanted;
pub use pointing::{hit_at, picked_at};
pub use state::{Concealed, RoomView};
use tile_cursor::TileCursor;
use viewport::Dragging;

#[derive(Default)]
pub struct Room {
    camera: Camera,
    dragging: Dragging,
    manual: bool,
    planes: planes::PlaneCache,
    hover: Option<(i32, i32)>,
    tile_cursor: Option<TileCursor>,
    cursor: room::furni::Visualizer,
    cursor_layers: Vec<room::furni::Layer>,
    zoom: zoom::ZoomAnimation,
    openings: openings::Openings,
    announced: Option<Box<proto::messages::GuestRoom>>,
}

impl ModuleDef<Client> for Room {
    const MANIFEST: Manifest = Manifest::new("game_room")
        .describe("Room model, planes, camera and tile picking")
        .later(&[
            "game_furni",
            "game_furni_wall_items",
            "game_avatar",
            "game_wired_effects",
            "game_furni_label",
            "game_furni_high_score",
            "game_room_effects",
            "game_avatar_decorating",
            "game_area_hide",
            "game_avatar_menu",
            "game_infostand",
            "game_walk",
            "game_room_color",
            "game_furni_stickies",
        ])
        .packets(&[
            "RoomReady",
            "RoomProperty",
            "FloorHeightMap",
            "AreaHide",
            "HeightMap",
            "HeightMapUpdate",
            "RoomVisualizationSettings",
            "RoomEntryTile",
            "YouAreOwner",
            "YouAreController",
            "YouAreNotController",
            "ConfigurationItemStates",
            "CloseConnection",
            "YouArePlayingGame",
            "GetGuestRoomResult",
        ])
        .layer(0);
}

impl Module<Client> for Room {
    fn unload(&mut self, ctx: &mut Ctx) {
        ctx.state.room = None;
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.packet_received(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        ctx.state.hover_tile = self.hover;
        if let Some(view) = ctx.state.room.as_mut() {
            view.set_highlight(ctx.state.area_selection.highlight());
            view.conceal(Concealed { walls: ctx.state.dressing.walls, ground: ctx.state.dressing.ground });
        }
        self.animate_zoom(ctx, dt);
        self.move_camera(ctx, dt);
        ctx.state.screen.place_camera([0.0, 0.0]);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.event_received(ctx, event);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if pointer_wanted(state) {
            state.ui.pointer = ui::window::Pointer::Hand;
        }
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else {
            return;
        };
        self.openings.update(&mut openings::Sources {
            view,
            content: &boot.content,
            assets: &mut state.assets,
            compositions: &mut state.compositions,
            white: state.screen.white,
        });
        self.openings.draw(&mut frame.painter, state.screen.center());
        planes::PlanePainter {
            view,
            openings: Some(&self.openings),
            content: &boot.content,
            assets: &mut state.assets,
            painter: &mut frame.painter,
            white: state.screen.white,
            center: state.screen.center(),
        }
        .paint(&mut self.planes);
        painted_floor::paint(view, &state.dressing.painted_floor, &mut frame.painter, state.screen.white, state.screen.center());
        self.draw_tile_cursor(state, frame);
    }
}
