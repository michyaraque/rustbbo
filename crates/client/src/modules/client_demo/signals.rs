use assets::gamedata::Furnidata;
use proto::messages::{
    CatalogPublished, FavoriteMembershipUpdate, FriendActivity, FriendNotification, FurniRentOrBuyoutOffer, GetRentOrBuyoutOffer, ObjectRemoveConfirm,
    RemovedObject,
};
use proto::wire::Reader;

use super::room::{DemoRoom, Furni, Sink};

pub const SIGNALS: &str = "demo.signals";
pub const RENT_REQUEST: &str = "GetRentOrBuyoutOffer";
const GATE: &str = "fball_gate";
const GATE_CLOTHES: &str = "hd-99999-99999.ch-3030-82.lg-275-1408,hd-99999-99999.ch-635-73.lg-716-66";
const DICE: &str = "edice";
const EAST: i32 = 2;
const RENT_SECONDS: i32 = 86_400;
const ALMA: i32 = 2;
const ALMA_INDEX: i32 = 2;
pub const SIX_SEVEN: i32 = 67;
const PICTURE: &str = "${image.library.url}client_static/frank1.png";

pub fn six_seven(out: &mut impl Sink, index: i32) -> Result<(), String> {
    for name in ["Expression", "SpecialSystemChat"] {
        out.send(name, |w| {
            w.int(index).int(SIX_SEVEN);
        })?;
    }
    Ok(())
}

fn first_word(text: &str) -> (&str, &str) {
    text.split_once(' ').unwrap_or((text, ""))
}

impl DemoRoom {
    pub fn with_signals(mut self, furnidata: &Furnidata) -> Self {
        for (class, x, y, state) in [(GATE, 12, 7, GATE_CLOTHES), (DICE, 9, 6, "0")] {
            if let Some(kind) = furnidata.find_floor(class) {
                self.furni.push(Furni::of(kind, x, y, 0.0, EAST, state));
            }
        }
        self
    }

    pub fn signal(&self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        let (command, argument) = first_word(text);
        let number = argument.parse().unwrap_or(0);
        let last = 1000 + self.furni.len() as i32 - 1;
        match command {
            ":roomfx" => out.send("SpecialRoomEffect", |w| {
                w.int(number);
            })?,
            ":playing" => out.send("YouArePlayingGame", |w| {
                w.bool(number == 1);
            })?,
            ":hint" => out.send("ElementPointer", |w| {
                w.str(argument);
            })?,
            ":published" => {
                let published = CatalogPublished { refresh_now: false, furnidata_hash: argument.to_string() };
                out.send("CatalogPublished", |w| published.write(w))?;
            }
            ":epic" => out.send("EpicPopup", |w| {
                w.str(PICTURE);
            })?,
            ":golink" => out.send("InClientLink", |w| {
                w.str(argument);
            })?,
            ":nohome" => out.send("NoOwnedRoomsAlert", |w| {
                w.int(0);
            })?,
            ":neterror" => out.send("ErrorReport", |w| {
                w.int(0).int(number).str("");
            })?,
            ":banned" => out.send("BanInfo", |w| {
                w.short(0).str("An invented reason").int(3600).str("");
            })?,
            ":found" => out.send("FindFriendsProcessResult", |w| {
                w.bool(number == 1);
            })?,
            ":friendnews" => {
                for (activity, message) in [
                    (FriendActivity::Achievement, "ACH_Login1"),
                    (FriendActivity::RoomEvent, "An invented party"),
                    (FriendActivity::PlayingGame, "snowwar"),
                ] {
                    let news = FriendNotification { friend_id: ALMA, activity, message: message.into() };
                    out.send("FriendNotification", |w| news.write(w))?;
                }
            }
            ":favourite" => {
                let update = FavoriteMembershipUpdate {
                    room_index: ALMA_INDEX,
                    group_id: super::groups::DEMO_GROUP_ID,
                    status: 0,
                    group_name: super::groups::DEMO_GROUP_NAME.into(),
                };
                out.send("FavoriteMembershipUpdate", |w| update.write(w))?;
            }
            ":handed" => out.send("HandItemReceived", |w| {
                w.int(ALMA_INDEX).int(2);
            })?,
            ":sixseven" => six_seven(out, ALMA_INDEX)?,
            ":dice" => out.send("DiceValue", |w| {
                w.int(last).int(number);
            })?,
            ":pickask" => {
                let asked = ObjectRemoveConfirm {
                    object: RemovedObject::Floor(last),
                    title: "generic.alert.title".into(),
                    body: "room.confirm.hide_room".into(),
                };
                out.send("ObjectRemoveConfirm", |w| asked.write(w))?;
            }
            ":wallgone" => out.send("ItemRemoveMultiple", |w| {
                w.int(1).int(2000).int(1).bool(false);
            })?,
            ":rented" => self.rent_out(out, last)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn rent_out(&self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(furni) = self.furni.last() else { return Ok(()) };
        out.send("ObjectUpdate", |w| {
            w.int(id).int(furni.type_id).int(furni.x).int(furni.y).int(furni.dir).str("0.0").str("1.0").int(0).int(0).str("0");
            w.int(RENT_SECONDS).int(1).int(1);
        })
    }

    pub fn offer_rent(out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
        let Ok(asked) = GetRentOrBuyoutOffer::parse(r) else { return Ok(()) };
        let GetRentOrBuyoutOffer { wall_item, furni_type, buyout } = asked;
        let offer =
            FurniRentOrBuyoutOffer { wall_item, furni_type, buyout, credits: if buyout { 25 } else { 5 }, points: 0, points_type: 0 };
        out.send("FurniRentOrBuyoutOffer", |w| offer.write(w))
    }
}
