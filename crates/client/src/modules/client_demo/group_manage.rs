use proto::messages::{
    BadgeSetting, CreateGuild, GroupType, GuildCreated, GuildCreationInfo, GuildEditInfo, MemberRank, OwnedRoom, UpdateGuildBadge,
    UpdateGuildColors, UpdateGuildIdentity, UpdateGuildSettings,
};
use proto::wire::Reader;

use super::groups::{DemoGroup, DemoGroups, USER_FIGURE, USER_ID, USER_NAME, details, int, member, settings};
use super::room::Sink;

pub const HANDLED: [&str; 7] = [
    "GetGuildEditInfo",
    "GetGuildCreationInfo",
    "UpdateGuildIdentity",
    "UpdateGuildBadge",
    "UpdateGuildColors",
    "UpdateGuildSettings",
    "CreateGuild",
];
const OWNED_ROOMS: [(i32, &str); 2] = [(1, "Demo room"), (2, "Quiet corner")];
const CREATION_COST: i32 = 10;

fn badge_settings(values: &[i32]) -> Vec<BadgeSetting> {
    values.as_chunks::<3>().0.iter().map(|&[part_id, color_id, position]| BadgeSetting { part_id, color_id, position }).collect()
}

fn owned_rooms() -> Vec<OwnedRoom> {
    OWNED_ROOMS.iter().map(|&(room_id, name)| OwnedRoom { room_id, name: name.into(), has_controllers: false }).collect()
}

impl DemoGroup {
    fn edit_info(&self) -> GuildEditInfo {
        let view = self.view();
        GuildEditInfo {
            rooms: owned_rooms(),
            is_owner: view.is_owner,
            group_id: view.group_id,
            name: view.name,
            description: view.description,
            base_room_id: view.room_id,
            primary_color_id: self.colors.0,
            secondary_color_id: self.colors.1,
            kind: view.kind.to_wire(),
            rights_level: self.rights_level,
            locked: false,
            url: String::new(),
            badge: self.badge.clone(),
            badge_code: view.badge_code,
            membership_count: view.total_members,
        }
    }
}

impl DemoGroups {
    fn update(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let group_id = match name {
            "UpdateGuildIdentity" => {
                let Ok(update) = UpdateGuildIdentity::parse(r) else { return Ok(()) };
                let Some(group) = self.find(update.group_id) else { return Ok(()) };
                (group.details.name, group.details.description) = (update.name, update.description);
                update.group_id
            }
            "UpdateGuildBadge" => {
                let Ok(update) = UpdateGuildBadge::parse(r) else { return Ok(()) };
                let Some(group) = self.find(update.group_id) else { return Ok(()) };
                group.badge = badge_settings(&update.badge);
                update.group_id
            }
            "UpdateGuildColors" => {
                let Ok(update) = UpdateGuildColors::parse(r) else { return Ok(()) };
                let Some(group) = self.find(update.group_id) else { return Ok(()) };
                group.colors = (update.primary_color_id, update.secondary_color_id);
                update.group_id
            }
            _ => {
                let Ok(update) = UpdateGuildSettings::parse(r) else { return Ok(()) };
                let Some(group) = self.find(update.group_id) else { return Ok(()) };
                (group.details.kind, group.rights_level) = (GroupType::from_wire(update.kind), update.rights_level);
                group.details.members_can_decorate = update.rights_level == 0;
                update.group_id
            }
        };
        out.send("GroupDetailsChanged", |w| {
            w.int(group_id);
        })
    }

    fn create(&mut self, out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
        let Ok(create) = CreateGuild::parse(r) else { return Ok(()) };
        let group_id = self.groups.iter().map(|g| g.details.group_id).max().unwrap_or(0) + 1;
        let room = OWNED_ROOMS.iter().find(|(id, _)| *id == create.base_room_id).map_or("", |(_, name)| name);
        let mut details = details(group_id, &create.name, GroupType::Regular, "b01014", (create.base_room_id, room), USER_NAME);
        details.description = create.description;
        self.groups.push(DemoGroup {
            details,
            members: vec![member(MemberRank::Owner, USER_ID, USER_NAME, USER_FIGURE)],
            badge: badge_settings(&create.badge),
            colors: (create.primary_color_id, create.secondary_color_id),
            rights_level: 0,
        });
        let created = GuildCreated { base_room_id: create.base_room_id, group_id };
        out.send("GuildCreated", |w| created.write(w))
    }

    pub(super) fn manage(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetGuildEditInfo" => {
                let id = int(r);
                let Some(info) = self.find(id).map(|g| g.edit_info()) else { return Ok(()) };
                out.send("GuildEditInfo", |w| info.write(w))
            }
            "GetGuildCreationInfo" => {
                let info = GuildCreationInfo { cost: CREATION_COST, rooms: owned_rooms(), badge: settings(&[(1, 1, 4), (21, 1, 4)]) };
                out.send("GuildCreationInfo", |w| info.write(w))
            }
            "CreateGuild" => self.create(out, r),
            _ => self.update(out, name, r),
        }
    }
}
