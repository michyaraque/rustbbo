use plugins::actions::Argument;
use plugins::ui::Widget;
use ui::layout::Node;
use ui::skin::Rect;

use super::board::{Board, Layout, Outcome, Places};
use super::canvas::Reply;
use crate::additions::Bitmap;
use crate::host::{Ctx, Event, Frame};
use crate::modules::client_plugins::cover::Cover;

pub struct Embedded {
    pub plugin: String,
    pub action: usize,
    pub given: Argument,
    width: i32,
    board: Board,
    node: Option<Node>,
    revision: u32,
}

struct Touched<'a> {
    node: &'a Node,
    name: &'a str,
    at: Rect,
}

impl Places for Touched<'_> {
    fn rect_of(&self, name: &str) -> Option<Rect> {
        (self.name == name).then_some(self.at)
    }

    fn node_of(&self, name: &str) -> Option<&Node> {
        self.node.find(name)
    }
}

impl Embedded {
    pub fn new(plugin: &Cover, action: usize, given: Argument, width: i32) -> Self {
        let plugin = plugin.about().id.clone();
        Self { plugin, action, given, width, board: Board::new(), node: None, revision: 0 }
    }

    pub fn show(&mut self, ctx: &mut Ctx, plugin: &Cover, widgets: Vec<Widget>) {
        if self.board.show(ctx, plugin, widgets) == Layout::New || self.node.is_none() {
            self.node = self.board.body(ctx, plugin, self.width);
            if let Some(node) = &self.node {
                self.board.measure_canvases(node);
            }
            self.revision += 1;
        }
        self.board.agree(ctx);
    }

    pub fn node(&mut self, ctx: &Ctx) -> Option<(&Node, u32)> {
        if self.board.turns_field(ctx) {
            self.revision += 1;
            if let Some(node) = self.node.as_mut() {
                self.board.write_fields(ctx, node);
            }
        }
        self.node.as_ref().map(|node| (node, self.revision))
    }

    pub fn press(&mut self, ctx: &mut Ctx, name: &str, at: Rect, x: i32) -> Option<Outcome> {
        let press = Event::Press { x: x as f32, y: ctx.state.ui.mouse.1 as f32 };
        if let Some(reply) = self.board.follow_canvas(ctx, &press, Some(&[name.to_owned()]), |_| Some(at)) {
            return if let Reply::Told(touch) = reply { Some(Outcome::Touched(touch)) } else { None };
        }
        let node = self.node.as_ref()?;
        self.board.press(&Touched { node, name, at }, &[name.to_owned()], x)
    }

    pub fn click(&mut self, ctx: &mut Ctx, name: &str, at: Rect) -> Option<Outcome> {
        let node = self.node.as_ref()?;
        self.board.click(ctx, &Touched { node, name, at }, &[name.to_owned()])
    }

    pub fn follow(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Outcome> {
        match self.board.follow_canvas(ctx, event, None, |_| None) {
            Some(Reply::Told(touch)) => Some(Outcome::Touched(touch)),
            Some(Reply::Taken) => None,
            None => self.board.follow(ctx, event),
        }
    }

    pub fn typed(&mut self, ctx: &Ctx) -> Option<Outcome> {
        self.board.typed(ctx).map(Outcome::Touched)
    }

    pub fn searching(&self) -> Option<&str> {
        self.board.searching()
    }

    pub fn leave(&self, ctx: &mut Ctx) {
        self.board.leave(ctx);
    }

    pub fn bitmaps(&mut self, ctx: &mut Ctx, plugin: &Cover) -> Vec<Bitmap> {
        self.board.paint(ctx, plugin).pictures.into_iter().map(|(name, quads)| (name.to_owned(), quads.to_vec())).collect()
    }

    pub fn draw_popup(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.board.draw_popup(ctx, frame);
    }
}
