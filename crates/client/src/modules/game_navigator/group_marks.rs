use ahash::AHashMap;
use assets::gamedata::Variables;
use proto::messages::GroupDetails;

const IMAGE_LIBRARY: &str = "image.library.url";
const OWNER_ICON: &str = "newnavigator_icon_group_owner";
const ADMIN_ICON: &str = "newnavigator_icon_group_admin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Owner,
    Admin,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupMarks {
    standing: Standing,
    kind: i32,
    members_decorate: bool,
}

impl GroupMarks {
    fn of(group: &GroupDetails) -> Self {
        let standing = if group.is_owner {
            Standing::Owner
        } else if group.is_admin {
            Standing::Admin
        } else {
            Standing::Other
        };
        Self { standing, kind: group.kind.to_wire(), members_decorate: group.members_can_decorate }
    }

    pub fn icons(self, variables: &Variables) -> [(&'static str, Option<String>); 3] {
        let library = variables.get(IMAGE_LIBRARY).unwrap_or_default();
        let standing = match self.standing {
            Standing::Owner => Some(OWNER_ICON.to_owned()),
            Standing::Admin => Some(ADMIN_ICON.to_owned()),
            Standing::Other => None,
        };
        [
            ("group_mode_admin", standing),
            ("group_mode_size", Some(format!("{library}guilds/grouptype_icon_{}.png", self.kind))),
            ("group_mode_furnish", self.members_decorate.then(|| format!("{library}guilds/group_decorate_icon.png"))),
        ]
    }
}

#[derive(Debug, Default)]
pub struct KnownGroups(AHashMap<i32, GroupMarks>);

impl KnownGroups {
    pub fn learn(&mut self, group: &GroupDetails) {
        self.0.insert(group.group_id, GroupMarks::of(group));
    }

    pub fn marks(&self, group_id: i32) -> Option<GroupMarks> {
        self.0.get(&group_id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_tell_the_standing_the_type_and_who_decorates() {
        let variables = Variables::parse("image.library.url=//library.example/\n");
        let marks = GroupMarks { standing: Standing::Admin, kind: 1, members_decorate: false };
        let [standing, kind, decorate] = marks.icons(&variables).map(|(_, icon)| icon);
        assert_eq!(standing.as_deref(), Some(ADMIN_ICON));
        assert_eq!((kind.as_deref(), decorate), (Some("//library.example/guilds/grouptype_icon_1.png"), None));
        let visitor = GroupMarks { standing: Standing::Other, members_decorate: true, ..marks };
        let [standing, _, decorate] = visitor.icons(&variables).map(|(_, icon)| icon);
        assert_eq!((standing, decorate.as_deref()), (None, Some("//library.example/guilds/group_decorate_icon.png")));
    }
}
