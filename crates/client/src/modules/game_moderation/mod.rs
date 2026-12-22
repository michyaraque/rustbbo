pub mod actions;
pub mod chatlog;
pub mod classification;
pub mod event;
pub mod evidence;
pub mod field;
pub mod issues;
pub mod look;
pub mod menu;
pub mod panel;
pub mod reveal;
pub mod rooms;
pub mod sanction;
pub mod shelf;
pub mod staff_tool;
pub mod state;
pub mod striped;
pub mod user_panel;
pub mod users;
pub mod visits;

use framework::{Manifest, Module, ModuleDef, Request};
use proto::messages::{Badge, ModeratorInit, ModeratorToolPreferences, parse_cfh_topics, parse_user_classification};
use proto::wire::{Reader, WireResult};

pub use self::event::ModerationEvent;
use crate::host::{Client, Ctx, Event};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::session::unseen::UnseenCategory;

const REVEALED_BADGE: i32 = -500;
const REVEALED_BADGE_CODE: &str = "ADM";
const REVEALED_BADGE_TEXT: &str = "${badge_desc_ADM}";
const REVEALED_BADGE_IMAGE: &str = "moderation_badge_png";

#[derive(Default)]
pub struct Moderation;

impl ModuleDef<Client> for Moderation {
    const MANIFEST: Manifest = Manifest::new("game_moderation")
        .describe("Loads the moderation tools for the accounts the hotel gives them to")
        .autoload(43)
        .packets(&["ModeratorInit", "ModeratorToolPreferences", "CfhTopicsInit", "UserClassification", "Broadcast"]);
}

fn grant_badge(ctx: &mut Ctx) {
    ctx.state.unseen.add(UnseenCategory::Badge.id(), &[REVEALED_BADGE]);
    ctx.emit(Event::BadgeGranted(Badge { id: REVEALED_BADGE, code: REVEALED_BADGE_CODE.into(), owner_count: 0, rarity: 0 }));
    let icon = NotificationIcon::Asset(REVEALED_BADGE_IMAGE.into());
    ctx.emit(Event::Notify(Notification::new(REVEALED_BADGE_TEXT, NotificationStyle::Info).icon(icon)));
}

fn handle(ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
    match name {
        "ModeratorInit" => {
            ctx.state.moderation.begin(ModeratorInit::parse(r)?);
            ctx.request(Request::Load(panel::NAME));
            ctx.emit(Event::Moderation(ModerationEvent::Ready));
        }
        "ModeratorToolPreferences" => ctx.state.moderation.preferences = ModeratorToolPreferences::parse(r)?,
        "CfhTopicsInit" => ctx.state.moderation.set_topics(&parse_cfh_topics(r)?),
        "UserClassification" => {
            ctx.state.moderation.classified = parse_user_classification(r)?;
            ctx.request(Request::Load(classification::NAME));
            ctx.emit(Event::Moderation(ModerationEvent::ShowClassification));
        }
        _ => {
            if let Some(codes) = reveal::codes(&r.str()?) {
                grant_badge(ctx);
                if ctx.state.settings.demo {
                    ctx.state.moderation.badge_codes = codes;
                    ctx.request(Request::Load(staff_tool::NAME));
                }
            }
        }
    }
    Ok(())
}

impl Module<Client> for Moderation {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(error) = handle(ctx, name, r) {
            log::warn!("{name}: {error}");
        }
    }
}
