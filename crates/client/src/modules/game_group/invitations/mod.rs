use framework::{Manifest, Module, ModuleDef};
use proto::messages::{parse_group_invitation_action_count, parse_group_invitation_update_count};
use proto::wire::Reader;

use crate::host::{Client, Ctx};

#[derive(Default)]
pub struct Invitations;

impl ModuleDef<Client> for Invitations {
    const MANIFEST: Manifest = Manifest::new("game_group_invitations")
        .describe("Pending group invitations count")
        .deps(&["game_group_info"])
        .autoload(42)
        .packets(&["GroupInvitationCount", "GroupInvitationUpdate", "GroupInvitationActionResult"]);
}

impl Module<Client> for Invitations {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let count = match name {
            "GroupInvitationCount" => r.int().ok(),
            "GroupInvitationUpdate" => parse_group_invitation_update_count(r).ok(),
            _ => parse_group_invitation_action_count(r).ok().flatten(),
        };
        if let Some(count) = count {
            ctx.state.pending.set_group_invitations(count);
        }
    }
}
