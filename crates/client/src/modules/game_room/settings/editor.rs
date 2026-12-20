use proto::messages::{RoomSettingsData, RoomUser, SaveErrorCode, SaveRoomSettings};
use ui::layout::Node;
use ui::window::Window;

use super::form::{Check, SettingsForm};
use super::room::Navigation;
use super::save::{Field, FieldError, Tab};
use super::users::{self, UserList};

pub const FILTER: &str = "filter_users_input";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsClick {
    Close,
    Tab(Tab),
    Input(Field),
    Filter,
    Door(proto::messages::DoorMode),
    Check(Check),
    Menu(&'static str),
    Delete,
    RemoveAllRights,
    Unban,
    User(UserList, usize),
    UserInfo(UserList, usize),
    BuildersFaq,
}

pub fn classify(form: &SettingsForm, path: &[String]) -> Option<SettingsClick> {
    use crate::windows::dropdown::Menus;
    if let Some(menu) = form.menu_at(path) {
        return Some(SettingsClick::Menu(menu));
    }
    if let Some(door) = SettingsForm::door_at(path) {
        return Some(SettingsClick::Door(door));
    }
    if let Some(row) = users::row_at(path) {
        let list = UserList::ALL.into_iter().find(|l| path.iter().any(|n| n == l.list()))?;
        let info = path.iter().any(|n| n == users::INFO);
        return Some(if info { SettingsClick::UserInfo(list, row) } else { SettingsClick::User(list, row) });
    }
    path.iter().rev().find_map(|n| match n.as_str() {
        "header_button_close" => Some(SettingsClick::Close),
        "remove_link_region" => Some(SettingsClick::Delete),
        "remove_all_flat_ctrls" => Some(SettingsClick::RemoveAllRights),
        "moderation_unban_btn" => Some(SettingsClick::Unban),
        "builders_faq_button" => Some(SettingsClick::BuildersFaq),
        FILTER => Some(SettingsClick::Filter),
        name => {
            if let Some(id) = name.strip_prefix("tab_").and_then(|i| i.parse().ok()).and_then(Tab::from_id) {
                return Some(SettingsClick::Tab(id));
            }
            Field::from_input(name).map(SettingsClick::Input).or_else(|| Check::from_name(name).map(SettingsClick::Check))
        }
    })
}

pub struct RowTemplates<'a> {
    pub rights: &'a Node,
    pub friend: &'a Node,
    pub banned: &'a Node,
}

#[derive(Default)]
pub struct UserLists {
    pub controllers: Option<Vec<RoomUser>>,
    pub banned: Option<Vec<RoomUser>>,
    pub highlighted: i32,
    pub selected_ban: Option<usize>,
    pub filter: String,
    pub shown: [Vec<i32>; 3],
}

fn sort(users: &mut [RoomUser]) {
    users.sort_by_cached_key(|u| u.name.to_lowercase());
}

impl UserLists {
    pub fn set_controller(&mut self, user: RoomUser, present: bool) {
        let Some(list) = self.controllers.as_mut() else { return };
        list.retain(|u| u.id != user.id);
        self.highlighted = user.id;
        if present {
            list.push(user);
            sort(list);
        }
    }

    pub fn add_controllers(&mut self, users: Vec<RoomUser>) {
        let Some(list) = self.controllers.as_mut() else { return };
        for user in users {
            list.retain(|u| u.id != user.id);
            self.highlighted = user.id;
            list.push(user);
        }
        sort(list);
    }

    pub fn set_banned(&mut self, users: Vec<RoomUser>) {
        let list = self.banned.get_or_insert_with(Vec::new);
        for user in users {
            list.retain(|u| u.id != user.id);
            list.push(user);
        }
        sort(list);
    }

    pub fn unban(&mut self, id: i32) {
        let list = self.banned.get_or_insert_with(Vec::new);
        list.retain(|u| u.id != id);
    }

    pub fn user(&self, list: UserList, row: usize) -> Option<i32> {
        self.shown[list as usize].get(row).copied()
    }

    pub fn refresh(&mut self, window: &mut Window, list: UserList, users: &[RoomUser], templates: &RowTemplates) {
        let (template, filter, selected) = match list {
            UserList::Rights => (templates.rights, self.filter.as_str(), None),
            UserList::Friends => (templates.friend, self.filter.as_str(), None),
            UserList::Banned => (templates.banned, "", self.selected_ban),
        };
        let shown = users::visible_users(users, filter);
        self.shown[list as usize] = shown.iter().map(|u| u.id).collect();
        let rows = users::rows(template, &shown, self.highlighted, selected);
        if let Some(node) = window.node_mut(list.list()) {
            node.children = rows;
        }
    }

    pub fn hover(&self, window: &mut Window, list: UserList, row: Option<usize>) {
        let highlighted: Vec<bool> = self.shown[list as usize].iter().map(|id| *id == self.highlighted).collect();
        let selected = if list == UserList::Banned { self.selected_ban } else { None };
        if let Some(node) = window.node_mut(list.list()) {
            users::hover(node, row, &highlighted, selected);
        }
    }
}

pub struct Editor {
    pub form: SettingsForm,
    pub lists: UserLists,
    pub saved_flat: i32,
    pub errors: crate::windows::field_errors::Originals,
    pub dirty: bool,
}

impl Editor {
    pub fn new(form: SettingsForm) -> Self {
        Self { form, lists: UserLists::default(), saved_flat: 0, errors: Vec::new(), dirty: true }
    }

    pub fn data(&self) -> &RoomSettingsData {
        &self.form.data
    }

    pub fn clear_errors(&mut self) {
        crate::windows::field_errors::clear(&mut self.form.window.root, &mut self.errors);
    }

    pub fn show_error(&mut self, template: &Node, field: Field, message: String, width: i32) {
        crate::windows::field_errors::display(&mut self.form.window.root, template, field.input(), message, width, &mut self.errors);
    }

    pub fn build_save(&mut self, vip: bool) -> Result<SaveRoomSettings, FieldError> {
        let save = self.form.values().build(&self.form.data, vip)?;
        self.saved_flat = save.room_id;
        Ok(save)
    }

    pub fn friends_without_rights(&self, friends: &[RoomUser]) -> Vec<RoomUser> {
        let Some(controllers) = self.lists.controllers.as_ref() else { return Vec::new() };
        friends.iter().filter(|f| !controllers.iter().any(|c| c.id == f.id)).cloned().collect()
    }

    pub fn group_disclaimer(&mut self, nav: &Navigation) {
        if self.form.tab == Tab::AccessRights && nav.entered.is_some() {
            self.form.window.show("guild_access_disclaimer", nav.group_id() > 0);
        }
    }
}

pub fn save_error_field(code: SaveErrorCode, info: &str, tags: [&str; 2]) -> Vec<(Tab, Field, String)> {
    let basic = |field, key: &str| vec![(Tab::Basic, field, key.to_string())];
    let tag_errors = |key: &str| {
        [Field::Tag1, Field::Tag2]
            .into_iter()
            .zip(tags)
            .filter(|(_, text)| info == text.to_lowercase())
            .map(|(f, _)| (Tab::Basic, f, key.to_string()))
            .collect()
    };
    match code {
        SaveErrorCode::InvalidName => basic(Field::Name, "${navigator.roomsettings.roomnameismandatory}"),
        SaveErrorCode::UnacceptableName => basic(Field::Name, "${navigator.roomsettings.unacceptablewords}"),
        SaveErrorCode::UnacceptableDescription => basic(Field::Description, "${navigator.roomsettings.unacceptablewords}"),
        SaveErrorCode::InvalidTag => tag_errors("${navigator.roomsettings.unacceptablewords}"),
        SaveErrorCode::NonUserChoosableTag => tag_errors("${navigator.roomsettings.nonuserchoosabletag}"),
        SaveErrorCode::InvalidPassword => {
            vec![(Tab::AccessRights, Field::Password, "${navigator.roomsettings.passwordismandatory}".into())]
        }
        SaveErrorCode::TooManyCharactersInTag => tag_errors("${navigator.roomsettings.toomanycharacters}"),
        SaveErrorCode::CustomMessage if info == "idleSleepTimeoutSeconds" => {
            vec![(Tab::ClubAndChat, Field::IdleSleepTimeout, "${navigator.roomsettings.idle_sleep_timeout.invalid}".into())]
        }
        SaveErrorCode::CustomMessage if info == "idleAutokickTimeoutSeconds" => {
            vec![(Tab::ClubAndChat, Field::IdleAutokickTimeout, String::new())]
        }
        other => basic(Field::Name, &format!("Update failed: error {}", other.wire())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_errors_point_at_the_reference_fields() {
        let tags = ["#bad", "#ok"];
        assert_eq!(
            save_error_field(SaveErrorCode::InvalidTag, "#bad", tags),
            vec![(Tab::Basic, Field::Tag1, "${navigator.roomsettings.unacceptablewords}".to_string())]
        );
        assert_eq!(save_error_field(SaveErrorCode::Other(3), "", tags)[0].2, "Update failed: error 3");
        assert_eq!(save_error_field(SaveErrorCode::CustomMessage, "x", tags)[0].2, "Update failed: error 16");
        assert_eq!(save_error_field(SaveErrorCode::InvalidPassword, "", tags)[0].0, Tab::AccessRights);
    }

    #[test]
    fn controller_changes_keep_the_list_sorted_and_highlight_the_user() {
        let mut lists = UserLists { controllers: Some(Vec::new()), ..UserLists::default() };
        let user = |id, name: &str| RoomUser { id, name: name.into() };
        lists.add_controllers(vec![user(1, "zed"), user(2, "Amy")]);
        lists.set_controller(user(3, "bob"), true);
        let names: Vec<_> = lists.controllers.as_ref().unwrap().iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["Amy", "bob", "zed"]);
        lists.set_controller(user(1, "zed"), false);
        assert_eq!(lists.controllers.as_ref().unwrap().len(), 2);
        assert_eq!(lists.highlighted, 1);
    }
}
