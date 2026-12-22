mod action;
mod message;
mod profile;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{CfhSanction, GetModeratorUserInfo, ModeratorActionResult, ModeratorUserInfo};
use proto::wire::{Reader, WireResult};

use self::action::Actions;
use self::message::Messages;
use self::profile::Profiles;
use super::actions::warn;
use super::event::{ModerationEvent, ToolKind};
use crate::host::{Client, Ctx, Event, Frame};

pub const NAME: &str = "game_moderation_users";
const ACTION_FAILED: &str = "Moderation action failed. If you tried to ban a user, please check if the user is already banned.";

#[derive(Default)]
pub struct UserTools {
    profiles: Profiles,
    messages: Messages,
    actions: Actions,
}

impl ModuleDef<Client> for UserTools {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("User information, messages and sanctions for moderators")
        .deps(&["game_moderation"])
        .layer(152)
        .packets(&["ModeratorUserInfo", "ModeratorActionResult", "CfhSanction"]);
}

impl UserTools {
    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "ModeratorUserInfo" => self.profiles.receive(&ModeratorUserInfo::parse(r)?),
            "ModeratorActionResult" => {
                let result = ModeratorActionResult::parse(r)?;
                match result.success {
                    true => ctx.post(&GetModeratorUserInfo(result.user_id)),
                    false => warn(ctx, ACTION_FAILED),
                }
            }
            _ => {
                let sanction = CfhSanction::parse(r)?;
                if sanction.issue_id <= 0 {
                    self.actions.show_default(&sanction);
                }
            }
        }
        Ok(())
    }
}

impl Module<Client> for UserTools {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(error) = self.handle(ctx, name, r) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Moderation(ModerationEvent::Toggle { tool, anchor }) = event {
            match tool {
                ToolKind::UserInfo { user_id, issue_id } => self.profiles.toggle(ctx, *user_id, *issue_id, *anchor),
                ToolKind::Message(recipient) => self.messages.toggle(ctx, recipient, *anchor),
                ToolKind::Action(recipient) => self.actions.toggle(ctx, recipient, *anchor),
                _ => {}
            }
            return;
        }
        self.profiles.input(ctx, event);
        self.messages.input(ctx, event);
        self.actions.input(ctx, event);
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.messages.sync(ctx);
        self.actions.sync(ctx);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.profiles.draw(ctx, frame);
        self.messages.draw(ctx, frame);
        self.actions.draw(ctx, frame);
    }
}
