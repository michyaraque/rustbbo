use super::super::super::input_sources::SourceBase;
use super::super::super::controls::{Converter, NumberInput, SliderSection};
use super::super::super::form::{
    Block, Caption, Checks, Control, ControlId, Form, HeaderOption, List, Radio, RadioItem, Section, Text, collapsible, keyed, section,
};
use super::super::super::value::Init;
use super::placeholders::{set_subvariable_mask, subvariable_creator, subvariable_mask};
use super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::{Def, Logic, Request, checked, dropdown, dropdown_value, expanded_usage_info, named_number, number_value, p, radio_value, set_checked, set_dropdown, set_number, set_radio, set_slider, slider_value};
use crate::modules::game_wired::varpick::History;

const DIRECTIONAL_SYSTEMS: [&str; 4] = [
    "wired_misc_directional_system_0_png",
    "wired_misc_directional_system_1_png",
    "wired_misc_directional_system_2_png",
    "wired_misc_directional_system_3_png",
];
const DIRECTION_SPACING: i32 = 10;
const STRAIGHT: i32 = 0;
const CURVED: i32 = 1;
const NORMAL_DISTANCE: i32 = 0;
const NUMBER_WIDTH: i32 = 45;
const ON: i32 = 0;
const SUBVARIABLES: [(i32, &str); 8] = [
    (0, "animation.tiles_travelled"),
    (1, "animation.user_collisions"),
    (2, "animation.furni_collisions"),
    (3, "animation.position.x"),
    (4, "animation.position.y"),
    (5, "animation.position.altitude"),
    (6, "animation.is_travelling"),
    (7, "animation.position"),
];
const EXPLAINED: [i32; 4] = [0, 1, 2, 6];
const SUBVARIABLE_PREFIX: &str = "wiredfurni.params.projectile.variable.";

fn projectile(name: &str) -> Caption {
    p(&format!("projectile.{name}"))
}

fn check(form: &mut Form, name: &str, under: Option<Block>) -> ControlId {
    let mut checks = Checks::new(vec![(ON, projectile(name))]);
    if let Some(block) = under {
        checks = checks.with_under(ON, block);
    }
    form.add(Control::Checks(checks))
}

fn collapsed(form: &mut Form, name: &str, child: Block) -> Block {
    let open = form.add(Control::Expand(false));
    collapsible(projectile(name), child, open)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Direction {
    enabled: ControlId,
    system: ControlId,
    image: ControlId,
    turn_shooter: ControlId,
    bunny_hop: ControlId,
}

impl Direction {
    fn build(form: &mut Form) -> (Self, Block) {
        let systems = (0..4).map(|i| (i, projectile(&format!("directional_system.{i}")))).collect();
        let system = dropdown(form, systems);
        let image = form.add(Control::Picture(DIRECTIONAL_SYSTEMS[1]));
        let bunny_hop = check(form, "bunny_hop", None);
        let turn_shooter = check(form, "change_shooter_direction", Some(Block::Control(bunny_hop)));
        let named = List::row(vec![Block::Text(Text::stretch(projectile("directional_system"))), Block::Control(system)]);
        let options =
            List::vertical(vec![Block::List(named), Block::Center(Box::new(Block::Control(image))), Block::Control(turn_shooter)]);
        let enabled = check(form, "new_direction_enabled", Some(Block::List(options.spaced(DIRECTION_SPACING))));
        let open = form.add(Control::Expand(true));
        let block = collapsible(projectile("direction"), Block::Control(enabled), open);
        (Self { enabled, system, image, turn_shooter, bunny_hop }, block)
    }

    fn show_system(&self, form: &mut Form) {
        let index = usize::try_from(dropdown_value(form, self.system)).unwrap_or_default();
        if let Some(asset) = DIRECTIONAL_SYSTEMS.get(index) {
            form.set_picture(self.image, asset);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Projectile {
    direction: Direction,
    trajectory: ControlId,
    strength: ControlId,
    distance_mode: ControlId,
    distance: ControlId,
    scale_time: ControlId,
    time_per_tile: ControlId,
    measures: ControlId,
    speed: ControlId,
    rotation: ControlId,
    subvariables: ControlId,
}

impl Projectile {
    fn trajectory(form: &mut Form) -> (ControlId, ControlId, Block) {
        let extra = NumberInput::new(0, -1000, 1000, NUMBER_WIDTH, 0, false);
        let (strength, row) = named_number(form, extra, "wiredfurni.params.projectile.animation_trajectory.trajectory.1.extra");
        let info = Text::multiline(projectile("animation_trajectory.trajectory.0.info")).colored(form.metrics().soft_text_color);
        let option = |id: i32, under: Block| RadioItem {
            under: Some(under),
            ..RadioItem::text(id, projectile(&format!("animation_trajectory.trajectory.{id}")))
        };
        let radio = Radio::grid(vec![option(STRAIGHT, Block::Text(info)), option(CURVED, row)], 1);
        let trajectory = form.add(Control::Radio(radio));
        (trajectory, strength, section(projectile("animation_trajectory.trajectory"), Block::Control(trajectory)))
    }

    fn rotation(form: &mut Form) -> (ControlId, Block) {
        let slider = SliderSection::new("wiredfurni.params.projectile.rotation_offset", "offset", Converter::Integer, 0, 7, 1, false);
        let (rotation, block) = form.slider_block(slider);
        let open = form.add(Control::Expand(false));
        let block = match block {
            Block::Section(s) => Block::Section(Section { right: vec![HeaderOption::Expand(open)], expand: Some(open), ..s }),
            other => other,
        };
        (rotation, block)
    }

    fn explain_subvariables(form: &mut Form, id: ControlId) {
        let color = form.metrics().soft_text_color;
        let Some(checks) = form.checks_mut(id) else { return };
        for (under, &(option, _)) in checks.under.iter_mut().zip(&SUBVARIABLES) {
            if EXPLAINED.contains(&option) {
                let text = Text::multiline(Caption::key(format!("{SUBVARIABLE_PREFIX}{option}.extra"))).colored(color);
                *under = Some(Block::Text(text));
            }
        }
    }

    fn refresh(&self, form: &mut Form) {
        let turns = checked(form, self.direction.enabled, ON);
        form.set_section_disabled(self.rotation, !turns);
        let normal = radio_value(form, self.distance_mode) == NORMAL_DISTANCE;
        form.set_section_disabled(self.distance, normal);
        self.direction.show_system(form);
    }
}

impl Logic for Projectile {
    fn build(form: &mut Form) -> Self {
        let usage = expanded_usage_info(form, "wiredfurni.params.projectile.usage_info");
        let (direction, direction_block) = Direction::build(form);
        let (trajectory, strength, trajectory_block) = Self::trajectory(form);
        let modes = (0..3).map(|i| (i, projectile(&format!("animation_trajectory.distance.{i}")))).collect();
        let distance_mode = form.add(Control::Radio(Radio::new(modes)));
        let mode_block = section(projectile("animation_trajectory.distance"), Block::Control(distance_mode));
        let (distance, distance_block) =
            value_section(form, Some("projectile.animation_trajectory.distance_selection"), (-64, 64), false, (2, 2));
        let animation = List::vertical(vec![trajectory_block, mode_block, keyed(distance_block, distance)]);
        let animation = collapsed(form, "animation_trajectory", Block::List(animation));
        let (time_per_tile, time_block) = value_section(form, Some("projectile.time_per_tile"), (1, 100_000), false, (1, 0));
        let axes = ["distance_x", "distance_y", "distance_z"];
        let measures = Checks::new(axes.iter().enumerate().map(|(i, axis)| (i as i32, projectile(axis))).collect());
        let measures = form.add(Control::Checks(measures));
        let increase = NumberInput::new(0, 0, 100_000, NUMBER_WIDTH, 0, false);
        let (speed, speed_row) = named_number(form, increase, "wiredfurni.params.projectile.increase_speed");
        let time_options = List::vertical(vec![
            time_block,
            section(projectile("distance_options"), Block::Control(measures)),
            section(projectile("increase_speed.title"), speed_row),
        ]);
        let scale_time = check(form, "override_animation_time", Some(Block::List(time_options)));
        let time = collapsed(form, "animation_time", Block::Control(scale_time));
        let (rotation, rotation_block) = Self::rotation(form);
        let subvariables = subvariable_creator(form, SUBVARIABLE_PREFIX, &SUBVARIABLES);
        Self::explain_subvariables(form, subvariables);
        let subvariables_block = collapsed(form, "projectile.variables", Block::Control(subvariables));
        form.blocks.extend([usage, direction_block, animation, time, rotation_block, subvariables_block, Block::Splitter]);
        Self {
            direction,
            trajectory,
            strength,
            distance_mode,
            distance,
            scale_time,
            time_per_tile,
            measures,
            speed,
            rotation,
            subvariables,
        }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let variable = |i: usize| def.def.variable_ids.get(i).map_or("", String::as_str);
        let init = |variable_id, target, option, literal| Init { variable_id, target, option, literal, primary: None, same_holder: false };
        set_checked(form, self.direction.enabled, ON, def.flag(0));
        set_dropdown(form, self.direction.system, def.int(1));
        set_checked(form, self.scale_time, ON, def.flag(2));
        init_value(def, form, self.time_per_tile, &GLOBAL_AND_CONTEXT, init(variable(0), def.int(5), def.int(3), def.int(4)));
        for axis in 0..3 {
            set_checked(form, self.measures, axis, def.flag(6 + axis as usize));
        }
        set_number(form, self.speed, def.int(9));
        set_slider(form, self.rotation, def.int(10));
        set_subvariable_mask(form, self.subvariables, def.int(11));
        set_checked(form, self.direction.turn_shooter, ON, def.flag(12));
        set_checked(form, self.direction.bunny_hop, ON, def.flag(13));
        set_radio(form, self.distance_mode, def.int(14));
        init_value(def, form, self.distance, &GLOBAL_AND_CONTEXT, init(variable(1), def.int(17), def.int(15), def.int(16)));
        let strength = def.int(18);
        set_radio(form, self.trajectory, if strength == 0 { STRAIGHT } else { CURVED });
        set_number(form, self.strength, strength);
        self.refresh(form);
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, _id: usize) -> bool {
        base == SourceBase::Users && !(checked(form, self.direction.turn_shooter, ON) && checked(form, self.direction.enabled, ON))
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let flag = |id: ControlId, option: i32| i32::from(checked(form, id, option));
        let (time_option, time, time_target, _) = value_of(form, self.time_per_tile);
        let (distance_option, distance, distance_target, _) = value_of(form, self.distance);
        let strength = if radio_value(form, self.trajectory) == CURVED { number_value(form, self.strength) } else { 0 };
        vec![
            flag(self.direction.enabled, ON),
            dropdown_value(form, self.direction.system),
            flag(self.scale_time, ON),
            time_option,
            time,
            time_target,
            flag(self.measures, 0),
            flag(self.measures, 1),
            flag(self.measures, 2),
            number_value(form, self.speed),
            slider_value(form, self.rotation),
            subvariable_mask(form, self.subvariables),
            flag(self.direction.turn_shooter, ON),
            flag(self.direction.bunny_hop, ON),
            radio_value(form, self.distance_mode),
            distance_option,
            distance,
            distance_target,
            strength,
        ]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.time_per_tile), value_id(form, self.distance)]
    }

    fn changed(&mut self, form: &mut Form, _control: ControlId) -> Request {
        self.refresh(form);
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.time_per_tile, history);
        finalize_value(form, self.distance, history);
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{Specifics, WiredKind, WiredVariable};

    use super::super::super::super::sources::{FURNI, GLOBAL, USERS};
    use super::super::super::tests::def;
    use super::super::super::{EditContext, Element, find};
    use super::super::Custom;
    use super::*;

    fn open(ints: &[i32], ids: &[&str]) -> (Element, Form) {
        let mut form = Form::default();
        let mut element = find(WiredKind::Addon, 21).unwrap().build(&mut form);
        let mut definition = def(21, ints.to_vec(), "", Specifics::Addon);
        definition.variable_ids = ids.iter().map(|id| id.to_string()).collect();
        let variable =
            |id: &str, target| WiredVariable { id: id.into(), name: format!("v{id}"), target, has_value: true, ..WiredVariable::default() };
        let variables = [variable("10", USERS), variable("13", GLOBAL)];
        element.edit_start(&definition, EditContext { variables: Some(&variables), ..EditContext::default() }, &mut form);
        (element, form)
    }

    fn projectile_of(element: &Element) -> Projectile {
        let Element::Custom(custom) = element else { panic!() };
        let Custom::Projectile(projectile) = custom.as_ref() else { panic!() };
        projectile.clone()
    }

    #[test]
    fn projectiles_read_back_every_setting() {
        let full = [1, 3, 1, 1, 90, GLOBAL, 1, 0, 1, 25, 6, 0b1100_0011, 1, 1, 2, 1, -8, USERS, -40];
        let plain = [0, 1, 0, 0, 500, FURNI, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 3, FURNI, 0];
        for (ints, ids) in [(full, ["13", "10"]), (plain, ["n", "n"])] {
            let (element, form) = open(&ints, &ids);
            assert_eq!(element.int_params(&form), ints);
            assert_eq!(element.variable_ids(&form), ids);
        }
    }

    #[test]
    fn unused_options_are_disabled() {
        let (mut element, mut form) = open(&[0, 2, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0], &["n", "n"]);
        let p = projectile_of(&element);
        assert!(form.is_disabled(&Block::Control(p.rotation)) && form.is_disabled(&Block::Control(p.distance)));
        assert!(matches!(form.control(p.direction.image), Some(Control::Picture(asset)) if *asset == DIRECTIONAL_SYSTEMS[2]));
        set_checked(&mut form, p.direction.enabled, ON, true);
        set_radio(&mut form, p.distance_mode, 1);
        element.changed(&mut form, Some(p.distance_mode));
        assert!(!form.is_disabled(&Block::Control(p.rotation)) && !form.is_disabled(&Block::Control(p.distance)));
    }

    #[test]
    fn a_straight_trajectory_drops_its_strength() {
        let (_, mut form) = open(&[0; 18], &["n", "n"]);
        let (element, _) = open(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 40], &["n", "n"]);
        let p = projectile_of(&element);
        set_number(&mut form, p.strength, 40);
        assert_eq!(element.int_params(&form)[18], 0);
        set_radio(&mut form, p.trajectory, CURVED);
        assert_eq!(element.int_params(&form)[18], 40);
    }
}
