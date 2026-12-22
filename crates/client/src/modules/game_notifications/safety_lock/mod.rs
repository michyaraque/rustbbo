mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;

use crate::engine::browser;
use crate::engine::extensions::Extension;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::extension_panel::ExtensionPanel;
use crate::windows::link_color;
use crate::windows::view_panel::has;

const VIEW: &str = "safety_locked_notification";
const STATUS: &str = "AccountSafetyLockStatusChange";
const UNLOCKED: i32 = 1;
const LINK: &str = "unlock_link";
const REGION: &str = "unlock_link_region";
const UNLOCK_PAGE: &str = "link.format.safetylock_unlock";

#[derive(Default)]
pub struct SafetyLock {
    notice: Option<ExtensionPanel>,
}

impl ModuleDef<Client> for SafetyLock {
    const MANIFEST: Manifest = Manifest::new("game_notifications_safety_lock")
        .views(views::VIEWS)
        .describe("Notice under the purse while the account is safety locked")
        .deps(&["game_notifications"])
        .autoload(43)
        .packets(&["UserObject", "AccountSafetyLockStatusChange"])
        .layer(96);
}

impl Module<Client> for SafetyLock {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == STATUS {
            if r.int() == Ok(UNLOCKED)
                && let Some(notice) = self.notice.take()
            {
                notice.close(ctx.state);
            }
        } else if self.notice.is_none() && ctx.state.me.as_ref().is_some_and(|me| me.account_safety_locked) {
            self.notice = ExtensionPanel::open(ctx, VIEW, Extension::SafetyLock);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(notice) = self.notice.as_mut() else { return };
        let window = &mut notice.panel.window;
        if let Event::Hover { x, y } = *event {
            link_color::hover(window, REGION, LINK, (x as i32, y as i32));
        }
        let Some(path) = notice.panel.clicked(&ctx.state.ui, event) else { return };
        if has(&path, REGION)
            && let Some(page) = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(UNLOCK_PAGE))
        {
            browser::open(&page);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(notice) = self.notice.as_mut() {
            notice.draw(ctx, frame);
        }
    }
}
