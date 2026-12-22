mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::layout::Node;

use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const VIEW: &str = "spectator_mode";
const ASSET: &str = "asset_uri";

#[derive(Default)]
pub struct SpectatorFrame {
    root: Option<Node>,
}

impl ModuleDef<Client> for SpectatorFrame {
    const MANIFEST: Manifest = Manifest::new("game_room_spectator")
        .views(views::VIEWS)
        .describe("Frame around a room that is only watched")
        .deps(&["game_room"])
        .autoload(40)
        .layer(22)
        .packets(&["YouAreSpectator", "YouAreNotSpectator"]);
}

fn dress(root: &mut Node) {
    for piece in &mut root.children {
        let asset = format!("spec_{}_png", piece.name);
        piece.vars.insert(ASSET.into(), asset.into());
    }
}

impl Module<Client> for SpectatorFrame {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let Ok(flat_id) = r.int() else { return };
        match name {
            "YouAreSpectator" => ctx.state.spectator.begin(flat_id),
            _ => ctx.state.spectator.end(flat_id),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomSessionStarted { .. } | Event::RoomLeft => ctx.state.spectator.clear(),
            Event::RoomEntered { room_id } => ctx.state.spectator.enter(room_id),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !ctx.state.spectator.is_watching() || !ctx.state.room.as_ref().is_some_and(|room| room.is_ready()) {
            self.root = None;
            return;
        }
        if self.root.is_none() {
            self.root = ctx.state.instantiate(VIEW);
            self.root.iter_mut().for_each(dress);
        }
        let state = &mut *ctx.state;
        let (Some(root), Some(boot)) = (self.root.as_mut(), state.boot.as_ref()) else { return };
        let (width, height) = state.screen.size();
        root.resize(width, height);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .without_placeholders()
            .paint(root, (0, 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_shows_its_own_image() {
        let piece = Node { name: "top_left".into(), ..Node::default() };
        let mut root = Node { children: vec![piece], ..Node::default() };
        dress(&mut root);
        assert_eq!(root.children[0].var(ASSET), Some("spec_top_left_png"));
    }

    #[test]
    fn watching_a_room_blocks_walking_and_the_chat_until_it_is_entered() {
        use crate::modules::{game_room::Room, game_walk::Walk};

        let mut engine = crate::engine::Engine::new(crate::host::Settings::default(), |modules| {
            modules.register::<Room>().register::<Walk>().register::<SpectatorFrame>();
        });
        for name in ["game_room_spectator", "game_walk"] {
            engine.modules.load(&mut engine.state, name).unwrap();
        }
        let walks = |engine: &mut crate::engine::Engine| {
            engine.modules.emit(&mut engine.state, Event::TileClicked { x: 1, y: 2 });
            let mut sent = 0;
            engine.modules.bus.outbox.drain(|name, _| sent += usize::from(name == "MoveAvatar"));
            sent == 1
        };
        engine.modules.packet(&mut engine.state, "YouAreSpectator", &7i32.to_be_bytes());
        assert!(!engine.state.shows_chat_input() && !walks(&mut engine));
        engine.modules.packet(&mut engine.state, "YouAreNotSpectator", &8i32.to_be_bytes());
        assert!(!walks(&mut engine));
        engine.modules.packet(&mut engine.state, "YouAreNotSpectator", &7i32.to_be_bytes());
        assert!(engine.state.shows_chat_input() && walks(&mut engine));
    }
}
