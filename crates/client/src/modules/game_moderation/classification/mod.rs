mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::ClassifiedUser;
use ui::layout::Node;
use ui::window::Window;

use super::event::{Anchor, ModerationEvent, ToolKind};
use super::look::{Look, caption, has, numbered, paint};
use super::shelf::{Shelf, Tool, instantiate};
use super::striped::StripedRows;
use crate::host::{Client, Ctx, Event, Frame, State};

pub const NAME: &str = "game_moderation_classification";
const VIEW: &str = "userclassification_frame";
const LIST: &str = "userclassification_list";
const CLOSE: &str = "header_button_close";
const ROW_PREFIX: &str = "classified_";
const USER: &str = "user_name_txt";
const VISIT: &str = "visit_room_txt";
const CLASS: &str = "user_classification_txt";
const MODERATOR: i32 = 5;

struct ClassificationWindow {
    window: Window,
    rows: StripedRows,
    users: Vec<ClassifiedUser>,
    moderates: bool,
    dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click<'a> {
    User(i32),
    Visit(&'a str),
}

#[derive(Default)]
pub struct Classification {
    shelf: Shelf<ClassificationWindow>,
}

impl ModuleDef<Client> for Classification {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Classes of the users of a room or of the peers of a user")
        .deps(&["game_moderation", super::users::NAME])
        .layer(151);
}

fn is_moderator(state: &State) -> bool {
    state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR)
}

fn fill(row: &mut Node, index: usize, user: &ClassifiedUser, moderates: bool, color: u32) {
    row.name = format!("{ROW_PREFIX}{index}").into();
    caption(row, USER, &user.name);
    caption(row, CLASS, &user.class);
    paint(row, USER, color);
    paint(row, VISIT, color);
    for name in [CLASS, VISIT] {
        if let Some(text) = row.find_mut(name) {
            text.visible = moderates;
        }
    }
}

impl Tool for ClassificationWindow {
    type Key = ();

    fn key(&self) -> &() {
        &()
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        let (users, moderates) = (&self.users, self.moderates);
        let changed = self.rows.prepare(&mut self.window.root, |index, row, color| fill(row, index, &users[index], moderates, color));
        if std::mem::take(&mut self.dirty) || changed {
            look.arrange(&mut self.window);
        }
    }
}

impl ClassificationWindow {
    fn new(mut root: Node, users: Vec<ClassifiedUser>, moderates: bool) -> Self {
        root.set_caption("");
        let mut rows = StripedRows::new(LIST, &mut root);
        let mut window = Window::new(root);
        rows.show(&mut window, users.len());
        Self { window, rows, users, moderates, dirty: true }
    }

    fn click(&self, path: &[String]) -> Option<Click<'_>> {
        let user = self.users.get(numbered(path, ROW_PREFIX)?).filter(|_| self.moderates)?;
        if has(path, USER) {
            return Some(Click::User(user.user_id));
        }
        has(path, VISIT).then_some(Click::Visit(&user.name))
    }
}

impl Classification {
    fn open(&mut self, ctx: &mut Ctx) {
        let users = std::mem::take(&mut ctx.state.moderation.classified);
        let Some(root) = instantiate(ctx, VIEW) else { return };
        self.shelf.put(ClassificationWindow::new(root, users, is_moderator(ctx.state)));
    }

    fn click(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(click) = self.shelf.handle(&ctx.state.ui, event) else { return };
        if has(&click.path, CLOSE) {
            return self.shelf.remove(click.index);
        }
        let Some(window) = self.shelf.get(click.index) else { return };
        match window.click(&click.path) {
            Some(Click::User(user_id)) => {
                let tool = ToolKind::UserInfo { user_id, issue_id: None };
                let anchor = Some(Anchor::right_of(window.window.bounds()));
                ctx.emit(Event::Moderation(ModerationEvent::Toggle { tool, anchor }));
            }
            Some(Click::Visit(name)) => ctx.send("VisitUser", |w| {
                w.str(name);
            }),
            None => {}
        }
    }
}

impl Module<Client> for Classification {
    fn load(&mut self, ctx: &mut Ctx) {
        self.open(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Moderation(ModerationEvent::ShowClassification) => self.open(ctx),
            _ => self.click(ctx, event),
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time();
        for window in self.shelf.iter_mut() {
            window.dirty |= window.rows.follow_size(&mut window.window, now);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_moderators_can_act_on_the_users_of_the_list() {
        let users = || vec![ClassifiedUser { user_id: 6, name: "Alma".into(), class: "new".into() }];
        let path = |name: &str| ["classified_0".to_owned(), name.to_owned()];
        let window = ClassificationWindow::new(Node::default(), users(), true);
        assert_eq!((window.click(&path(USER)), window.click(&path(VISIT))), (Some(Click::User(6)), Some(Click::Visit("Alma"))));
        let window = ClassificationWindow::new(Node::default(), users(), false);
        assert_eq!((window.click(&path(USER)), window.click(&path(VISIT))), (None, None));
    }
}
