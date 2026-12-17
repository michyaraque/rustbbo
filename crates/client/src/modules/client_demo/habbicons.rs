use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, OnceLock};

use assets::fetch::Http;
use assets::image::{Rgba, decode_png};
use proto::messages::{HabbiconCollection, HabbiconData, HabbiconShopData, HabbiconState, RoomUseHabbicon, UserHabbicon, UserHabbicons};
use proto::wire::Reader;

use super::room::Sink;

const OWN_INDEX: i32 = 0;
const CELL: u32 = 40;
const ICON: u32 = 18;
const DIAMONDS: i32 = 5;
const BUNDLE: &str = "window-manager-com";
const HASH: &str = "demo";

pub const COMPOSERS: [&str; 9] = [
    "TriggerHabbicon",
    "BuyHabbicon",
    "BuyHabbiconCollection",
    "ClaimHabbicon",
    "FavoriteHabbicon",
    "UnfavoriteHabbicon",
    "GetHabbiconInfo",
    "GetHabbiconShopData",
    "GetUserHabbicons",
];

struct Icon {
    id: i32,
    name: &'static str,
    source: &'static str,
    crop: Option<(u32, u32, u32, u32)>,
    dir: i32,
}

const DUCK_SHEET: &str = "reward_track_tasks_use_habbicon.png";
const ICONS: [Icon; 8] = [
    Icon { id: 101, name: "duck_spinning", source: DUCK_SHEET, crop: Some((0, 0, 26, 25)), dir: 1 },
    Icon { id: 102, name: "demo_wave", source: DUCK_SHEET, crop: Some((0, 25, 26, 25)), dir: 0 },
    Icon { id: 103, name: "demo_note", source: "habbicons_sticky_note.png", crop: None, dir: -1 },
    Icon { id: 104, name: "demo_clip", source: "habbicons_clip.png", crop: None, dir: 0 },
    Icon { id: 105, name: "demo_box", source: "habbicons_habbicons_logo.png", crop: Some((13, 15, 40, 40)), dir: 0 },
    Icon { id: 106, name: "demo_star", source: "icon_habbicon_fav.png", crop: None, dir: 0 },
    Icon { id: 107, name: "demo_chat", source: "habbicons_habbicons_dm.png", crop: None, dir: 1 },
    Icon { id: 108, name: "demo_page", source: "habbicons_sticky_note2.png", crop: None, dir: 0 },
];
const COLLECTION_ICONS: [(i32, &str); 2] = [(1, "habbicons_submenu_icon_default.png"), (2, "habbicons_submenu_icon_owned.png")];
const ANIMATED: i32 = 102;

fn data(id: i32, collection: i32, state: HabbiconState, credits: i32, points: i32) -> HabbiconData {
    let name = ICONS.iter().find(|i| i.id == id).map_or("", |i| i.name);
    HabbiconData {
        habbicon_id: id,
        name: name.into(),
        collection_id: collection,
        state,
        price_credits: credits,
        price_activity_points: points,
        activity_point_type: DIAMONDS,
    }
}

pub struct DemoHabbicons {
    owned: Vec<UserHabbicon>,
    recent: Vec<i32>,
    shop: HabbiconShopData,
}

impl Default for DemoHabbicons {
    fn default() -> Self {
        let owned = |habbicon_id, state| UserHabbicon { habbicon_id, state };
        let shop = HabbiconShopData {
            collections: vec![
                HabbiconCollection {
                    collection_id: 1,
                    name: "demo_basics".into(),
                    completed: false,
                    reward_habbicon_id: 105,
                    reward_state: HabbiconState::Reward,
                    price_credits: 10,
                    price_activity_points: 0,
                    activity_point_type: DIAMONDS,
                    habbicons: vec![
                        data(101, 1, HabbiconState::Favourited, 3, 0),
                        data(102, 1, HabbiconState::Owned, 3, 0),
                        data(103, 1, HabbiconState::NotOwned, 4, 0),
                        data(104, 1, HabbiconState::Owned, 2, 0),
                    ],
                },
                HabbiconCollection {
                    collection_id: 2,
                    name: "demo_extras".into(),
                    completed: false,
                    reward_habbicon_id: 0,
                    reward_state: HabbiconState::NotOwned,
                    price_credits: 0,
                    price_activity_points: 8,
                    activity_point_type: DIAMONDS,
                    habbicons: vec![
                        data(106, 2, HabbiconState::Owned, 0, 3),
                        data(107, 2, HabbiconState::NotOwned, 2, 2),
                        data(108, 2, HabbiconState::NotOwned, 0, 4),
                    ],
                },
            ],
        };
        Self {
            owned: vec![
                owned(101, HabbiconState::Favourited),
                owned(102, HabbiconState::Owned),
                owned(104, HabbiconState::Owned),
                owned(106, HabbiconState::Owned),
            ],
            recent: vec![102, 101],
            shop,
        }
    }
}

impl DemoHabbicons {
    pub fn handles(name: &str) -> bool {
        COMPOSERS.contains(&name)
    }

    pub fn send_login(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("UserHabbicons", |w| UserHabbicons { habbicons: self.owned.clone(), recent: self.recent.clone() }.write(w))?;
        out.send("HabbiconShopData", |w| self.shop.write(w))
    }

    fn state(&self, id: i32) -> HabbiconState {
        self.owned.iter().find(|h| h.habbicon_id == id).map_or(HabbiconState::NotOwned, |h| h.state)
    }

    fn set_state(&mut self, out: &mut impl Sink, id: i32, state: HabbiconState) -> Result<(), String> {
        match self.owned.iter_mut().find(|h| h.habbicon_id == id) {
            Some(slot) => slot.state = state,
            None => self.owned.push(UserHabbicon { habbicon_id: id, state }),
        }
        for collection in &mut self.shop.collections {
            if collection.reward_habbicon_id == id {
                collection.reward_state = state;
            }
            for entry in collection.habbicons.iter_mut().filter(|h| h.habbicon_id == id) {
                entry.state = state;
            }
        }
        out.send("UserHabbiconStatusChanged", |w| UserHabbicon { habbicon_id: id, state }.write(w))
    }

    fn entry(&self, id: i32) -> Option<HabbiconData> {
        self.shop.collections.iter().flat_map(|c| &c.habbicons).find(|h| h.habbicon_id == id).cloned()
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let id = r.int().unwrap_or(0);
        match name {
            "TriggerHabbicon" if self.state(id).is_owned() => {
                self.recent.retain(|r| *r != id);
                self.recent.insert(0, id);
                out.send("RoomUseHabbicon", |w| RoomUseHabbicon { room_index: OWN_INDEX, habbicon_id: id }.write(w))
            }
            "FavoriteHabbicon" if self.state(id) == HabbiconState::Owned => self.set_state(out, id, HabbiconState::Favourited),
            "UnfavoriteHabbicon" if self.state(id) == HabbiconState::Favourited => self.set_state(out, id, HabbiconState::Owned),
            "ClaimHabbicon" if self.state(id) == HabbiconState::Claimable => {
                self.set_state(out, id, HabbiconState::Owned)?;
                out.send("PurchaseOK", |_| {})
            }
            "BuyHabbicon" if self.state(id) == HabbiconState::NotOwned && self.entry(id).is_some() => {
                self.set_state(out, id, HabbiconState::Owned)?;
                self.complete_collections(out)?;
                out.send("PurchaseOK", |_| {})
            }
            "BuyHabbiconCollection" => {
                let missing: Vec<i32> = self
                    .shop
                    .collections
                    .iter()
                    .filter(|c| c.collection_id == id)
                    .flat_map(|c| &c.habbicons)
                    .filter(|h| !self.state(h.habbicon_id).is_stored())
                    .map(|h| h.habbicon_id)
                    .collect();
                for habbicon in missing {
                    self.set_state(out, habbicon, HabbiconState::Owned)?;
                }
                self.complete_collections(out)?;
                out.send("PurchaseOK", |_| {})
            }
            "GetHabbiconInfo" => match self.entry(id) {
                Some(entry) => out.send("HabbiconInfo", |w| entry.write(w)),
                None => Ok(()),
            },
            "GetHabbiconShopData" => out.send("HabbiconShopData", |w| self.shop.write(w)),
            "GetUserHabbicons" => self.send_login(out),
            _ => Ok(()),
        }
    }

    fn complete_collections(&mut self, out: &mut impl Sink) -> Result<(), String> {
        let rewards: Vec<i32> = self
            .shop
            .collections
            .iter()
            .filter(|c| c.reward_habbicon_id > 0 && c.habbicons.iter().all(|h| self.state(h.habbicon_id).is_stored()))
            .filter(|c| !self.state(c.reward_habbicon_id).is_stored())
            .map(|c| c.reward_habbicon_id)
            .collect();
        for collection in &mut self.shop.collections {
            collection.completed = collection.habbicons.iter().all(|h| h.state.is_stored());
        }
        for reward in rewards {
            self.set_state(out, reward, HabbiconState::Claimable)?;
        }
        Ok(())
    }
}

struct Files {
    metadata: Vec<u8>,
    sheet: Vec<u8>,
    collections: Vec<u8>,
    animation: Vec<u8>,
}

fn crop(src: &Rgba, (x, y, w, h): (u32, u32, u32, u32)) -> Rgba {
    let mut pixels = vec![0; (w * h * 4) as usize];
    for row in 0..h.min(src.height.saturating_sub(y)) {
        let from = (((y + row) * src.width + x) * 4) as usize;
        let len = (w.min(src.width.saturating_sub(x)) * 4) as usize;
        pixels[(row * w * 4) as usize..(row * w * 4) as usize + len].copy_from_slice(&src.pixels[from..from + len]);
    }
    Rgba { width: w, height: h, pixels }
}

fn paste(sheet: &mut Rgba, image: &Rgba, at: (u32, u32), cell: u32) {
    let (ox, oy) = (at.0 + cell.saturating_sub(image.width) / 2, at.1 + cell.saturating_sub(image.height) / 2);
    for y in 0..image.height.min(cell) {
        for x in 0..image.width.min(cell) {
            let (from, to) = (((y * image.width + x) * 4) as usize, (((oy + y) * sheet.width + ox + x) * 4) as usize);
            sheet.pixels[to..to + 4].copy_from_slice(&image.pixels[from..from + 4]);
        }
    }
}

fn encode(image: &Rgba) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&image.pixels);
        }
    }
    out
}

fn metadata() -> String {
    let entries: Vec<String> = ICONS
        .iter()
        .enumerate()
        .map(|(i, icon)| {
            let base = format!(r#""id":{},"name":"{}","x":{},"y":0,"width":{CELL},"height":{CELL},"dir":{}"#, icon.id, icon.name, i as u32 * CELL, icon.dir);
            if icon.id == ANIMATED {
                format!(
                    r#"{{{base},"frameCount":2,"loop":true,"frameData":[{{"id":0,"x":0,"y":0,"width":26,"height":25}},{{"id":1,"x":0,"y":25,"width":26,"height":25}}],"animation":{{"playbackSpeed":1,"steps":[{{"sourceFrame":0,"durationMs":400}},{{"sourceFrame":1,"durationMs":400}}]}}}}"#
                )
            } else {
                format!("{{{base}}}")
            }
        })
        .collect();
    let icons: Vec<String> =
        COLLECTION_ICONS.iter().enumerate().map(|(i, (id, _))| format!(r#"{{"id":{id},"x":{},"y":0,"width":{ICON},"height":{ICON}}}"#, i as u32 * ICON)).collect();
    format!(r#"{{"habbicons":[{}],"collectionIcons":[{}]}}"#, entries.join(","), icons.join(","))
}

fn build(http: &Http, base: &str) -> Option<Files> {
    let bundle = crate::content::Bundle::load(http, base, BUNDLE).ok()?;
    let fetch = |file: &str| bundle.url(file.rsplit_once('.').map_or(file, |(stem, _)| stem)).and_then(|u| http.get(&u).ok());
    let image = |file: &str| fetch(file).and_then(|b| decode_png(&b).ok());
    let mut sheet = Rgba { width: CELL * ICONS.len() as u32, height: CELL, pixels: vec![0; (CELL * CELL * 4) as usize * ICONS.len()] };
    for (i, icon) in ICONS.iter().enumerate() {
        let source = image(icon.source)?;
        let picture = match icon.crop {
            Some(rect) => crop(&source, rect),
            None => source,
        };
        paste(&mut sheet, &picture, (i as u32 * CELL, 0), CELL);
    }
    let mut collections =
        Rgba { width: ICON * COLLECTION_ICONS.len() as u32, height: ICON, pixels: vec![0; (ICON * ICON * 4) as usize * COLLECTION_ICONS.len()] };
    for (i, (_, file)) in COLLECTION_ICONS.iter().enumerate() {
        paste(&mut collections, &image(file)?, (i as u32 * ICON, 0), ICON);
    }
    Some(Files { metadata: metadata().into_bytes(), sheet: encode(&sheet), collections: encode(&collections), animation: fetch(DUCK_SHEET)?.to_vec() })
}

fn respond(mut stream: TcpStream, files: &OnceLock<Option<Files>>, http: &Http, base: &str) {
    let mut line = String::new();
    if BufReader::new(&stream).read_line(&mut line).is_err() {
        return;
    }
    let path = line.split_whitespace().nth(1).unwrap_or_default();
    let file = path.rsplit_once(&format!("/{HASH}/")).map(|(_, f)| f).unwrap_or_default();
    let files = files.get_or_init(|| build(http, base));
    let body = files.as_ref().and_then(|f| match file {
        "habbicons.json" => Some((&f.metadata, "application/json")),
        "habbicons_spritesheet.png" => Some((&f.sheet, "image/png")),
        "collection_icons_spritesheet.png" => Some((&f.collections, "image/png")),
        _ if file == format!("animation/{ANIMATED}.png") => Some((&f.animation, "image/png")),
        _ => None,
    });
    let _ = match body {
        Some((bytes, kind)) => {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
            stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(bytes))
        }
        None => stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    };
}

pub fn serve_assets(http: Http, client_assets: String) -> std::io::Result<Vec<String>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let root = format!("http://{}/habbicons", listener.local_addr()?);
    let files = Arc::new(OnceLock::new());
    std::thread::Builder::new().name("demo-habbicons".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let (files, http, base) = (files.clone(), http.clone(), client_assets.clone());
            std::thread::spawn(move || respond(stream, &files, &http, &base));
        }
    })?;
    Ok(vec!["habbicons.enabled=true".into(), format!("habbicons.url={root}"), format!("habbicons.hash={HASH}")])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habbicons::library::Metadata;

    #[test]
    fn demo_metadata_parses_with_the_client_reader() {
        assert!(Metadata::parse(metadata().as_bytes()).is_ok());
        let demo = DemoHabbicons::default();
        assert_eq!(demo.state(101), HabbiconState::Favourited);
        assert!(DemoHabbicons::handles("TriggerHabbicon"));
    }
}
