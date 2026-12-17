use framework::{Manifest, Module, ModuleDef};
use proto::messages::{UserObject, parse_account_preferences, parse_style_change, parse_style_ids};
use proto::wire::Reader;

use crate::host::{Client, Ctx, Event, Me};

const MAX_FONT_MODE: i32 = 4;

#[derive(Default)]
pub struct Session;

impl ModuleDef<Client> for Session {
    const MANIFEST: Manifest = Manifest::new("game_session").describe("The logged in user").autoload(15).packets(&[
        "UserObject",
        "UserRights",
        "AccountPreferences",
        "UserNftChatStyles",
        "UserPurchasableChatStyles",
        "UserPurchasableChatStyleChanged",
    ]);
}

impl Module<Client> for Session {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event {
            ctx.send("GetUserNftChatStyles", |_| {});
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "UserObject" => {
                if let Ok(u) = UserObject::parse(r) {
                    log::info!("logged in as {} ({})", u.name, u.id);
                    let (club_level, security_level, ambassador) =
                        ctx.state.me.as_ref().map_or((0, 0, false), |m| (m.club_level, m.security_level, m.ambassador));
                    ctx.state.me = Some(Me {
                        id: u.id,
                        name: u.name,
                        figure: u.figure,
                        club_level,
                        security_level,
                        ambassador,
                        respect_left: u.respect_left,
                    });
                }
            }
            "UserRights" => {
                if let (Ok(club), Ok(security), Ok(ambassador), Some(me)) = (r.int(), r.int(), r.bool(), ctx.state.me.as_mut()) {
                    (me.club_level, me.security_level, me.ambassador) = (club, security, ambassador);
                }
            }
            "AccountPreferences" => {
                if let Ok(p) = parse_account_preferences(r) {
                    ctx.state.chat_style.preferred = p.chat_style;
                    ctx.state.chat_style.font_mode = p.chat_size.clamp(0, MAX_FONT_MODE);
                }
            }
            "UserNftChatStyles" => ctx.state.chat_style.nft = parse_style_ids(r).unwrap_or_default(),
            "UserPurchasableChatStyles" => ctx.state.chat_style.purchasable = parse_style_ids(r).unwrap_or_default(),
            "UserPurchasableChatStyleChanged" => {
                if let Ok((added, id)) = parse_style_change(r) {
                    let list = &mut ctx.state.chat_style.purchasable;
                    list.retain(|&s| s != id);
                    if added {
                        list.push(id);
                    }
                }
            }
            _ => {}
        }
    }
}
