use super::super::{Def, checked, dropdown, dropdown_value, set_checked, set_dropdown};
use crate::modules::game_wired::form::{Block, Caption, Checks, Control, ControlId, Form, keyed, section};
use crate::modules::game_wired::sources;

const RESTRICTIONS_START: usize = 43;
const FLOOR: i32 = 0;
const WALL: i32 = 1;
const USER: i32 = 0;
const PET: i32 = 1;
const BOT: i32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Restrictions {
    furni: ControlId,
    users: ControlId,
    user_filter: ControlId,
    pet_filter: ControlId,
}

impl Restrictions {
    pub(super) fn build(form: &mut Form) -> Self {
        let r = |k: &str| Caption::key(format!("wiredfurni.context_menu.restrictions.{k}"));
        let user_filter = dropdown(
            form,
            vec![(0, r("user.everyone")), (1, r("user.team")), (4, r("user.other_teams")), (2, r("user.others")), (3, r("user.me"))],
        );
        let pet_filter = dropdown(form, vec![(0, r("pet.all")), (1, r("pet.mine")), (2, r("pet.others"))]);
        let furni = form.add(Control::Checks(Checks::new(vec![(FLOOR, r("floor")), (WALL, r("wall"))])));
        let users = Checks::new(vec![(USER, r("user")), (PET, r("pet")), (BOT, r("bot"))])
            .with_beside(USER, Block::Control(user_filter))
            .with_beside(PET, Block::Control(pet_filter));
        let users = form.add(Control::Checks(users));
        form.blocks.push(keyed(section(r("furni"), Block::Control(furni)), furni));
        form.blocks.push(keyed(section(r("users"), Block::Control(users)), users));
        Self { furni, users, user_filter, pet_filter }
    }

    pub(super) fn initialize(&self, def: &Def, form: &mut Form) {
        let at = RESTRICTIONS_START;
        set_checked(form, self.furni, FLOOR, def.int(at) != 0);
        set_checked(form, self.furni, WALL, def.int(at + 1) != 0);
        set_checked(form, self.users, USER, def.int(at + 2) != 0);
        set_checked(form, self.users, PET, def.int(at + 3) != 0);
        set_checked(form, self.users, BOT, def.int(at + 4) != 0);
        set_dropdown(form, self.user_filter, def.int(at + 5));
        set_dropdown(form, self.pet_filter, def.int(at + 6));
        self.show_users(form, def.int(0) == sources::USERS);
    }

    pub(super) fn show_users(&self, form: &mut Form, users: bool) {
        form.set_visible(self.furni, !users);
        form.set_visible(self.users, users);
    }

    pub(super) fn int_params(&self, form: &Form) -> [i32; 7] {
        [
            i32::from(checked(form, self.furni, FLOOR)),
            i32::from(checked(form, self.furni, WALL)),
            i32::from(checked(form, self.users, USER)),
            i32::from(checked(form, self.users, PET)),
            i32::from(checked(form, self.users, BOT)),
            dropdown_value(form, self.user_filter),
            dropdown_value(form, self.pet_filter),
        ]
    }
}
