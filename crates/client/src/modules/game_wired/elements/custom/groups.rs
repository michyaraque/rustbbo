use proto::messages::GroupEntry;

use super::super::super::form::{Block, Caption, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, List, Radio, RadioItem, section};
use super::{Def, Logic, checked, checks, dropdown_value, p, radio, radio_value, set_checked, set_radio};

const NO_GROUP: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSelection {
    selection: ControlId,
    group: ControlId,
    selected_group: i32,
}

impl GroupSelection {
    fn init_guilds(&self, form: &mut Form, guilds: &[GroupEntry]) {
        let options = guilds.iter().map(|g| DropdownOption::new(g.group_id, Caption::Raw(g.name.clone()))).collect();
        if let Some(d) = form.dropdown_mut(self.group) {
            d.reinit(options, self.selected_group);
        }
    }

    fn build(form: &mut Form) -> Self {
        let mut dropdown = Dropdown::new(DropdownWidth::Flexible).searchable();
        dropdown.reinit(Vec::new(), -1);
        let group = form.add(Control::Dropdown(dropdown));
        let mut certain = RadioItem::text(1, p("grouptype.1"));
        certain.under = Some(Block::Control(group));
        let selection = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p("grouptype.0")), certain], 1)));
        form.blocks.push(section(p("groupselection"), Block::Control(selection)));
        Self { selection, group, selected_group: -1 }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.selected_group = if def.string().is_empty() { -1 } else { def.string().trim().parse().unwrap_or(-1) };
        self.init_guilds(form, def.context.guilds);
        set_radio(form, self.selection, i32::from(!def.string().is_empty()));
    }

    fn string_param(&self, form: &Form) -> String {
        if radio_value(form, self.selection) != 1 {
            return String::new();
        }
        form.dropdown(self.group).filter(|d| d.index().is_some()).map(|d| d.selected.to_string()).unwrap_or_default()
    }
}

macro_rules! group_selection {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(GroupSelection);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(GroupSelection::build(form))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.0.edit_start(def, form);
            }

            fn int_params(&self, _form: &Form) -> Vec<i32> {
                Vec::new()
            }

            fn string_param(&self, form: &Form) -> String {
                self.0.string_param(form)
            }

            fn wants_guilds(&self) -> bool {
                true
            }

            fn guilds(&mut self, form: &mut Form, guilds: &[GroupEntry]) {
                self.0.init_guilds(form, guilds);
            }
        }
    };
}

group_selection!(ActorIsGroupMember);
group_selection!(UsersInGroup);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMembershipChange {
    group: GroupSelection,
    change: ControlId,
}

impl Logic for GroupMembershipChange {
    fn build(form: &mut Form) -> Self {
        let group = GroupSelection::build(form);
        let change = radio(form, &[(0, p("group_membership_change.join")), (1, p("group_membership_change.leave"))], 1);
        form.blocks.push(section(p("group_membership_change"), Block::Control(change)));
        Self { group, change }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.change, def.int(0));
        self.group.edit_start(def, form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.change)]
    }

    fn string_param(&self, form: &Form) -> String {
        self.group.string_param(form)
    }

    fn wants_guilds(&self) -> bool {
        true
    }

    fn guilds(&mut self, form: &mut Form, guilds: &[GroupEntry]) {
        self.group.init_guilds(form, guilds);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMembershipOffer {
    groups: ControlId,
    cancel: Option<ControlId>,
}

impl GroupMembershipOffer {
    fn build(form: &mut Form, cancellable: bool) -> Self {
        let groups = form.add(Control::Dropdown(Dropdown::new(DropdownWidth::Flexible).searchable()));
        form.blocks.push(section(p("group.owned"), Block::Control(groups)));
        let cancel = cancellable.then(|| {
            let cancel = checks(form, vec![(0, p("group.cancel_invitation"))]);
            form.blocks.push(Block::List(List::vertical(vec![Block::Control(cancel)]).padded(form.metrics().section_left_right_margin)));
            cancel
        });
        Self { groups, cancel }
    }

    fn edit_start(&self, def: &Def, form: &mut Form) {
        let current = def.int(0);
        let groups = def.def.context.groups.as_deref().unwrap_or(&[]);
        let found = groups.iter().any(|(id, _)| *id == current);
        let mut options: Vec<DropdownOption> = groups.iter().map(|(id, name)| DropdownOption::new(*id, Caption::Raw(name.clone()))).collect();
        if options.is_empty() {
            options.push(DropdownOption::new(NO_GROUP, p("group.none")));
        } else if !found {
            options.insert(0, DropdownOption::new(NO_GROUP, p("group.select")));
        }
        if let Some(d) = form.dropdown_mut(self.groups) {
            d.reinit(options, if found { current } else { NO_GROUP });
        }
        if let Some(cancel) = self.cancel {
            set_checked(form, cancel, 0, def.flag(1));
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = vec![dropdown_value(form, self.groups)];
        if let Some(cancel) = self.cancel {
            params.push(i32::from(checked(form, cancel, 0)));
        }
        params
    }
}

macro_rules! group_membership_offer {
    ($name:ident, $cancellable:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(GroupMembershipOffer);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(GroupMembershipOffer::build(form, $cancellable))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.0.edit_start(def, form);
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                self.0.int_params(form)
            }
        }
    };
}

group_membership_offer!(OfferGroupMembership, false);
group_membership_offer!(RevokeGroupMembership, true);
