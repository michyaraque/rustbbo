use assets::gamedata::Variables;

pub const SLOTS: usize = 6;
pub const GRID_SLOTS: usize = 5;
const DEFAULT_LEFT_PANE: i32 = 500;
const DEFAULT_RIGHT_PANE: i32 = 250;
const NEW_IDENTITY_PANE: i32 = 400;
const NEW_IDENTITY_CONF_DATE: &str = "2001-01-01 00:00";
const CONTAINER_WIDGET: &str = "widgetcontainer";
const TEXT_COLOR_DEFAULT: u32 = 0xFF00_0000;
const ETCHING_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
const ETCHING_POSITION_DEFAULT: &str = "bottom";
const LAYOUT: &str = "landing.view.layoutxml";
const DIMMER_HIDDEN: &str = "landing.view.right_pane_dimmer.hidden";
const LAYOUTS: [&str; 3] = ["landing_view_furnimatic", "landing_view_jetset", "landing_view_generic_reception"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    New,
    Old,
}

pub fn parse_int(value: &str) -> Option<i32> {
    let trimmed = value.trim_start();
    let (sign, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (-1, &trimmed[1..]),
        Some(b'+') => (1, &trimmed[1..]),
        _ => (1, trimmed),
    };
    let end = digits.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse::<i64>().ok().map(|v| (v * sign).clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

pub fn property(variables: &Variables, key: &str) -> String {
    variables.get(key).unwrap_or_default()
}

pub fn boolean(variables: &Variables, key: &str) -> bool {
    matches!(property(variables, key).to_ascii_lowercase().as_str(), "1" | "true")
}

pub fn integer(variables: &Variables, key: &str, default: i32) -> i32 {
    parse_int(&property(variables, key)).unwrap_or(default)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonSettings {
    pub text_color: u32,
    pub etching_color: u32,
    pub etching_position: String,
}

impl CommonSettings {
    pub fn load(variables: &Variables) -> Self {
        let color = |key: &str, default: u32| {
            let raw = property(variables, key);
            if raw.is_empty() { default } else { u32::from_str_radix(raw.trim(), 16).unwrap_or(0) }
        };
        let position = property(variables, "landing.view.common.etchingposition");
        Self {
            text_color: color("landing.view.common.textcolor", TEXT_COLOR_DEFAULT),
            etching_color: color("landing.view.common.etchingcolor", ETCHING_COLOR_DEFAULT),
            etching_position: if position.is_empty() { ETCHING_POSITION_DEFAULT.to_string() } else { position },
        }
    }

    pub fn text_color(&self) -> Option<u32> {
        (self.text_color != TEXT_COLOR_DEFAULT).then_some(self.text_color)
    }

    pub fn etching_color(&self) -> Option<u32> {
        (self.etching_color != ETCHING_COLOR_DEFAULT).then_some(self.etching_color)
    }

    pub fn etching_position(&self) -> Option<&str> {
        (self.etching_position != ETCHING_POSITION_DEFAULT).then_some(self.etching_position.as_str())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlotConfig {
    pub widget: String,
    pub conf: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandingConfig {
    pub left_pane: i32,
    pub right_pane: i32,
    pub slots: [SlotConfig; SLOTS],
    pub ignore_bottom_right: bool,
    pub separators: [Option<String>; 2],
    pub common: CommonSettings,
    pub layout: Option<&'static str>,
    pub hides_dimmer: bool,
}

fn chosen_layout(variables: &Variables) -> Option<&'static str> {
    let name = property(variables, LAYOUT);
    LAYOUTS.into_iter().find(|layout| *layout == name)
}

impl LandingConfig {
    pub fn load(variables: &Variables, identity: Identity) -> Self {
        let slot_key = |slot: usize, key: &str| format!("landing.view.dynamic.slot.{slot}.{key}");
        let mut slots: [SlotConfig; SLOTS] = std::array::from_fn(|i| SlotConfig {
            widget: property(variables, &slot_key(i + 1, "widget")),
            conf: property(variables, &slot_key(i + 1, "conf")),
        });
        let (mut left_pane, mut right_pane) = (
            integer(variables, "landing.view.dynamic.leftPaneWidth", DEFAULT_LEFT_PANE),
            integer(variables, "landing.view.dynamic.rightPaneWidth", DEFAULT_RIGHT_PANE),
        );
        if identity == Identity::New && boolean(variables, "landing.view.new_identity_override_enabled") {
            let widgets = property(variables, "landing.view.new_identity_widgets");
            let widgets: Vec<&str> = widgets.split(',').collect();
            for (i, slot) in slots.iter_mut().enumerate() {
                let n = i + 1;
                if n == 1 || n == SLOTS {
                    slot.widget = String::new();
                } else {
                    slot.widget = CONTAINER_WIDGET.into();
                    slot.conf = format!("{NEW_IDENTITY_CONF_DATE},{}", widgets.get(n - 2).copied().unwrap_or_default());
                }
            }
            (left_pane, right_pane) = (NEW_IDENTITY_PANE, NEW_IDENTITY_PANE);
        }
        let separator =
            |slot: usize| boolean(variables, &slot_key(slot, "separator")).then(|| property(variables, &slot_key(slot, "title")));
        Self {
            left_pane,
            right_pane,
            slots,
            ignore_bottom_right: boolean(variables, &slot_key(5, "ignore")),
            separators: [separator(4), separator(5)],
            common: CommonSettings::load(variables),
            layout: chosen_layout(variables),
            hides_dimmer: boolean(variables, DIMMER_HIDDEN),
        }
    }

    pub fn is_wide_slot(slot: usize) -> bool {
        slot != 3 && slot != 5
    }

    pub fn pane_width(&self, slot: usize) -> i32 {
        if Self::is_wide_slot(slot) { self.left_pane } else { self.right_pane }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables(text: &str) -> Variables {
        Variables::parse(text)
    }

    #[test]
    fn integers_follow_parse_int() {
        assert_eq!(parse_int("420px"), Some(420));
        assert_eq!(parse_int(" -7"), Some(-7));
        assert_eq!(parse_int("abc"), None);
    }

    #[test]
    fn slots_panes_and_common_settings_come_from_the_variables() {
        let v = variables(
            "landing.view.dynamic.slot.2.widget=widgetcontainer\nlanding.view.dynamic.slot.2.conf=2001-01-01 00:00,a\nlanding.view.dynamic.slot.4.separator=true\nlanding.view.dynamic.slot.4.title=t.key\nlanding.view.common.textcolor=ffffff\nlanding.view.common.etchingcolor=000000\nlanding.view.common.etchingposition=top\n",
        );
        let config = LandingConfig::load(&v, Identity::New);
        assert_eq!((config.left_pane, config.right_pane), (500, 250));
        assert_eq!(config.slots[1].widget, "widgetcontainer");
        assert_eq!(config.slots[1].conf, "2001-01-01 00:00,a");
        assert_eq!(config.separators, [Some("t.key".to_string()), None]);
        assert_eq!(config.common.text_color(), Some(0xffffff));
        assert_eq!(config.common.etching_color(), Some(0));
        assert_eq!(config.common.etching_position(), Some("top"));
    }

    #[test]
    fn new_identity_override_fills_the_middle_slots_with_containers() {
        let v = variables(
            "landing.view.new_identity_override_enabled=true\nlanding.view.new_identity_widgets=a,b\nlanding.view.dynamic.slot.1.widget=x\n",
        );
        assert_eq!(LandingConfig::load(&v, Identity::Old).slots[0].widget, "x");
        let config = LandingConfig::load(&v, Identity::New);
        assert_eq!(config.slots[0].widget, "");
        assert_eq!(config.slots[1].conf, "2001-01-01 00:00,a");
        assert_eq!(config.slots[2].conf, "2001-01-01 00:00,b");
        assert_eq!(config.slots[3].conf, "2001-01-01 00:00,");
        assert_eq!((config.left_pane, config.right_pane), (400, 400));
    }

    #[test]
    fn only_known_layouts_replace_the_default_one() {
        let layout = |name: &str| LandingConfig::load(&variables(&format!("landing.view.layoutxml={name}\n")), Identity::Old).layout;
        assert_eq!(layout("landing_view_generic_reception"), Some("landing_view_generic_reception"));
        assert_eq!(layout("landing_view_default_dynamic_layout"), None);
        assert_eq!(layout("talent_track"), None);
    }
}
