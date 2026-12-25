use proto::messages::{DoorMode, GuestRoom, RoomAd};

use super::room::Sink;

const CAMERA_PERK: &str = "CAMERA";
const THUMBNAIL_PERK: &str = "NAVIGATOR_ROOM_THUMBNAIL_CAMERA";
const NO_THUMBNAIL: i32 = 4;
const ROWS: i32 = 0;
const TILES: i32 = 1;
const SENT_CLOSED: &str = "bc-lobbies";
const TOP_LEVEL: [&str; 4] = ["official_view", "hotel_view", "roomads_view", "myworld_view"];
const OWNER: (i32, &str) = (1, "Demo");

struct Listing {
    id: i32,
    name: &'static str,
    owner: (i32, &'static str),
    door: DoorMode,
    users: i32,
    max: i32,
    tags: &'static [&'static str],
}

const ROOMS: [Listing; 8] = [
    Listing { id: 1, name: "Demo room", owner: OWNER, door: DoorMode::Open, users: 3, max: 25, tags: &["rust", "demo"] },
    Listing { id: 2, name: "Rooftop lounge", owner: (2, "Alma"), door: DoorMode::Open, users: 14, max: 25, tags: &["chill"] },
    Listing { id: 3, name: "Pixel cafe", owner: (3, "Nico"), door: DoorMode::Doorbell, users: 24, max: 25, tags: &["cafe"] },
    Listing { id: 4, name: "Quiet library", owner: (4, "Vera"), door: DoorMode::Password, users: 0, max: 10, tags: &["books"] },
    Listing { id: 5, name: "Dance floor", owner: (2, "Alma"), door: DoorMode::Open, users: 9, max: 50, tags: &["music", "dance"] },
    Listing { id: 6, name: "Crowded plaza", owner: (3, "Nico"), door: DoorMode::Open, users: 25, max: 25, tags: &["plaza"] },
    Listing {
        id: 7,
        name: "          ☛ Invented flag hunt",
        owner: (3, "Nico"),
        door: DoorMode::Open,
        users: 2,
        max: 25,
        tags: &["games"],
    },
    Listing {
        id: 8,
        name: "*-_⭐ LEVEL 1 OF THE INVENTED MAZE ⭐",
        owner: (4, "Vera"),
        door: DoorMode::Open,
        users: 1,
        max: 25,
        tags: &["games"],
    },
];

const EVENT_ROOM: i32 = 3;

fn event() -> RoomAd {
    RoomAd { name: "Latte contest".into(), description: "Draw the best foam and win an invented cup.".into(), expires_in_min: 95 }
}

fn guest_room(l: &Listing) -> GuestRoom {
    GuestRoom {
        id: l.id,
        name: l.name.into(),
        owner_id: l.owner.0,
        owner_name: l.owner.1.into(),
        door: l.door,
        users: l.users,
        max_users: l.max,
        description: format!("{} by {}", l.name, l.owner.1),
        trade_mode: 2,
        score: l.users,
        ranking: 0,
        category: 1,
        tags: l.tags.iter().map(|t| t.to_string()).collect(),
        thumbnail: None,
        group: super::groups::room_group(l.id),
        ad: (l.id == EVENT_ROOM).then(event),
        show_owner: true,
        allow_pets: false,
    }
}

fn matches(l: &Listing, filter: &str) -> bool {
    let filter = filter.to_lowercase();
    let (field, needle) = filter.split_once(':').unwrap_or(("", filter.as_str()));
    match field {
        "owner" => l.owner.1.to_lowercase().contains(needle),
        "roomname" => l.name.to_lowercase().contains(needle),
        "tag" => l.tags.iter().any(|t| t.contains(needle)),
        _ => l.name.to_lowercase().contains(needle) || l.owner.1.to_lowercase().contains(needle),
    }
}

pub fn has_thumbnail(id: i32) -> bool {
    id != NO_THUMBNAIL && ROOMS.iter().any(|l| l.id == id)
}

const CATEGORIES: [&str; 12] = [
    "category__BC",
    "category__GLOBAL CHAT & DISCUSSION",
    "category__GLOBAL EVENTS",
    "category__global_building",
    "category__global_chat",
    "category__global_events",
    "category__global_fansites",
    "category__global_games",
    "category__global_help",
    "category__global_life",
    "category__global_official",
    "category__global_trade",
];

fn default_view_mode(block: &str) -> i32 {
    if block == "official-root" { TILES } else { ROWS }
}

fn blocks(code: &str) -> Vec<(&'static str, Vec<&'static Listing>)> {
    let all = || ROOMS.iter().collect::<Vec<_>>();
    match code {
        "myworld_view" => vec![("my", ROOMS.iter().filter(|l| l.owner == OWNER).collect()), ("favorites", Vec::new())],
        "official_view" => vec![("official-root", ROOMS.iter().take(2).collect()), (SENT_CLOSED, ROOMS.iter().skip(2).take(3).collect())],
        "roomads_view" => vec![("roomads", ROOMS.iter().filter(|l| l.id == EVENT_ROOM).collect())],
        _ => {
            let mut popular = all();
            popular.sort_by_key(|l| -l.users);
            let quiet = CATEGORIES.iter().zip((0..ROOMS.len()).cycle()).map(|(name, first)| (*name, ROOMS.iter().skip(first).collect()));
            std::iter::once(("popular", popular)).chain(quiet.filter(|_| code == "hotel_view")).collect()
        }
    }
}

pub fn init(out: &mut impl Sink) -> Result<(), String> {
    out.send("PerkAllowances", |w| {
        w.int(4).str(THUMBNAIL_PERK).str("").bool(true).str(CAMERA_PERK).str("").bool(true);
        w.str("USE_GUIDE_TOOL").str("").bool(true).str("JUDGE_CHAT_REVIEWS").str("").bool(true);
    })?;
    out.send("NavigatorMetaData", |w| {
        w.int(TOP_LEVEL.len() as i32);
        for code in TOP_LEVEL {
            w.str(code).int(0);
        }
    })?;
    out.send("NavigatorCollapsedCategories", |w| {
        w.int(CATEGORIES.len() as i32);
        for name in CATEGORIES {
            w.str(name);
        }
    })?;
    out.send("NavigatorSavedSearches", |w| {
        w.int(0);
    })
}

const CREATED_ROOM: i32 = 6;
const RANDOM_ROOM: i32 = 2;

pub fn create_flat(out: &mut impl Sink, name: &str) -> Result<(), String> {
    out.send("FlatCreated", |w| {
        w.int(CREATED_ROOM).str(name);
    })
}

pub fn forward_to_some_room(out: &mut impl Sink) -> Result<(), String> {
    out.send("RoomForward", |w| {
        w.int(RANDOM_ROOM);
    })
}

pub fn targeted_offer(out: &mut impl Sink) -> Result<(), String> {
    let offer = proto::messages::TargetedOfferData {
        tracking_state: 4,
        id: 1,
        identifier: "demo_offer".into(),
        product_code: "demo_bundle".into(),
        price_in_credits: 25,
        price_in_activity_points: 5,
        activity_point_type: 5,
        purchase_limit: 3,
        seconds_to_expiration: 2 * 3600 + 1800,
        title: "Demo bundle".into(),
        description: "An invented offer from the demo hotel.".into(),
        image_url: String::new(),
        icon_image_url: String::new(),
        kind: 1,
        sub_product_codes: Vec::new(),
    };
    out.send("TargetedOffer", |w| offer.write(w))
}

pub enum Entry {
    Enter,
    Doorbell,
    Locked,
    Full,
}

pub fn entry(id: i32) -> Entry {
    match ROOMS.iter().find(|l| l.id == id) {
        Some(l) if l.users >= l.max => Entry::Full,
        Some(l) if l.door == DoorMode::Doorbell && l.owner != OWNER => Entry::Doorbell,
        Some(l) if l.door == DoorMode::Password && l.owner != OWNER => Entry::Locked,
        _ => Entry::Enter,
    }
}

pub fn owns(id: i32) -> bool {
    ROOMS.iter().any(|l| l.id == id && l.owner == OWNER)
}

pub fn guest_room_result(out: &mut impl Sink, id: i32, enter: bool, forward: bool) -> Result<(), String> {
    let Some(listing) = ROOMS.iter().find(|l| l.id == id) else { return Ok(()) };
    out.send("GetGuestRoomResult", |w| {
        w.bool(enter);
        guest_room(listing).write(w);
        w.bool(forward).bool(false).bool(false).bool(false).int(0).int(0).int(0).bool(true).int(1).bool(false);
    })
}

#[derive(Default)]
pub struct DemoNavigator {
    next: i32,
    items: Vec<(i32, String, String)>,
    view_modes: Vec<(String, i32)>,
}

impl DemoNavigator {
    pub fn add(&mut self, out: &mut impl Sink, code: String, filter: String) -> Result<(), String> {
        self.next += 1;
        self.items.push((self.next, code, filter));
        self.send(out)
    }

    pub fn delete(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        self.items.retain(|(i, _, _)| *i != id);
        self.send(out)
    }

    pub fn set_view_mode(&mut self, code: String, mode: i32) {
        self.view_modes.retain(|(c, _)| *c != code);
        self.view_modes.push((code, mode));
    }

    fn view_mode(&self, block: &str) -> i32 {
        self.view_modes.iter().find(|(c, _)| c == block).map_or_else(|| default_view_mode(block), |(_, m)| *m)
    }

    pub fn search(&self, out: &mut impl Sink, code: &str, filter: &str) -> Result<(), String> {
        let found: Vec<(&str, Vec<&Listing>)> =
            blocks(code).into_iter().map(|(name, rooms)| (name, rooms.into_iter().filter(|l| matches(l, filter)).collect())).collect();
        out.send("NavigatorSearchResultBlocks", |w| {
            w.str(code).str(filter).int(found.len() as i32);
            for (name, rooms) in &found {
                w.str(name).str("").int(0).bool(*name == SENT_CLOSED).int(self.view_mode(name)).int(rooms.len() as i32);
                for l in rooms {
                    guest_room(l).write(w);
                }
            }
        })
    }

    fn send(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("NavigatorSavedSearches", |w| {
            w.int(self.items.len() as i32);
            for (id, code, filter) in &self.items {
                w.int(*id).str(code).str(filter).str("");
            }
        })
    }
}
