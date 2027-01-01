use std::sync::Arc;

use assets::gamedata::Gamedata;
use platform::clock::{Duration, Instant};
use platform::local::{Listener, Peer, Received, Visitor};
use platform::task;
use proto::messages::{GiftPurchase, PurchaseRoomAd, parse_activated_badges, write_event_categories};
use proto::protocol::Protocol;
use proto::wire::{Deframer, Writer};

use super::achievements;
use super::avatar_actions::DemoAvatarActions;
use super::badges::DemoBadges;
use super::camera::{self, DemoCamera};
use super::campaigns::{self, DemoCampaigns};
use super::catalog::DemoCatalog;
use super::clothing::{self, DemoClothing};
use super::earnings::{self, DemoEarnings};
use super::effects::{self, DemoEffects};
use super::floor_plan::{self, DemoFloorPlan};
use super::forums::{self, DemoForums};
use super::group_invitations::{self, DemoInvitations};
use super::groups::{self, DemoGroups};
use super::habbicons::DemoHabbicons;
use super::landing::{self, DemoLanding};
use super::marketplace::DemoMarketplace;
use super::cinematics;
use super::messenger::{DemoMessenger, FRIENDS};
use super::moderation::{self, DemoModeration};
use super::music::DemoMusic;
use super::navigator;
use super::newcomers;
use super::notices;
use super::pets::DemoPets;
use super::profiles::{self, DemoProfiles};
use super::progression::{self, DemoProgression};
use super::quests::DemoQuests;
use super::rehearsal::{self, Cues, Refusal, Rehearsal, Stage};
use super::room::Understood;
use super::room::{DemoRoom, Sink};
use super::room_ads;
use super::room_owner::{self, DemoRoomOwner};
use super::room_settings::{self, DemoRoomSettings};
use super::signals;
use super::room_widgets::{self, DemoRoomWidgets};
use super::stickies::{self, DemoStickies};
use super::trading::DemoTrading;
use super::wired_link::DemoWiredLink;
use super::wired_trade::DemoWiredTrade;
use super::variable_fx::DemoVariableFx;
use super::wired_menu::DemoWiredMenu;

const TICK: Duration = Duration::from_millis(500);
const PATIENCE: Duration = Duration::from_millis(20);

pub fn spawn(
    protocol: Arc<Protocol>,
    room: DemoRoom,
    catalog: DemoCatalog,
    trading: DemoTrading,
    marketplace: DemoMarketplace,
    landing: DemoLanding,
    (cues, gamedata): (Cues, Arc<Gamedata>),
) -> std::io::Result<String> {
    let mut listener = Listener::bind(&protocol.subprotocol)?;
    let url = listener.url().to_string();
    task::spawn("demo-hotel", async move || {
        while let Some(visitor) = listener.accept().await {
            let (protocol, room, catalog, trading, marketplace, landing) =
                (protocol.clone(), room.clone(), catalog.clone(), trading.clone(), marketplace.clone(), landing.clone());
            let reception = Reception { landing, cues: cues.clone(), rehearsal: Rehearsal::new(gamedata.clone()) };
            task::spawn("demo-guest", async move || {
                if let Err(e) = serve(visitor, &protocol, room, catalog, trading, marketplace, reception).await {
                    log::info!("demo hotel: {e}");
                }
            });
        }
    });
    Ok(url)
}

struct Reception {
    landing: DemoLanding,
    cues: Cues,
    rehearsal: Rehearsal,
}

struct Out<'a> {
    peer: &'a mut Peer,
    protocol: &'a Protocol,
    buf: Vec<u8>,
}

impl Sink for Out<'_> {
    fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
        let Some(id) = self.protocol.event_id(name) else {
            return Ok(());
        };
        self.buf.clear();
        let mut w = Writer::begin(&mut self.buf, id);
        body(&mut w);
        w.finish();
        self.peer.send(self.buf.clone())
    }
}

async fn serve(
    visitor: Visitor,
    protocol: &Protocol,
    mut room: DemoRoom,
    mut catalog: DemoCatalog,
    mut trading: DemoTrading,
    mut marketplace: DemoMarketplace,
    Reception { landing, cues, mut rehearsal }: Reception,
) -> Result<(), String> {
    let mut peer = visitor.greet(PATIENCE)?;
    let mut deframer = Deframer::default();
    let mut out = Out { peer: &mut peer, protocol, buf: Vec::new() };
    let mut last_tick = Instant::now();
    let mut saved = navigator::DemoNavigator::default();
    let mut badges = DemoBadges::default().collecting(room.badges);
    let mut pets = DemoPets::default();
    let mut furni_rooms = super::furni_by_room::DemoFurniRooms::default();
    let mut account = super::account::DemoAccount::default();
    let mut quests = DemoQuests::default();
    let mut groups = DemoGroups::default();
    let mut invitations = DemoInvitations::default();
    let mut profiles = DemoProfiles::default();
    let mut music = DemoMusic::default();
    let mut wired_menu = DemoWiredMenu::default();
    wired_menu.set_stock(&room.stock);
    let mut wired_trade = DemoWiredTrade::default();
    let mut wired_link = DemoWiredLink::default();
    let mut chests = std::mem::take(&mut room.chests);
    let mut presents = std::mem::take(&mut room.presents);
    let mut dialogs = std::mem::take(&mut room.dialogs);
    let mut activities = std::mem::take(&mut room.activities);
    let garden = std::mem::take(&mut room.garden);
    let mut messenger = DemoMessenger::default();
    let mut moderation = DemoModeration::default();
    let mut room_settings = DemoRoomSettings::default();
    let mut room_widgets = DemoRoomWidgets::default();
    let mut room_owner = DemoRoomOwner::default();
    let mut clothing = DemoClothing::default();
    let mut habbicons = DemoHabbicons::default();
    let mut avatar_actions = DemoAvatarActions::default();
    let mut variable_fx = DemoVariableFx::default();
    let mut variable_leaderboard = super::variable_leaderboard::DemoVariableLeaderboard::default();
    let mut floor_plan = DemoFloorPlan::default();
    let mut stickies = DemoStickies::new(&room);
    let mut names = super::names::DemoNames::default();
    let mut earnings = DemoEarnings::default();
    let mut camera = DemoCamera::default();
    let mut campaigns = DemoCampaigns::default();
    let mut recycler = super::recycler::DemoRecycler::default();
    let mut collectibles = super::collectibles::DemoCollectibles::new(&room.stock);
    let mut progression = DemoProgression::default();
    let mut forums = DemoForums::default();
    let mut help = super::help::DemoHelp::default();
    let mut promos = super::landing_promos::DemoPromos::default();
    let mut snowstorm = super::snowstorm::DemoSnowstorm::default();
    loop {
        match out.peer.receive().await? {
            Received::Data(data) => deframer.push(&data),
            Received::Nothing => {}
            Received::Closed => return Ok(()),
        }
        while let Some(frame) = deframer.next_frame().map_err(|e| e.to_string())? {
            let Some(name) = protocol.composer_name(frame.id) else {
                continue;
            };
            if garden.handle(&mut out, &mut room, name, &mut frame.reader())? {
                continue;
            }
            let mut r = frame.reader();
            match name {
                "SSOTicket" => {
                    if let Some(reason) = landing.refusal {
                        return out.send("DisconnectReason", |w| {
                            w.int(reason);
                        });
                    }
                    out.send("AuthenticationOK", |w| {
                        w.int(1);
                        landing.newcomers.actions().write(w);
                        w.int(1);
                    })?;
                    out.send("UserObject", |w| {
                        w.int(1).str("Demo").str("hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62").str("M").str("").str("Demo");
                        w.bool(false).int(0).int(3).int(3).bool(false).str("").bool(true).bool(landing.newcomers.is_locked());
                        w.bool(false).str("").int(1).int(3);
                    })?;
                    out.send("UserRights", |w| {
                        w.int(catalog.club.level()).int(1).bool(false);
                    })?;
                    out.send("AvailabilityStatus", |w| {
                        w.bool(true).bool(false).bool(true);
                    })?;
                    out.send("NoobnessLevel", |w| {
                        w.int(landing.newcomers.level());
                    })?;
                    out.send("IsFirstLoginOfDay", |w| {
                        w.bool(true);
                    })?;
                    out.send("NavigatorSettings", |w| {
                        w.int(1).int(landing.room_to_enter());
                    })?;
                    achievements::send_score(&mut out)?;
                    notices::send_topics(&mut out)?;
                    out.send("UnseenItems", |w| {
                        w.int(3).int(1).int(2).int(5001).int(5006).int(4).int(1).int(103).int(7).int(2).int(4211).int(4212);
                    })?;
                    DemoClothing::send_owned_sets(&mut out)?;
                    DemoEffects::send_login(&mut out)?;
                    habbicons.send_login(&mut out)?;
                    catalog.builders.send_login(&mut out)?;
                    names.send_login(&mut out)?;
                    super::account::DemoAccount::enter(&mut out)?;
                    landing.newcomers.send_login(&mut out)?;
                    progression.send_login(&mut out)?;
                    invitations.send_login(&mut out)?;
                    campaigns.send_login(&mut out)?;
                    presents.send_login(&mut out)?;
                    if room.moderator {
                        moderation.promote(&mut out)?;
                    }
                }
                name if newcomers::HANDLED.contains(&name) => landing.newcomers.handle(&mut out, name, &mut r)?,
                name if super::names::HANDLED.contains(&name) => names.handle(&mut out, name, &mut r)?,
                "GetBadgeLeaderboard" => super::leaderboard::handle(&mut out, &mut r)?,
                super::variable_leaderboard::REQUEST => variable_leaderboard.handle(&mut out, &mut r, room.overlays)?,
                name if progression::HANDLED.contains(&name) => progression.handle(&mut out, name, &mut r)?,
                name if forums::HANDLED.contains(&name) => forums.handle(&mut out, name, &mut r)?,
                name if earnings::HANDLED.contains(&name) => earnings.handle(&mut out, name, &mut r)?,
                name if super::club::HANDLED.contains(&name) => catalog.club.handle(&mut out, &mut room, name, &mut r)?,
                name if clothing::HANDLED.contains(&name) => clothing.handle(&mut out, name, &mut r)?,
                name if effects::HANDLED.contains(&name) => DemoEffects::handle(&mut out, name, &mut r)?,
                name if floor_plan::HANDLED.contains(&name) => floor_plan.handle(&mut out, &mut room, name, &mut r)?,
                name if super::recycler::HANDLED.contains(&name) => recycler.handle(&mut out, &room.stock, name, &mut r)?,
                name if super::collectibles::HANDLED.contains(&name) => collectibles.handle(&mut out, name, &mut r)?,
                name if campaigns::HANDLED.contains(&name) => campaigns.handle(&mut out, name, &mut r)?,
                name if camera::HANDLED.contains(&name) => camera.handle(&mut out, &mut room, name, &mut r)?,
                name if super::help::HANDLED.contains(&name) => help.handle(&mut out, name, &mut r)?,
                "CallForHelp" => notices::call_for_help(&mut out, &mut r)?,
                "CallForHelpFromIM" => notices::call_for_help_from_im(&mut out, &mut r)?,
                name if cinematics::COMPOSERS.contains(&name) => cinematics::handle(&mut out, name, &mut r)?,
                name if moderation::HANDLED.contains(&name) => moderation.handle(&mut out, name, &mut r)?,
                name if DemoMessenger::handles(name) => messenger.handle(&mut out, name, &mut r)?,
                name if DemoHabbicons::handles(name) => habbicons.handle(&mut out, name, &mut r)?,
                name if super::catalog_widgets::handles(name) => super::catalog_widgets::handle(&mut out, name, &mut r)?,
                name if super::furni_by_room::DemoFurniRooms::handles(name) => furni_rooms.handle(&mut out, name, &mut r)?,
                name if DemoTrading::handles(name) => trading.handle(&mut out, &mut room, name, &mut r)?,
                name if super::chests::HANDLED.contains(&name) => chests.handle(&mut out, &mut room, name, &mut r)?,
                name if DemoWiredTrade::handles(name) => wired_trade.handle(&mut out, &mut room, name, &mut r)?,
                name if super::wired_link::HANDLED.contains(&name) => wired_link.handle(&mut out, name, &mut r)?,
                name if DemoMarketplace::handles(name) => marketplace.handle(&mut out, &mut room, &mut catalog, name, &mut r)?,
                name if super::presents::HANDLED.contains(&name) => presents.handle(&mut out, &mut room, name, &mut r)?,
                name if super::furni_dialogs::HANDLED.contains(&name) => dialogs.handle(&mut out, &mut room, name, &mut r)?,
                super::signals::RENT_REQUEST => DemoRoom::offer_rent(&mut out, &mut r)?,
                name if super::furni_activities::HANDLED.contains(&name) => activities.handle(&mut out, &mut room, name, &mut r)?,
                name if stickies::HANDLED.contains(&name) => stickies.handle(&mut out, &mut room, name, &mut r)?,
                name if room_widgets::HANDLED.contains(&name) => room_widgets.handle(&mut out, name, &mut r)?,
                name if room_owner::HANDLED.contains(&name) => room_owner.handle(&mut out, name, &mut r)?,
                name if super::snowstorm::HANDLED.contains(&name) => snowstorm.handle(&mut out, name, &mut r)?,
                name if room_settings::HANDLED.contains(&name) => room_settings.handle(&mut out, name, &mut r, FRIENDS)?,
                "GetCreditsInfo" => {
                    catalog.send_balance(&mut out)?;
                    out.send("ActivityPoints", |w| {
                        w.int(2).int(0).int(250).int(5).int(42);
                    })?;
                }
                "NewNavigatorInit" => navigator::init(&mut out)?,
                "CreateFlat" => navigator::create_flat(&mut out, &r.string().unwrap_or_default())?,
                "ForwardToSomeRoom" | "VisitUser" => navigator::forward_to_some_room(&mut out)?,
                "GetNextTargetedOffer" => navigator::targeted_offer(&mut out)?,
                "NavigatorAddSavedSearch" => {
                    let (code, filter) = (r.string().unwrap_or_default(), r.string().unwrap_or_default());
                    saved.add(&mut out, code, filter)?;
                }
                "NavigatorDeleteSavedSearch" => saved.delete(&mut out, r.int().unwrap_or(0))?,
                "NewNavigatorSearch" => {
                    let (code, filter) = (r.string().unwrap_or_default(), r.string().unwrap_or_default());
                    saved.search(&mut out, &code, &filter)?;
                }
                "NavigatorSetSearchCodeViewMode" => saved.set_view_mode(r.string().unwrap_or_default(), r.int().unwrap_or(0)),
                "GetGuestRoom" => {
                    let (id, enter, forward) = (r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0));
                    navigator::guest_room_result(&mut out, id, enter == 1, forward == 1)?;
                }
                "GetCurrentTimingCode" => {
                    let scheduling = r.string().unwrap_or_default();
                    let code = landing::timing_code(&scheduling, &landing::now());
                    out.send("CurrentTimingCode", |w| {
                        w.str(&scheduling).str(&code);
                    })?;
                }
                "GetSecondsUntil" => landing::seconds_until(&mut out, &r.string().unwrap_or_default())?,
                "GetBonusRareInfo" => landing::bonus_rare(&mut out)?,
                name if super::landing_promos::HANDLED.contains(&name) => promos.handle(&mut out, name, &mut r)?,
                name if super::talents::HANDLED.contains(&name) => super::talents::handle(&mut out, name, &mut r)?,
                "ActivateQuest" if landing.stay_in_hotel_view => promos.accept(&mut out)?,
                "GetQuests" => quests.send_list(&mut out)?,
                "AcceptQuest" | "ActivateQuest" => quests.accept(&mut out, r.int().unwrap_or(0))?,
                "RejectQuest" => quests.reject(&mut out, r.int().unwrap_or(0))?,
                "OpenQuestTracker" => quests.open_tracker(&mut out)?,
                name if super::account::HANDLED.contains(&name) => account.handle(&mut out, name, &mut r)?,
                name if groups::HANDLED.contains(&name) => groups.handle(&mut out, name, &mut r)?,
                name if group_invitations::HANDLED.contains(&name) => invitations.handle(&mut out, name, &mut r, &mut groups)?,
                name if super::group_manage::HANDLED.contains(&name) => groups.manage(&mut out, name, &mut r)?,
                name if profiles::HANDLED.contains(&name) => profiles.handle(&mut out, name, &mut r, &groups)?,
                "GetBadges" => badges.send_owned(&mut out)?,
                "GetSelectedBadges" => badges.send_selected(&mut out, r.int().unwrap_or(0))?,
                "GetRelationshipStatusInfo" => badges.send_relationships(&mut out, r.int().unwrap_or(0))?,
                "GetAchievements" => achievements::send_all(&mut out)?,
                "SetActivatedBadges" => badges.wear(&mut out, parse_activated_badges(&mut r).unwrap_or_default())?,
                "GetCatalogIndex" if room.shop_silence > 0 => room.shop_silence -= 1,
                "GetCatalogIndex" => match r.string().unwrap_or_default().as_str() {
                    super::builders_club::CATALOG_TYPE => catalog.builders.send_index(&mut out)?,
                    _ => catalog.send_index(&mut out)?,
                },
                "GetCatalogPage" => {
                    let (page, offer) = (r.int().unwrap_or(-1), r.int().unwrap_or(-1));
                    match r.string().unwrap_or_default().as_str() {
                        super::builders_club::CATALOG_TYPE => catalog.builders.send_page(&mut out, page, offer)?,
                        _ => catalog.send_page(&mut out, page, offer)?,
                    }
                }
                name if super::builders_club::HANDLED.contains(&name) => catalog.builders.handle(&mut out, &mut room, name, &mut r)?,
                "GetGiftWrappingConfiguration" => catalog.send_wrapping(&mut out)?,
                "GetBundleDiscountRuleset" => catalog.send_ruleset(&mut out)?,
                "PurchaseFromCatalogAsGift" => {
                    if let Ok(gift) = GiftPurchase::parse(&mut r) {
                        let names: Vec<&str> = FRIENDS.iter().map(|f| f.1).collect();
                        catalog.purchase_gift(&mut out, &gift, &names)?;
                    }
                }
                "RedeemVoucher" => catalog.redeem(&mut out, &r.string().unwrap_or_default())?,
                "GetProductOffer" => catalog.send_offer(&mut out, r.int().unwrap_or(-1))?,
                "GetUserEventCats" => out.send("UserEventCats", |w| write_event_categories(w, &room_ads::categories()))?,
                "GetRoomAdPurchaseInfo" => out.send("RoomAdPurchaseInfo", |w| room_ads::purchase_info().write(w))?,
                "PurchaseRoomAd" => {
                    if let Ok(ad) = PurchaseRoomAd::parse(&mut r) {
                        catalog.purchase(&mut out, &mut room, ad.page_id, ad.offer_id, 1)?;
                        room_ads::publish(&mut out, &ad)?;
                    }
                }
                "PurchaseFromCatalog" => {
                    let (page, offer, _, amount) =
                        (r.int().unwrap_or(-1), r.int().unwrap_or(-1), r.string().unwrap_or_default(), r.int().unwrap_or(1));
                    catalog.purchase(&mut out, &mut room, page, offer, amount)?;
                }
                "RequestFurniInventory" | "RequestFurniInventoryWhenNotInRoom" => room.send_inventory(&mut out)?,
                "GetPetInventory" => pets.send_pets(&mut out)?,
                "GetBotInventory" => pets.send_bots(&mut out)?,
                "PlacePet" => {
                    let (id, x, y) = (r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0));
                    pets.place_pet(&mut out, id, (x, y))?;
                }
                "PlaceBot" => pets.place_bot(&mut out, r.int().unwrap_or(0))?,
                "GetPetInfo" => super::pets::pet_info(&mut out, r.int().unwrap_or(0))?,
                "GetPetCommands" => super::pets::pet_commands(&mut out, r.int().unwrap_or(0))?,
                "RespectPet" => super::pets::respect(&mut out, r.int().unwrap_or(0))?,
                "MountPet" => {
                    let (id, mount) = (r.int().unwrap_or(0), r.bool().unwrap_or(false));
                    super::pets::mount(&mut out, id, mount)?;
                }
                "MoveWallItem" => {
                    let (id, location) = (r.int().unwrap_or(0), r.string().unwrap_or_default());
                    room.move_wall_item(&mut out, id, &location)?;
                }
                "PlaceObject" => room.place_from_stock(&mut out, &r.string().unwrap_or_default())?,
                "OpenFlatConnection" => {
                    let id = r.int().unwrap_or(0);
                    match navigator::entry(id) {
                        navigator::Entry::Full => {
                            out.send("CantConnect", |w| {
                                w.int(proto::messages::CANT_CONNECT_FULL);
                            })?;
                            continue;
                        }
                        navigator::Entry::Doorbell => {
                            out.send("Doorbell", |w| {
                                w.str("");
                            })?;
                            continue;
                        }
                        navigator::Entry::Locked if r.string().unwrap_or_default() != room_owner::PASSWORD => {
                            room_owner::wrong_password(&mut out)?;
                            continue;
                        }
                        navigator::Entry::Enter | navigator::Entry::Locked => {}
                    }
                    if room.spectator {
                        room_widgets::spectate(&mut out)?;
                    }
                    room.enter(&mut out)?;
                    rehearsal.enter_room();
                    if !room.quiet {
                        avatar_actions.enter(&mut out)?;
                        variable_fx.enter(&mut out)?;
                    }
                    floor_plan.enter_room(&mut out)?;
                    garden.enter(&mut out)?;
                    out.send("RoomEntryInfo", |w| {
                        w.int(id).bool(navigator::owns(id) && room.guest == super::furni_dialogs::Guest::Owner);
                    })?;
                    room.ring_doorbell(&mut out)?;
                    room_owner.enter(&mut out, id, navigator::owns(id))?;
                    room_owner::send_event(&mut out, id, "Pixel party", "Bring your best hat and dance until the lights go out.")?;
                }
                "AvatarExpression" => {
                    let kind = r.int().unwrap_or(0);
                    match kind {
                        signals::SIX_SEVEN => signals::six_seven(&mut out, 0)?,
                        _ => out.send("Expression", |w| {
                            w.int(0).int(kind);
                        })?,
                    }
                }
                "ChangePosture" => room.set_posture(&mut out, r.int().unwrap_or(0) == 1)?,
                "Sign" => room.show_sign(&mut out, r.int().unwrap_or(0))?,
                "LookTo" | "DragRotateAvatar" => {
                    let (x, y) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
                    room.look_at(&mut out, x, y)?;
                }
                "Dance" => {
                    let style = r.int().unwrap_or(0);
                    out.send("Dance", |w| {
                        w.int(0).int(style);
                    })?;
                }
                "ThrowDice" | "DiceOff" => room.use_furni(&mut out, r.int().unwrap_or(0))?,
                "UseFurniture" => {
                    let id = r.int().unwrap_or(0);
                    if room.jukebox == Some(id) {
                        music.use_jukebox(&mut out, &mut room, id, r.int().unwrap_or(-1))?;
                    } else if chests.is_chest(id) {
                        out.send("OpenChest", |w| {
                            w.int(id);
                        })?;
                    } else if !presents.use_furni(&mut out, id)? && !dialogs.use_furni(&mut out, &room, id)? && !activities.use_furni(&mut out, &room, id)? && !room.wired.use_furni(&mut out, id)? {
                        room.use_furni(&mut out, id)?;
                    }
                }
                "SetFurnitureLabelData" => {
                    let (_, text) = (r.int().unwrap_or(0), r.string().unwrap_or_default());
                    room.update_label(&mut out, |l| l.text = text)?;
                }
                "SetFurnitureLabelSettings" => {
                    let (_, color, visibility, always_open) = (r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0), r.bool().unwrap_or(false));
                    room.update_label(&mut out, |l| {
                        l.bubble_color = color;
                        l.visibility = visibility;
                        l.always_open = always_open;
                    })?;
                }
                "WiredClickUser" => {
                    let index = r.int().unwrap_or(-1);
                    let response = super::wired_context_menu::click_user(index);
                    out.send("WiredClickUserResponse", |w| response.write(w))?;
                }
                "WiredUiGetConfiguration" => {
                    if let Some(config) = room.wired_ui_config.as_ref().filter(|c| c.furni_id == r.int().unwrap_or(0)) {
                        out.send("WiredUiConfiguration", |w| config.write(w))?;
                    }
                }
                "WiredUiSaveConfiguration" => {
                    if let Ok(config) = proto::messages::WiredUiConfiguration::parse(&mut r) {
                        let result = proto::messages::WiredUiSaveConfigurationResult { furni_id: config.furni_id, error_code: 0 };
                        room.wired_ui_config = Some(config);
                        out.send("WiredUiSaveConfigurationResult", |w| result.write(w))?;
                    }
                }
                "ClickFurni" => {
                    if let Some(menu) = super::wired_context_menu::click_furni(r.int().unwrap_or(0)) {
                        out.send("WiredFurniContextMenu", |w| menu.write(w))?;
                    }
                }
                "Open" => {
                    room.wired.use_furni(&mut out, r.int().unwrap_or(0))?;
                }
                "UpdateTrigger" | "UpdateAction" | "UpdateCondition" | "UpdateAddon" | "UpdateSelector" | "UpdateVariable" => {
                    room.wired.update(&mut out, name, &mut r)?;
                }
                "MoveObject" => {
                    let (id, x, y, dir) = (r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0));
                    room.move_furni(&mut out, id, x, y, dir)?;
                }
                "PickupObject" => {
                    let (_, id) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
                    room.pickup(&mut out, id)?;
                }
                "MoveAvatar" => {
                    let (x, y) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
                    room.walk_to(x, y);
                }
                "StartTyping" | "CancelTyping" => avatar_actions.own_typing(&mut out, name == "StartTyping")?,
                "Whisper" => {
                    let line = r.string().unwrap_or_default();
                    let text = line.split_once(' ').map_or("", |(_, text)| text);
                    out.send("Whisper", |w| {
                        w.int(0).str(text).int(0).int(0).int(0).int(0);
                    })?;
                }
                "Chat" | "Shout" => {
                    let text = r.string().unwrap_or_default();
                    let event = if name == "Shout" { "Shout" } else { "Chat" };
                    out.send(event, |w| {
                        w.int(0).str(&text).int(0).int(0).int(0).int(0);
                    })?;
                    if !garden.command(&mut out, &text)? && !progression.command(&mut out, &text)? && !campaigns.command(&mut out, &text)? && !collectibles.command(&mut out, &text)? && !recycler.command(&text) && !messenger.command(&mut out, &text)? && !profiles.command(&mut out, &text)? && !super::club::command(&mut out, &text)? && !DemoEffects::command(&mut out, &text)? && !notices::command(&mut out, &text)? && !help.command(&mut out, &text)? && !moderation.command(&mut out, &text)? && !cinematics::command(&mut out, &text)? && !wired_menu.command(&mut out, &text)? && !wired_trade.command(&mut out, &room, &text)? && !trading.command(&mut out, &room, &text)? && !wired_link.command(&mut out, &text)? && !super::room_selectors::command(&mut out, &text)? && !super::furni_dialogs::DemoFurniDialogs::command(&mut out, &text)? && !super::furni_activities::DemoFurniActivities::command(&mut out, &text)? && !room.signal(&mut out, &text)? && !room_widgets.command(&mut out, &text)? && !invitations.command(&mut out, &text)? && !room_owner.command(&mut out, &text)? && room.reply(&text, &mut out)? == Understood::No {
                        cues.refuse(Refusal::Command(text));
                    }
                }
                n if DemoMusic::handles(n) => music.reply(&mut out, n, &mut r)?,
                n if super::wired_contracts::DemoContracts::handles(n) => room.wired.contracts.reply(&mut out, n, &mut r)?,
                n if DemoWiredMenu::handles(n) => {
                    if n == "WiredSetObjectVariableValue" {
                        room.obey_the_wired(&mut out, &mut r.clone())?;
                    }
                    wired_menu.reply(&mut out, n, &mut r)?;
                }
                _ => {}
            }
        }
        while let Some(line) = cues.next() {
            let Some((cue, words)) = rehearsal::find(&line) else { continue };
            let mut stage = Stage {
                room: &mut room,
                messenger: &mut messenger,
                trading: &mut trading,
                progression: &mut progression,
                catalog: &mut catalog,
                widgets: &mut room_widgets,
            };
            if let Err(e) = rehearsal.play(&mut out, &mut stage, cue, words) {
                cues.refuse(Refusal::Cue(format!("{}: {e}", cue.name())));
            }
        }
        snowstorm.tick(&mut out, Instant::now())?;
        if last_tick.elapsed() >= TICK {
            last_tick = Instant::now();
            room.tick(&mut out)?;
            if room.quiet {
                continue;
            }
            catalog.raffle.tick(&mut out)?;
            avatar_actions.tick(&mut out)?;
            quests.tick(&mut out)?;
            variable_fx.tick(&mut out)?;
            variable_leaderboard.tick(&mut out)?;
        }
    }
}
