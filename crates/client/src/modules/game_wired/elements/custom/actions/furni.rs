use super::super::{
    Def, Logic, Request, checked, checks, dropdown, dropdown_value, furni_or_users, named_number, number_value, p, radio, radio_value,
    set_checked, set_dropdown, set_number, set_radio, set_slider, slider, slider_value, usage_info,
};
use super::DEFAULT_NUMBER_WIDTH;
use crate::modules::game_wired::controls::{Converter, NumberInput};
use crate::modules::game_wired::form::{Block, ControlId, Form, List, section};
use crate::modules::game_wired::input_sources::SourceBase;
use crate::modules::game_wired::sources;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideHeight {
    kind: ControlId,
    height: ControlId,
}

impl OverrideHeight {
    fn refresh(&self, form: &mut Form) {
        let disabled = radio_value(form, self.kind) == 1;
        form.set_section_disabled(self.height, disabled);
    }
}

impl Logic for OverrideHeight {
    fn build(form: &mut Form) -> Self {
        let kind = radio(form, &[(0, p("override_height.type.0")), (1, p("override_height.type.1"))], 1);
        let (height, height_block) = slider(form, "wiredfurni.params.override_height.height", "", Converter::Integer, (0, 8000, 1), true);
        form.blocks.extend([section(p("override_height.type"), Block::Control(kind)), height_block]);
        Self { kind, height }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_slider(form, self.height, def.int(0));
        set_radio(form, self.kind, i32::from(def.flag(1)));
        self.refresh(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![slider_value(form, self.height), radio_value(form, self.kind)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.kind {
            self.refresh(form);
        }
        Request::None
    }
}

const GROUP_OFFSET: (i32, i32) = (-64, 64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveAsGroup {
    users: bool,
    x: ControlId,
    y: ControlId,
}

impl Logic for MoveAsGroup {
    fn build(form: &mut Form) -> Self {
        let offset = || NumberInput::new(0, GROUP_OFFSET.0, GROUP_OFFSET.1, DEFAULT_NUMBER_WIDTH, 0, false);
        let (x, x_row) = named_number(form, offset(), "wiredfurni.params.place_furni.offsets.x");
        let (y, y_row) = named_number(form, offset(), "wiredfurni.params.place_furni.offsets.y");
        form.blocks.extend([
            usage_info(form, "wiredfurni.params.move_as_group.usage_info"),
            section(p("place_furni.offsets"), Block::List(List::vertical(vec![x_row, y_row]))),
        ]);
        Self { users: true, x, y }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.users = def.flag(0);
        set_number(form, self.x, def.int(1));
        set_number(form, self.y, def.int(2));
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.users)
    }

    fn set_merged_type(&mut self, _form: &mut Form, _id: usize, target: i32) {
        self.users = target == sources::USERS;
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(self.users), number_value(form, self.x), number_value(form, self.y)]
    }
}

const TRANSPARENCY_SELECTED_USERS: i32 = 0;
const TRANSPARENCY_EVERYONE: i32 = 1;
const TRANSPARENCY_INVISIBLE: i32 = 100;
const TRANSPARENCY_EVERYONE_INFO: (&str, &str) = (
    "wiredfurni.params.furni_visualization.audience.everyone_info.title",
    "wiredfurni.params.furni_visualization.audience.everyone_info.body",
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFurniTransparency {
    audience: ControlId,
    visibility: ControlId,
    click_through: ControlId,
    easing: ControlId,
    target_users: bool,
    everyone_info_shown: bool,
}

impl Logic for SetFurniTransparency {
    fn build(form: &mut Form) -> Self {
        let audience = dropdown(
            form,
            vec![
                (TRANSPARENCY_SELECTED_USERS, p("furni_visualization.audience.selected_users")),
                (TRANSPARENCY_EVERYONE, p("furni_visualization.audience.everyone")),
            ],
        );
        let visibility =
            radio(form, &[(0, p("set_furni_transparency.visible")), (TRANSPARENCY_INVISIBLE, p("set_furni_transparency.invisible"))], 1);
        let click_through = checks(form, vec![(0, p("set_furni_transparency.allow_click_through"))]);
        let easing = dropdown(form, (0..=4).map(|i| (i, p(&format!("set_furni_transparency.easing.{i}")))).collect());
        form.blocks.extend([
            section(p("furni_visualization.audience"), Block::Control(audience)),
            section(p("set_furni_transparency.visibility"), Block::Control(visibility)),
            section(p("set_furni_transparency.click_handling"), Block::Control(click_through)),
            section(p("set_furni_transparency.easing"), Block::Control(easing)),
        ]);
        Self { audience, visibility, click_through, easing, target_users: false, everyone_info_shown: false }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.target_users = def.flag(4);
        let everyone = def.flag(0);
        self.everyone_info_shown = everyone;
        set_dropdown(form, self.audience, if everyone { TRANSPARENCY_EVERYONE } else { TRANSPARENCY_SELECTED_USERS });
        set_radio(form, self.visibility, if def.int(1) == TRANSPARENCY_INVISIBLE { TRANSPARENCY_INVISIBLE } else { 0 });
        set_checked(form, self.click_through, 0, def.flag(2));
        set_dropdown(form, self.easing, def.int(3));
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, _form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
        }
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Merged && id == 1 && dropdown_value(form, self.audience) == TRANSPARENCY_EVERYONE
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![
            i32::from(dropdown_value(form, self.audience) == TRANSPARENCY_EVERYONE),
            radio_value(form, self.visibility),
            i32::from(checked(form, self.click_through, 0)),
            dropdown_value(form, self.easing),
            i32::from(self.target_users),
        ]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.audience && dropdown_value(form, self.audience) == TRANSPARENCY_EVERYONE && !self.everyone_info_shown {
            self.everyone_info_shown = true;
            return Request::Alert { title: TRANSPARENCY_EVERYONE_INFO.0, body: TRANSPARENCY_EVERYONE_INFO.1 };
        }
        Request::None
    }
}
