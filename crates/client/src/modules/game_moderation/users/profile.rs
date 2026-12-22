use proto::messages::ModeratorUserInfo;
use ui::window::Window;

use super::super::event::Anchor;
use super::super::look::{Look, has};
use super::super::shelf::{Shelf, Tool, instantiate};
use super::super::user_panel::{self, UserPanel};
use crate::host::{Ctx, Event, Frame};

const VIEW: &str = "user_info_frame";
const TITLE: &str = "User Info";
const CONTENT: &str = "_CONTENT";
const CLOSE: &str = "header_button_close";

struct Profile {
    user_id: i32,
    window: Window,
    panel: UserPanel,
    dirty: bool,
}

#[derive(Default)]
pub struct Profiles {
    shelf: Shelf<Profile>,
}

impl Tool for Profile {
    type Key = i32;

    fn key(&self) -> &i32 {
        &self.user_id
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        if std::mem::take(&mut self.dirty) {
            look.arrange(&mut self.window);
        }
    }
}

impl Profiles {
    pub fn toggle(&mut self, ctx: &mut Ctx, user_id: i32, issue_id: Option<i32>, anchor: Option<Anchor>) {
        if self.shelf.close(&user_id) {
            return;
        }
        let Some(mut root) = instantiate(ctx, VIEW) else { return };
        root.set_caption(TITLE);
        let Some(content) = root.find_tag_mut(CONTENT) else { return };
        let panel = UserPanel::load(ctx, content, user_id, issue_id);
        let desktop = ctx.state.screen.size();
        self.shelf.show(Profile { user_id, window: Window::new(root), panel, dirty: true }, anchor, desktop);
    }

    pub fn receive(&mut self, info: &ModeratorUserInfo) {
        if let Some(profile) = self.shelf.find_mut(&info.user_id) {
            profile.dirty |= profile.panel.receive(&mut profile.window.root, info);
        }
    }

    pub fn input(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(click) = self.shelf.handle(&ctx.state.ui, event) else { return };
        if has(&click.path, CLOSE) {
            return self.shelf.remove(click.index);
        }
        let Some(profile) = self.shelf.get(click.index) else { return };
        if let Some(action) = user_panel::classify(&click.path) {
            profile.panel.act(ctx, action, Anchor::below(profile.window.bounds()));
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
    }
}
