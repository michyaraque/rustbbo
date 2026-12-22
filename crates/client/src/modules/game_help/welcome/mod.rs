mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use super::panel::{Panel, has, template};
use super::track_event;
use crate::engine::extensions::Extension;
use crate::host::{Client, Ctx, Event, Frame, State, ToolbarIcon};
use crate::session::notification::HelpRequest;
use crate::session::welcome::{Anchor, Side, Target, WelcomePrompt};
use crate::windows::text_height;

const VIEW: &str = "welcome_screen";
const TITLE_HEIGHT: i32 = 20;
const TEXT_PADDING: i32 = 5;
const LEFT_TARGET: f32 = 72.0;
const ARRIVED: f32 = 5.0;
const APPROACH: f32 = 0.5;
const STEP: f32 = 1.0 / 60.0;
const OWN_ROOMS: &str = "myworld_view";

struct Prompt {
    panel: Panel,
    prompt: WelcomePrompt,
    screen: (i32, i32),
    from: f32,
    to: f32,
    since: f32,
}

fn anchor_area(state: &State, anchor: Anchor) -> Option<Rect> {
    match anchor {
        Anchor::Icon(icon) => state.hud.icons[icon.index()],
        Anchor::RoomGroup => state.extensions.area(Extension::RoomGroupInfo, state.screen.width),
    }
}

fn grow(node: &mut Node, by: i32) {
    node.rect.h += by;
}

fn shape(root: &mut Node, text: String, measure: impl FnOnce(&Node) -> i32) {
    let Some(label) = root.find_mut("text") else { return };
    label.caption = text;
    let by = measure(label) + TEXT_PADDING - label.rect.h;
    grow(label, by);
    for name in ["click", "frame"] {
        if let Some(node) = root.find_mut(name) {
            grow(node, by);
        }
    }
    let Some(frame) = root.find_mut("frame") else { return };
    grow(frame, -TITLE_HEIGHT);
    if let Some(header) = frame.find_tag_mut("_HEADER") {
        header.visible = false;
    }
    if let Some(content) = frame.find_tag_mut("_CONTENT") {
        grow(content, by);
        content.rect.y -= TITLE_HEIGHT;
    }
    grow(root, by - TITLE_HEIGHT);
}

fn point(root: &mut Node, side: Side) {
    let height = root.rect.h;
    for (name, shown) in [("arrow", side == Side::Left), ("arrow_right", side == Side::Right)] {
        if let Some(arrow) = root.find_mut(name) {
            arrow.rect.y = (height - arrow.rect.h) / 2;
            arrow.visible = shown;
        }
    }
}

impl Prompt {
    fn open(ctx: &mut Ctx, prompt: WelcomePrompt) -> Option<Self> {
        let boot = ctx.state.boot.clone()?;
        let mut root = template(ctx.state, VIEW)?;
        let text = boot.gamedata.texts.get(prompt.text).unwrap_or_default();
        shape(&mut root, text, |label| text_height(&boot.content.ui, &mut ctx.state.text, label));
        point(&mut root, prompt.side);
        let size = root.rect;
        let area = anchor_area(ctx.state, prompt.anchor).unwrap_or(Rect::new(0, 0, size.w, size.h));
        let (from, to) = match prompt.side {
            Side::Left => (-size.w as f32, LEFT_TARGET),
            Side::Right => ((area.x + area.w + size.w) as f32, (area.x - size.w) as f32),
        };
        let mut panel = Panel::of(ctx, Window::new(root)).at((from as i32, area.y + area.h / 2 - size.h / 2));
        panel.window.anchored = true;
        Some(Self { panel, prompt, screen: ctx.state.screen.size(), from, to, since: 0.0 })
    }

    fn approach(&mut self, dt: f32) {
        if self.from == self.to {
            return;
        }
        self.since += dt;
        while self.since >= STEP {
            self.since -= STEP;
            let left = self.to - self.from;
            self.from = if left.abs() > ARRIVED { self.from + left * APPROACH } else { self.to };
        }
        self.panel.window.origin.0 = self.from as i32;
    }

    fn follow(&mut self, state: &State) {
        let screen = state.screen.size();
        if self.screen == screen {
            return;
        }
        self.screen = screen;
        if let Some(area) = anchor_area(state, self.prompt.anchor) {
            self.panel.window.origin.1 = area.y + area.h / 2 - self.panel.window.root.rect.h / 2;
        }
    }
}

#[derive(Default)]
pub struct WelcomeScreen {
    prompt: Option<Prompt>,
}

impl ModuleDef<Client> for WelcomeScreen {
    const MANIFEST: Manifest = Manifest::new("game_help_welcome")
        .views(views::VIEWS)
        .describe("Hints for new users beside the toolbar icons")
        .deps(&["game_help"])
        .autoload(40)
        .layer(113);
}

fn follow_target(ctx: &mut Ctx, target: Target) {
    match target {
        Target::Navigator => ctx.emit(Event::Toolbar(ToolbarIcon::Navigator)),
        Target::OwnRooms => ctx.emit(Event::NavigatorSearch { code: OWN_ROOMS }),
        Target::Games => ctx.emit(Event::Toolbar(ToolbarIcon::Games)),
        Target::Quests => {}
    }
    track_event(ctx, ["Toolbar", target.name(), "client.toolbar.clicked", ""], 0);
}

impl Module<Client> for WelcomeScreen {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let &Event::Help(HelpRequest::Welcome(prompt)) = event {
            self.prompt = Prompt::open(ctx, prompt);
            return;
        }
        let Some(open) = self.prompt.as_mut() else { return };
        if matches!(event, Event::Toolbar(_) | Event::Help(HelpRequest::Toggle | HelpRequest::GuideTool)) {
            self.prompt = None;
            return;
        }
        if let Some(path) = open.panel.clicked(&ctx.state.ui, event) {
            let target = open.prompt.target;
            let followed = has(&path, "click");
            if followed || has(&path, "close") {
                self.prompt = None;
            }
            if let Some(target) = target.filter(|_| followed) {
                follow_target(ctx, target);
            }
            return;
        }
        if let &Event::Click { x, y } = event
            && anchor_area(ctx.state, Anchor::RoomGroup).is_some_and(|area| area.contains(x as i32, y as i32))
        {
            self.prompt = None;
        }
    }

    fn update(&mut self, _: &mut Ctx, dt: f32) {
        if let Some(open) = self.prompt.as_mut() {
            open.approach(dt);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(open) = self.prompt.as_mut() {
            open.follow(ctx.state);
            open.panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, rect: Rect, children: Vec<Node>) -> Node {
        Node { name: name.into(), rect, children, ..Node::default() }
    }

    fn root() -> Node {
        let text = node("text", Rect::new(0, 0, 189, 37), Vec::new());
        let click = node("click", Rect::new(14, 8, 189, 37), vec![text]);
        let content = Node { tags: vec!["_CONTENT".into()], ..node("", Rect::new(6, 25, 218, 55), vec![click]) };
        let frame = node("frame", Rect::new(9, 0, 230, 87), vec![content]);
        let arrow = |name: &str| node(name, Rect::new(0, 14, 12, 20), Vec::new());
        node("welcome_screen", Rect::new(0, 0, 251, 87), vec![frame, arrow("arrow"), arrow("arrow_right")])
    }

    #[test]
    fn the_box_hugs_its_text_without_the_title() {
        let mut root = root();
        shape(&mut root, "hello".into(), |_| 52);
        assert_eq!(root.find("text").unwrap().rect.h, 57);
        assert_eq!((root.find("frame").unwrap().rect.h, root.rect.h), (87, 87));
        assert_eq!(root.find_tag("_CONTENT").unwrap().rect, Rect::new(6, 5, 218, 75));
    }

    #[test]
    fn only_the_arrow_of_its_side_is_shown() {
        let mut root = root();
        point(&mut root, Side::Right);
        assert!(!root.find("arrow").unwrap().visible);
        assert_eq!((root.find("arrow_right").unwrap().visible, root.find("arrow_right").unwrap().rect.y), (true, 33));
    }
}
