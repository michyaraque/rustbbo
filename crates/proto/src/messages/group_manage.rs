use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedRoom {
    pub room_id: i32,
    pub name: String,
    pub has_controllers: bool,
}

impl OwnedRoom {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, name: r.string()?, has_controllers: r.bool()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id).str(&self.name).bool(self.has_controllers);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadgeSetting {
    pub part_id: i32,
    pub color_id: i32,
    pub position: i32,
}

impl BadgeSetting {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { part_id: r.int()?, color_id: r.int()?, position: r.int()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.part_id).int(self.color_id).int(self.position);
    }
}

fn list<T>(r: &mut Reader, item: fn(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..r.int()?.max(0)).map(|_| item(r)).collect()
}

fn write_list<T>(w: &mut Writer, items: &[T], item: fn(&T, &mut Writer)) {
    w.int(items.len() as i32);
    for i in items {
        item(i, w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildCreationInfo {
    pub cost: i32,
    pub rooms: Vec<OwnedRoom>,
    pub badge: Vec<BadgeSetting>,
}

impl GuildCreationInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { cost: r.int()?, rooms: list(r, OwnedRoom::parse)?, badge: list(r, BadgeSetting::parse)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.cost);
        write_list(w, &self.rooms, OwnedRoom::write);
        write_list(w, &self.badge, BadgeSetting::write);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildEditInfo {
    pub rooms: Vec<OwnedRoom>,
    pub is_owner: bool,
    pub group_id: i32,
    pub name: String,
    pub description: String,
    pub base_room_id: i32,
    pub primary_color_id: i32,
    pub secondary_color_id: i32,
    pub kind: i32,
    pub rights_level: i32,
    pub locked: bool,
    pub url: String,
    pub badge: Vec<BadgeSetting>,
    pub badge_code: String,
    pub membership_count: i32,
}

impl GuildEditInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            rooms: list(r, OwnedRoom::parse)?,
            is_owner: r.bool()?,
            group_id: r.int()?,
            name: r.string()?,
            description: r.string()?,
            base_room_id: r.int()?,
            primary_color_id: r.int()?,
            secondary_color_id: r.int()?,
            kind: r.int()?,
            rights_level: r.int()?,
            locked: r.bool()?,
            url: r.string()?,
            badge: list(r, BadgeSetting::parse)?,
            badge_code: r.string()?,
            membership_count: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        write_list(w, &self.rooms, OwnedRoom::write);
        w.bool(self.is_owner).int(self.group_id).str(&self.name).str(&self.description).int(self.base_room_id);
        w.int(self.primary_color_id).int(self.secondary_color_id).int(self.kind).int(self.rights_level).bool(self.locked).str(&self.url);
        write_list(w, &self.badge, BadgeSetting::write);
        w.str(&self.badge_code).int(self.membership_count);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuildCreated {
    pub base_room_id: i32,
    pub group_id: i32,
}

impl GuildCreated {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { base_room_id: r.int()?, group_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.base_room_id).int(self.group_id);
    }
}

fn write_ints(w: &mut Writer, values: &[i32]) {
    w.int(values.len() as i32);
    for v in values {
        w.int(*v);
    }
}

fn ints(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateGuild {
    pub name: String,
    pub description: String,
    pub base_room_id: i32,
    pub primary_color_id: i32,
    pub secondary_color_id: i32,
    pub badge: Vec<i32>,
}

impl CreateGuild {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            name: r.string()?,
            description: r.string()?,
            base_room_id: r.int()?,
            primary_color_id: r.int()?,
            secondary_color_id: r.int()?,
            badge: ints(r)?,
        })
    }
}

impl Outgoing for CreateGuild {
    const NAME: &'static str = "CreateGuild";
    fn write(&self, w: &mut Writer) {
        w.str(&self.name).str(&self.description).int(self.base_room_id).int(self.primary_color_id).int(self.secondary_color_id);
        write_ints(w, &self.badge);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateGuildIdentity {
    pub group_id: i32,
    pub name: String,
    pub description: String,
}

impl UpdateGuildIdentity {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { group_id: r.int()?, name: r.string()?, description: r.string()? })
    }
}

impl Outgoing for UpdateGuildIdentity {
    const NAME: &'static str = "UpdateGuildIdentity";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).str(&self.name).str(&self.description);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateGuildBadge {
    pub group_id: i32,
    pub badge: Vec<i32>,
}

impl UpdateGuildBadge {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { group_id: r.int()?, badge: ints(r)? })
    }
}

impl Outgoing for UpdateGuildBadge {
    const NAME: &'static str = "UpdateGuildBadge";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id);
        write_ints(w, &self.badge);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateGuildColors {
    pub group_id: i32,
    pub primary_color_id: i32,
    pub secondary_color_id: i32,
}

impl UpdateGuildColors {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { group_id: r.int()?, primary_color_id: r.int()?, secondary_color_id: r.int()? })
    }
}

impl Outgoing for UpdateGuildColors {
    const NAME: &'static str = "UpdateGuildColors";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.primary_color_id).int(self.secondary_color_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateGuildSettings {
    pub group_id: i32,
    pub kind: i32,
    pub rights_level: i32,
}

impl UpdateGuildSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { group_id: r.int()?, kind: r.int()?, rights_level: r.int()? })
    }
}

impl Outgoing for UpdateGuildSettings {
    const NAME: &'static str = "UpdateGuildSettings";
    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.kind).int(self.rights_level);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetGuildCreationInfo;

impl Outgoing for GetGuildCreationInfo {
    const NAME: &'static str = "GetGuildCreationInfo";
    fn write(&self, _: &mut Writer) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    fn settings() -> Vec<BadgeSetting> {
        vec![BadgeSetting { part_id: 3, color_id: 7, position: 4 }, BadgeSetting { part_id: 21, color_id: 2, position: 0 }]
    }

    #[test]
    fn creation_and_edit_info_round_trip() {
        let rooms = vec![OwnedRoom { room_id: 4, name: "Base".into(), has_controllers: true }];
        let creation = GuildCreationInfo { cost: 10, rooms: rooms.clone(), badge: settings() };
        assert_eq!(GuildCreationInfo::parse(&mut Reader::new(&body(|w| creation.write(w)))).unwrap(), creation);
        let edit = GuildEditInfo {
            rooms,
            is_owner: true,
            group_id: 9,
            name: "Name".into(),
            description: "Text".into(),
            base_room_id: 4,
            primary_color_id: 1,
            secondary_color_id: 2,
            kind: 1,
            rights_level: 0,
            locked: false,
            url: String::new(),
            badge: settings(),
            badge_code: "b0307s21020".into(),
            membership_count: 5,
        };
        assert_eq!(GuildEditInfo::parse(&mut Reader::new(&body(|w| edit.write(w)))).unwrap(), edit);
        let created = GuildCreated { base_room_id: 4, group_id: 9 };
        assert_eq!(GuildCreated::parse(&mut Reader::new(&body(|w| created.write(w)))).unwrap(), created);
    }

    #[test]
    fn composers_write_the_reference_field_order() {
        let create = CreateGuild {
            name: "N".into(),
            description: "D".into(),
            base_room_id: 4,
            primary_color_id: 1,
            secondary_color_id: 2,
            badge: vec![3, 7, 4],
        };
        let mut r_body = body(|w| create.write(w));
        let mut r = Reader::new(&r_body);
        assert_eq!(CreateGuild::parse(&mut r).unwrap(), create);
        r_body = body(|w| UpdateGuildBadge { group_id: 9, badge: vec![3, 7, 4] }.write(w));
        let mut r = Reader::new(&r_body);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.int().unwrap()), (9, 3, 3));
        let colors = UpdateGuildColors { group_id: 9, primary_color_id: 1, secondary_color_id: 2 };
        assert_eq!(UpdateGuildColors::parse(&mut Reader::new(&body(|w| colors.write(w)))).unwrap(), colors);
        let settings = UpdateGuildSettings { group_id: 9, kind: 2, rights_level: 1 };
        assert_eq!(UpdateGuildSettings::parse(&mut Reader::new(&body(|w| settings.write(w)))).unwrap(), settings);
        let identity = UpdateGuildIdentity { group_id: 9, name: "N".into(), description: "D".into() };
        assert_eq!(UpdateGuildIdentity::parse(&mut Reader::new(&body(|w| identity.write(w)))).unwrap(), identity);
    }
}
