use proto::messages::{CommunityGoalHallOfFame, ForwardToCompetitionRoom, HallOfFameEntry};
use ui::layout::Node;

use crate::imaging::likeness::Cut;
use crate::modules::game_hotel_view::config::{parse_int, property};
use crate::modules::game_hotel_view::kit::{Kit, caption, show};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request, named};
use crate::modules::game_hotel_view::portraits::{SOUTH_EAST, SOUTH_WEST, Seat, Who, body};

const SCHEDULE: &str = "landing.view.dynamic.slot.6.conf";
const ROOM_LINK: &str = "landing.view.communitygoalhof.hasroomlink";
const TEXTS: &str = "landing.view.competition.hof";
const PLACES: usize = 10;
const START_OFFSET: i32 = 150;
const OFFSETS: [i32; PLACES] = [0, 10, 5, 0, 5, 10, 0, 10, 5, 10];
const DIRECTIONS: [u8; PLACES] =
    [SOUTH_EAST, SOUTH_WEST, SOUTH_EAST, SOUTH_EAST, SOUTH_WEST, SOUTH_EAST, SOUTH_EAST, SOUTH_EAST, SOUTH_WEST, SOUTH_EAST];
const TOP: i32 = 70;
const POPUP_BOTTOM: i32 = 79;
const LINK_REGION: &str = "extra_link_region";
const PORTRAIT: &str = "avatar_image_widget";
const POPUP: &str = "hall_of_fame_popup";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Podium {
    start: i32,
    offsets: Vec<i32>,
    widths: Vec<i32>,
}

impl Default for Podium {
    fn default() -> Self {
        Self { start: START_OFFSET, offsets: OFFSETS.to_vec(), widths: Vec::new() }
    }
}

impl Podium {
    fn configure(&mut self, code: &str, read: impl Fn(&str) -> Option<String>) {
        let list = |key: &str| {
            let value = read(&format!("landing.view.{code}.avatarlist.{key}"))?;
            Some(value.split(',').map(|number| parse_int(number).unwrap_or(0)).collect::<Vec<i32>>())
        };
        if let Some(offsets) = list("yoffsets.array") {
            self.offsets = offsets;
        }
        if let Some(widths) = list("widths.array") {
            self.widths = widths;
        }
        if let Some(start) = read(&format!("landing.view.{code}.avatarlist.startoffset")) {
            self.start = parse_int(&start).unwrap_or(0);
        }
    }
}

struct Place {
    name: String,
    link: String,
}

pub struct HallOfFame {
    node: Node,
    template: Node,
    popup: Node,
    schedule: String,
    has_link: bool,
    podium: Podium,
    places: Vec<Place>,
    seats: Vec<Seat>,
    code: Option<String>,
    fame: CommunityGoalHallOfFame,
    shown: usize,
    stale: bool,
    pointed: bool,
}

impl HallOfFame {
    pub fn build(kit: &mut Kit) -> Option<Self> {
        let mut node = kit.widget("user_list")?;
        node.visible = false;
        let mut popup = kit.view("competition_user_popup")?;
        popup.name = POPUP.into();
        Some(Self {
            node,
            template: kit.view("user_entry")?,
            popup,
            schedule: property(kit.variables, SCHEDULE),
            has_link: kit.flag(ROOM_LINK),
            podium: Podium::default(),
            places: Vec::new(),
            seats: Vec::new(),
            code: None,
            fame: CommunityGoalHallOfFame::default(),
            shown: 0,
            stale: false,
            pointed: false,
        })
    }

    fn set_places(&mut self) {
        let mut x = self.podium.start;
        for (index, direction) in DIRECTIONS.into_iter().enumerate() {
            let mut place = self.template.clone();
            let offset = self.podium.offsets.get(index).copied().unwrap_or(0);
            let names = [&*self.node.name, &index.to_string()].join("_");
            let (link, portrait) = (format!("{names}_link"), format!("{names}_portrait"));
            place.name = names.as_str().into();
            place.rect.x = x;
            place.rect.y += offset + TOP;
            place.rect.h += (-offset).max(0);
            if let Some(width) = self.podium.widths.get(index) {
                place.rect.w = *width;
            }
            if let Some(region) = place.find_mut(LINK_REGION) {
                region.rect.y -= offset;
                region.visible = self.has_link;
                region.name = link.as_str().into();
            }
            if let Some(canvas) = place.find_mut(PORTRAIT) {
                canvas.name = portrait.as_str().into();
            }
            x += place.rect.w;
            self.node.children.push(place);
            self.places.push(Place { name: names, link });
            self.seats.push(Seat::new(portrait.into(), Who::Nobody, body(direction), Cut::Whole));
        }
    }

    fn write_places(&mut self) {
        if self.places.is_empty() {
            self.set_places();
        }
        for (index, (place, seat)) in self.places.iter().zip(&mut self.seats).enumerate() {
            let entry = self.fame.entries.get(index);
            show(&mut self.node, &place.name, entry.is_some());
            seat.who = entry.map_or(Who::Nobody, |entry| Who::Figure(entry.figure.clone()));
        }
    }

    fn write_popup(&mut self, kit: &mut Kit) {
        self.node.children.retain(|child| *child.name != *POPUP);
        let (Some(entry), Some(place)) = (self.fame.entries.get(self.shown), self.places.get(self.shown)) else { return };
        let Some(anchor) = self.node.find(&place.name).map(|node| node.rect) else { return };
        let mut popup = self.popup.clone();
        caption(&mut popup, "user_name_txt", entry.user_name.clone());
        caption(&mut popup, "score_txt", kit.text_with(&format!("{TEXTS}.points"), &[("points", &entry.score.to_string())]));
        caption(&mut popup, "rank_desc_txt", kit.localize(&format!("{TEXTS}.{}.rankdesc.leader", self.fame.goal_code)));
        let mut popup = kit.autosize(popup);
        popup.rect.x = anchor.x + (anchor.w - popup.rect.w) / 2;
        popup.rect.y = (POPUP_BOTTOM - popup.rect.h).max(0);
        self.node.children.push(popup);
    }

    fn entry_at(&self, path: &[String]) -> Option<(usize, &HallOfFameEntry)> {
        let index = self.places.iter().position(|place| named(path, &place.name))?;
        self.fame.entries.get(index).map(|entry| (index, entry))
    }
}

impl Live for HallOfFame {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        out.push(Request::TimingCode(self.schedule.clone()));
    }

    fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        match reply {
            Reply::TimingCode { scheduling, code } if *scheduling == self.schedule && !code.is_empty() => {
                self.code = Some(code.clone());
                out.push(Request::HallOfFame(code.clone()));
            }
            Reply::HallOfFame(fame) => {
                self.fame = fame.clone();
                self.shown = 0;
                self.stale = true;
            }
            _ => {}
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        if let Some(code) = self.code.take() {
            self.podium.configure(&code, |key| kit.variables.raw(key).map(|_| property(kit.variables, key)));
        }
        let stale = std::mem::take(&mut self.stale);
        if !stale && !std::mem::take(&mut self.pointed) {
            return false;
        }
        if stale {
            self.node.visible = true;
            self.write_places();
        }
        self.write_popup(kit);
        self.node = kit.autosize(std::mem::take(&mut self.node));
        true
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        let Some((index, entry)) = self.entry_at(path) else { return };
        if named(path, &self.places[index].link) {
            let room = ForwardToCompetitionRoom { goal_code: self.fame.goal_code.clone(), user_id: entry.user_id };
            out.push(Request::CompetitionRoom(room));
        } else {
            out.push(Request::Profile(entry.user_id));
        }
    }

    fn hover(&mut self, path: &[String]) {
        let index = self.entry_at(path).map_or(0, |(index, _)| index);
        self.pointed |= index != self.shown;
        self.shown = index;
    }

    fn seats(&mut self) -> &mut [Seat] {
        &mut self.seats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_podium_takes_the_configuration_of_its_campaign() {
        let mut podium = Podium::default();
        podium.configure("other", |_| None);
        assert_eq!(podium, Podium::default());
        podium.configure("fame", |key| match key {
            "landing.view.fame.avatarlist.yoffsets.array" => Some("0,-4".into()),
            "landing.view.fame.avatarlist.widths.array" => Some("60,50".into()),
            "landing.view.fame.avatarlist.startoffset" => Some("20".into()),
            _ => None,
        });
        assert_eq!(podium, Podium { start: 20, offsets: vec![0, -4], widths: vec![60, 50] });
    }
}
