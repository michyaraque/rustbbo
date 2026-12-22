use super::super::super::input_sources::SourceBase;
use super::super::super::sources;
use super::super::super::form::{Block, Caption, Control, ControlId, DropdownOption, Form, List, Text, keyed, section};
use super::super::super::palette::Palette;
use super::{Def, Logic, Request, dropdown, dropdown_value, furni_or_users, p, set_dropdown};

const SELECTED_USERS: i32 = 0;
const EVERYONE: i32 = 1;
const EVERYONE_INFO: (&str, &str) = (
    "${wiredfurni.params.furni_visualization.audience.everyone_info.title}",
    "${wiredfurni.params.furni_visualization.audience.everyone_info.body}",
);
const OUTLINE: i32 = 0;
const DARKEN: i32 = 2;
const COLOR_TINT: i32 = 3;
const BRIGHTEN: i32 = 4;
const TYPES: [i32; 6] = [OUTLINE, 1, DARKEN, COLOR_TINT, BRIGHTEN, 5];
const STEADY: i32 = 0;
const PULSE: i32 = 1;
const BRIGHTEN_ON: i32 = 76;
const WHITE: i32 = 16_777_215;
const WARNING_TEXT_COLOR: u32 = 11_820_806;
const COLORS: [u32; 21] = [
    16777215, 16772910, 16758528, 16747008, 16734774, 16724016, 16724855, 16733627, 15741144, 12076287, 7883007, 4611327,
    2395391, 2146303, 2156016, 1628592, 2149480, 5300272, 10546464, 16557530, 12291417,
];

fn levels(darken: &str) -> Vec<i32> {
    darken.split(',').map(|l| l.trim().parse::<f64>().map_or(0, |v| v as i32)).collect()
}

fn level_label(level: i32) -> Caption {
    Caption::Params { key: "wiredfurni.params.set_furni_highlight.level".into(), params: vec![("level", level.to_string())] }
}

fn strength_options(kind: i32, value: i32, darken: &[i32]) -> (Vec<DropdownOption>, i32) {
    let off = || p("set_furni_highlight.off");
    let on = || p("set_furni_highlight.on");
    match kind {
        DARKEN => {
            let mut closest = darken.first().copied().unwrap_or(0);
            let mut options = Vec::with_capacity(darken.len());
            for (i, &level) in darken.iter().enumerate() {
                options.push(DropdownOption::new(level, if level == 0 { off() } else { level_label(i as i32) }));
                if (level - value).abs() < (closest - value).abs() {
                    closest = level;
                }
            }
            (options, closest)
        }
        BRIGHTEN => (vec![DropdownOption::new(0, off()), DropdownOption::new(BRIGHTEN_ON, on())], if value > 0 { BRIGHTEN_ON } else { 0 }),
        _ => {
            let step = if kind == COLOR_TINT { 25 } else { 100 };
            let options = (0..=100)
                .step_by(step as usize)
                .map(|s| {
                    let caption = if s == 0 {
                        off()
                    } else if step == 100 {
                        on()
                    } else {
                        level_label(s / step)
                    };
                    DropdownOption::new(s, caption)
                })
                .collect();
            let selected = (f64::from(value.clamp(0, 100)) / f64::from(step)).round() as i32 * step;
            (options, selected)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFurniHighlight {
    audience: ControlId,
    kind: ControlId,
    warning: ControlId,
    strength: ControlId,
    color_section: ControlId,
    full: ControlId,
    tint: ControlId,
    animation: ControlId,
    easing: ControlId,
    darken: Vec<i32>,
    tint_active: bool,
    target_users: bool,
    everyone_info_shown: bool,
}

impl SetFurniHighlight {
    fn has_darken_levels(&self) -> bool {
        self.darken.iter().any(|l| *l > 0)
    }

    fn color(&self, form: &Form) -> u32 {
        form.palette(if self.tint_active { self.tint } else { self.full }).map_or(COLORS[0], |p| p.color)
    }

    fn update_strength(&self, form: &mut Form, kind: i32, value: i32) {
        let (options, selected) = strength_options(kind, value, &self.darken);
        if let Some(d) = form.dropdown_mut(self.strength) {
            d.reinit(options, selected);
        }
    }

    fn update_colors(&mut self, form: &mut Form, kind: i32, color: u32) {
        let tint = kind == COLOR_TINT;
        self.tint_active = tint;
        form.set_visible(self.full, !tint);
        form.set_visible(self.tint, tint);
        if let Some(p) = form.palette_mut(if tint { self.tint } else { self.full }) {
            p.set_color(color);
        }
        form.set_section_disabled(self.color_section, kind == BRIGHTEN || kind == DARKEN);
    }

    fn update_animation(&self, form: &mut Form, kind: i32, current: i32) {
        let mut options = Vec::new();
        if kind != BRIGHTEN {
            options.push(DropdownOption::new(STEADY, p("set_furni_highlight.animation.0")));
        }
        options.push(DropdownOption::new(PULSE, p("set_furni_highlight.animation.1")));
        if let Some(d) = form.dropdown_mut(self.animation) {
            d.reinit(options, if kind == BRIGHTEN { PULSE } else { current });
        }
    }

    fn update_warning(&self, form: &mut Form, kind: i32) {
        form.set_visible(self.warning, !self.target_users && kind == COLOR_TINT);
    }

    fn update_easing(&self, form: &mut Form) {
        form.set_section_disabled(self.easing, dropdown_value(form, self.animation) != STEADY);
    }
}

impl Logic for SetFurniHighlight {
    fn build(form: &mut Form) -> Self {
        let audience = dropdown(
            form,
            vec![(SELECTED_USERS, p("furni_visualization.audience.selected_users")), (EVERYONE, p("furni_visualization.audience.everyone"))],
        );
        let kind = dropdown(form, Vec::new());
        let warning = form.add(Control::Anchor);
        let text = Text { key: Some(warning), ..Text::multiline(p("set_furni_highlight.normal_furni_warning")).colored(WARNING_TEXT_COLOR) };
        let strength = dropdown(form, Vec::new());
        let color_section = form.add(Control::Anchor);
        let full = form.add(Control::Palette(Palette::new(COLORS.to_vec())));
        let tint = form.add(Control::Palette(Palette::new(COLORS[1..].to_vec())));
        let animation = dropdown(form, Vec::new());
        let easing = dropdown(form, (0..=4).map(|i| (i, p(&format!("set_furni_highlight.easing.{i}")))).collect());
        form.set_visible(warning, false);
        form.blocks.extend([
            section(p("furni_visualization.audience"), Block::Control(audience)),
            section(p("set_furni_highlight.type"), Block::List(List::vertical(vec![Block::Control(kind), Block::Text(text)]))),
            section(p("set_furni_highlight.strength"), Block::Control(strength)),
            keyed(
                section(p("set_furni_highlight.color"), Block::List(List::vertical(vec![Block::Control(full), Block::Control(tint)]))),
                color_section,
            ),
            section(p("set_furni_highlight.animation"), Block::Control(animation)),
            section(p("set_furni_highlight.easing"), Block::Control(easing)),
        ]);
        form.set_section_disabled(easing, true);
        Self {
            audience,
            kind,
            warning,
            strength,
            color_section,
            full,
            tint,
            animation,
            easing,
            darken: Vec::new(),
            tint_active: false,
            target_users: false,
            everyone_info_shown: false,
        }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.darken = levels(def.context.darken_levels);
        let types = TYPES
            .iter()
            .filter(|&&t| t != DARKEN || self.has_darken_levels())
            .map(|&t| DropdownOption::new(t, p(&format!("set_furni_highlight.type.{t}"))))
            .collect();
        if let Some(d) = form.dropdown_mut(self.kind) {
            d.reinit(types, OUTLINE);
        }
        self.target_users = def.flag(6);
        let everyone = def.flag(0);
        if everyone {
            self.everyone_info_shown = true;
        }
        set_dropdown(form, self.audience, if everyone { EVERYONE } else { SELECTED_USERS });
        let (mut kind, mut strength, mut color) = (def.int(1), def.int(2), def.int(3) as u32);
        if kind == DARKEN && !self.has_darken_levels() {
            (kind, strength, color) = (OUTLINE, 0, COLORS[0]);
        }
        set_dropdown(form, self.kind, kind);
        self.update_strength(form, kind, if kind == BRIGHTEN { strength * 2 } else { strength });
        self.update_colors(form, kind, color);
        self.update_animation(form, kind, def.int(4).clamp(STEADY, PULSE));
        set_dropdown(form, self.easing, def.int(5));
        self.update_warning(form, kind);
        self.update_easing(form);
    }

    fn merged_type(&self, _form: &Form, id: usize) -> i32 {
        furni_or_users(self.target_users || id == 1)
    }

    fn set_merged_type(&mut self, form: &mut Form, id: usize, target: i32) {
        if id == 0 {
            self.target_users = target == sources::USERS;
            self.update_warning(form, dropdown_value(form, self.kind));
        }
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
        base == SourceBase::Merged && id == 1 && dropdown_value(form, self.audience) == EVERYONE
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let kind = dropdown_value(form, self.kind);
        let strength = dropdown_value(form, self.strength);
        let color = match kind {
            DARKEN => 0,
            BRIGHTEN => WHITE,
            _ => self.color(form) as i32,
        };
        vec![
            i32::from(dropdown_value(form, self.audience) == EVERYONE),
            kind,
            if kind == BRIGHTEN { strength / 2 } else { strength },
            color,
            dropdown_value(form, self.animation),
            dropdown_value(form, self.easing),
            i32::from(self.target_users),
        ]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.kind {
            let kind = dropdown_value(form, self.kind);
            let color = self.color(form);
            self.update_strength(form, kind, dropdown_value(form, self.strength));
            self.update_colors(form, kind, color);
            self.update_warning(form, kind);
            self.update_animation(form, kind, dropdown_value(form, self.animation));
            self.update_easing(form);
        } else if control == self.animation {
            self.update_easing(form);
        } else if control == self.audience && dropdown_value(form, self.audience) == EVERYONE && !self.everyone_info_shown {
            self.everyone_info_shown = true;
            return Request::Alert { title: EVERYONE_INFO.0, body: EVERYONE_INFO.1 };
        }
        Request::None
    }
}
