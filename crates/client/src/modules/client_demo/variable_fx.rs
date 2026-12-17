use proto::messages::{VariableFxConfig, VariableFxStatus, write_variable_fx_configs, write_variable_fx_status};

use super::room::Sink;

struct Fx {
    config_id: i32,
    user: bool,
    category: i32,
    style: i32,
    renderer: i32,
    color: i32,
    width: i32,
    max: i64,
    extra: &'static [(&'static str, &'static str)],
}

const SHOW_ALWAYS: i32 = 0;

const CONFIGS: &[Fx] = &[
    Fx { config_id: 1, user: false, category: 1, style: 0, renderer: 0, color: 1, width: 2, max: 100, extra: &[] },
    Fx { config_id: 2, user: false, category: 1, style: 2, renderer: 3, color: 7, width: 1, max: 100, extra: &[("stack_order", "1")] },
    Fx {
        config_id: 3,
        user: false,
        category: 3,
        style: 0,
        renderer: 2,
        color: -1,
        width: 2,
        max: 6,
        extra: &[("icon", "energy"), ("color", "#ffd83d"), ("metallic", "false")],
    },
    Fx { config_id: 4, user: false, category: 5, style: 1, renderer: 200, color: 4, width: -1, max: 100, extra: &[("design", "shalimar")] },
    Fx {
        config_id: 5,
        user: false,
        category: 4,
        style: 0,
        renderer: 100,
        color: 5,
        width: 3,
        max: 50,
        extra: &[("icon", "misc_skull"), ("icon_alignment", "double")],
    },
    Fx {
        config_id: 6,
        user: false,
        category: 3,
        style: 13,
        renderer: 4,
        color: -1,
        width: 2,
        max: 10,
        extra: &[("icon", "timeleft"), ("color", "#74b9e8")],
    },
    Fx { config_id: 10, user: true, category: 0, style: 0, renderer: 10, color: 1000, width: 2, max: 10, extra: &[("icon", "misc_heart")] },
    Fx { config_id: 11, user: true, category: 2, style: 0, renderer: 20, color: 1001, width: 2, max: 100, extra: &[("sub_renderer", "2")] },
    Fx { config_id: 12, user: true, category: 0, style: 1, renderer: 12, color: 5, width: 2, max: 6, extra: &[] },
    Fx { config_id: 13, user: true, category: 0, style: 3, renderer: 11, color: 9, width: -1, max: 10, extra: &[] },
    Fx {
        config_id: 14,
        user: true,
        category: 5,
        style: 0,
        renderer: 201,
        color: 7,
        width: -1,
        max: 100,
        extra: &[("design", "freeze_style")],
    },
    Fx { config_id: 15, user: true, category: 0, style: 2, renderer: 13, color: -1, width: 1, max: 6, extra: &[] },
    Fx { config_id: 16, user: true, category: 2, style: 1, renderer: 21, color: 102, width: 2, max: 400, extra: &[("sub_renderer", "1")] },
];

struct Holder {
    config_id: i32,
    user: bool,
    entity: i32,
}

const HOLDERS: &[Holder] = &[
    Holder { config_id: 1, user: false, entity: 1004 },
    Holder { config_id: 2, user: false, entity: 1002 },
    Holder { config_id: 3, user: false, entity: 1004 },
    Holder { config_id: 4, user: false, entity: 1005 },
    Holder { config_id: 5, user: false, entity: 1003 },
    Holder { config_id: 6, user: false, entity: 1003 },
    Holder { config_id: 10, user: true, entity: 2 },
    Holder { config_id: 11, user: true, entity: 5 },
    Holder { config_id: 12, user: true, entity: 1 },
    Holder { config_id: 13, user: true, entity: 2 },
    Holder { config_id: 15, user: true, entity: 6 },
    Holder { config_id: 14, user: true, entity: 5 },
    Holder { config_id: 16, user: true, entity: 0 },
];

const LEVEL_CAP: i64 = 25;

#[derive(Clone, Default)]
pub struct DemoVariableFx {
    step: i64,
}

fn config(fx: &Fx) -> VariableFxConfig {
    VariableFxConfig {
        config_id: fx.config_id,
        is_user_fx: fx.user,
        show_mode: SHOW_ALWAYS,
        show_on_change_mask: 0,
        show_on_mouse_hover: false,
        show_duration: 0,
        category_id: fx.category,
        style_id: fx.style,
        color_id: fx.color,
        width_id: fx.width,
        renderer_id: fx.renderer,
        default_min_value: 0,
        default_max_value: fx.max,
        extra: fx.extra.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
    }
}

fn level_extra(level: i64) -> Vec<(String, String)> {
    vec![
        ("current_level".into(), level.to_string()),
        ("max_level".into(), LEVEL_CAP.to_string()),
        ("is_maxed".into(), (level >= LEVEL_CAP).to_string()),
    ]
}

impl DemoVariableFx {
    fn value(&self, config_id: i32, step: i64) -> (i64, Vec<(String, String)>) {
        let wave = |period: i64, top: i64| {
            let t = step.rem_euclid(period * 2);
            (if t < period { t } else { period * 2 - t }) * top / period
        };
        match config_id {
            1 => (20 + wave(6, 80), Vec::new()),
            2 => (wave(5, 100), Vec::new()),
            3 => (1 + wave(5, 5), Vec::new()),
            4 => (wave(8, 120) - 20, Vec::new()),
            5 => (50 - wave(7, 45), Vec::new()),
            6 => (10 - step.rem_euclid(11), Vec::new()),
            10 => (2 + wave(4, 8), Vec::new()),
            11 => ((step * 13).rem_euclid(100), level_extra(3 + step * 13 / 100)),
            12 => (1 + wave(5, 5), Vec::new()),
            13 => (wave(6, 10), Vec::new()),
            14 => (step.rem_euclid(30), Vec::new()),
            15 => (wave(6, 6), Vec::new()),
            16 => ((step * 47).rem_euclid(400), level_extra(7 + step * 47 / 400)),
            _ => (0, Vec::new()),
        }
    }

    fn statuses(&self, initialize: bool) -> Vec<VariableFxStatus> {
        HOLDERS
            .iter()
            .map(|h| {
                let (value, extra) = self.value(h.config_id, self.step);
                VariableFxStatus {
                    status_key: format!("{}|@demo_{}", h.config_id, h.entity),
                    is_initialize: initialize,
                    is_user_entity: h.user,
                    entity_id: h.entity,
                    value,
                    override_range: None,
                    extra,
                }
            })
            .collect()
    }

    pub fn enter(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.step = 0;
        let configs: Vec<VariableFxConfig> = CONFIGS.iter().map(config).collect();
        out.send("VariableFxConfigs", |w| write_variable_fx_configs(w, &configs))?;
        let statuses = self.statuses(true);
        out.send("VariableFxStatus", |w| write_variable_fx_status(w, true, &statuses))
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.step += 1;
        let statuses = self.statuses(false);
        out.send("VariableFxStatus", |w| write_variable_fx_status(w, false, &statuses))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_holder_has_a_config_of_its_kind() {
        for h in HOLDERS {
            let fx = CONFIGS.iter().find(|c| c.config_id == h.config_id).expect("config");
            assert_eq!(fx.user, h.user);
        }
        let demo = DemoVariableFx { step: 9 };
        assert_eq!(demo.value(11, 9).1[0].1, "4");
    }
}
