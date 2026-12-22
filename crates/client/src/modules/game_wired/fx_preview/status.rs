use proto::messages::{FxExtra, VariableFxConfig};

use super::super::level_up::LinearLevels;
use super::super::variable_fx::ids::{Category, ColorType, RendererType, Width};
use super::super::variable_fx::model::StatusData;

const LEVELS: LinearLevels = LinearLevels { step: 100, max_level: 25 };
const TEAM_COLORS: [&str; 4] = ["#df291e", "#36b24a", "#3b7de3", "#ffd83d"];
const WHITE: &str = "#ffffff";
const ATTEMPTS: usize = 50;
const NOTICEABLE_CHANGE: f64 = 0.2;
const DEFAULT_RANGE: (i64, i64) = (0, 100);
const SAME_LEVEL_CHANCE: f64 = 0.25;
const NEXT_LEVEL_CHANCE: f64 = 0.65;
const MEDIUM_HEARTS: i64 = 9;
const LARGE_HEARTS: i64 = 15;

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewStatus {
    value: i64,
    ratio: f64,
    delegated_color: &'static str,
    randomized: bool,
    range: Option<(i64, i64)>,
}

impl Default for PreviewStatus {
    fn default() -> Self {
        Self { value: 50, ratio: 0.5, delegated_color: WHITE, randomized: false, range: None }
    }
}

fn is_team_color(config: &VariableFxConfig) -> bool {
    config.color_id == ColorType::DynamicTeamColor.id()
}

impl PreviewStatus {
    pub fn randomize(&mut self, config: &VariableFxConfig, random: &mut impl FnMut() -> f64) {
        if is_team_color(config) {
            let index = (random() * TEAM_COLORS.len() as f64) as usize;
            self.delegated_color = TEAM_COLORS[index.min(TEAM_COLORS.len() - 1)];
        }
        self.update_hearts(config);
        if config.category_id == Category::LevellingProgress.id() {
            self.randomize_level(config, random);
        } else {
            self.randomize_value(config, random);
        }
        self.randomized = true;
    }

    fn randomize_value(&mut self, config: &VariableFxConfig, random: &mut impl FnMut() -> f64) {
        let (mut min, mut max) = self.range.unwrap_or((config.default_min_value, config.default_max_value));
        if max <= min {
            (min, max) = DEFAULT_RANGE;
        }
        let previous = self.value;
        let mut ratio = self.ratio;
        for _ in 0..ATTEMPTS {
            if previous != self.value && (ratio - self.ratio).abs() >= NOTICEABLE_CHANGE {
                break;
            }
            self.value = min + (random() * (max - min) as f64).round() as i64;
            ratio = (self.value - min) as f64 / (max - min) as f64;
        }
        self.ratio = ratio;
    }

    fn set_level_range(&mut self, from: i32, to: i32) {
        self.range = Some((LEVELS.xp_for_level(from), LEVELS.xp_for_level(to)));
    }

    fn randomize_level(&mut self, config: &VariableFxConfig, random: &mut impl FnMut() -> f64) {
        let kind = random();
        if kind < SAME_LEVEL_CHANCE {
            self.randomize_value(config, random);
            return;
        }
        let level = LEVELS.current_level(self.value);
        let step = i64::from(LEVELS.step);
        if kind < NEXT_LEVEL_CHANCE {
            let direction = random();
            if level < LEVELS.max_level && (level <= 1 || direction < 0.5) {
                self.value += step;
                self.set_level_range(level + 1, LEVELS.max_level.min(level + 2));
            } else {
                self.value -= step;
                self.set_level_range(level - 1, level);
            }
            self.randomize_value(config, random);
            return;
        }
        let max = f64::from(LEVELS.max_level);
        let mut jump = || (-max + random() * (2.0 * max)) as i32;
        let mut change = jump();
        for _ in 0..ATTEMPTS {
            if (1..=LEVELS.max_level).contains(&(level + change)) {
                break;
            }
            change = jump();
        }
        self.value += (i64::from(change) * step).clamp(0, step * i64::from(LEVELS.max_level + 1));
        let reached = level + change;
        if reached == LEVELS.max_level {
            self.range = Some((self.value, self.value));
            self.ratio = 1.0;
            return;
        }
        self.set_level_range(reached, reached + 1);
        self.randomize_value(config, random);
    }

    fn update_hearts(&mut self, config: &VariableFxConfig) {
        if config.category_id != Category::HealthPoints.id() {
            return;
        }
        self.range = (config.renderer_id == RendererType::StackedHealthPoints.id()).then(|| {
            let hearts = if config.width_id == Width::Medium.id() { MEDIUM_HEARTS } else { LARGE_HEARTS };
            (0, hearts.min(config.default_max_value - config.default_min_value).max(1))
        });
    }

    pub fn data(&mut self, config: &VariableFxConfig) -> StatusData {
        self.update_hearts(config);
        if self.delegated_color == WHITE && is_team_color(config) {
            self.delegated_color = TEAM_COLORS[0];
        }
        let style = Category::from_id(config.category_id).map(|c| c.style_or_first(config.style_id));
        let mut extra: FxExtra = style.map_or(&[][..], |s| s.status_extra).iter().map(|&(k, v)| (k.into(), v.into())).collect();
        for (key, value) in [
            ("current_level", LEVELS.current_level(self.value).to_string()),
            ("is_maxed", LEVELS.is_maxed(self.value).to_string()),
            ("max_level", LEVELS.max_level.to_string()),
            ("delegated_color", self.delegated_color.to_string()),
        ] {
            match extra.iter_mut().find(|(k, _)| k == key) {
                Some(slot) if self.randomized => slot.1 = value,
                Some(_) => {}
                None => extra.push((key.into(), value)),
            }
        }
        StatusData {
            value: self.value as f64,
            override_range: self.range.map(|(min, max)| (min as f64, max as f64)),
            extra,
            is_initialize: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::fx_extra;

    use super::*;

    fn config(category: Category, style_id: i32) -> VariableFxConfig {
        let style = category.style_or_first(style_id);
        VariableFxConfig {
            category_id: category.id(),
            style_id: style.id,
            color_id: style.color.id(),
            width_id: style.width.id(),
            renderer_id: style.renderer.id(),
            default_min_value: 0,
            default_max_value: 100,
            ..VariableFxConfig::default()
        }
    }

    fn sequence(values: &[f64]) -> impl FnMut() -> f64 + '_ {
        let mut values = values.iter().copied().cycle();
        move || values.next().unwrap()
    }

    #[test]
    fn the_first_status_shows_half_of_the_range() {
        let data = PreviewStatus::default().data(&config(Category::ProgressBar, 0));
        assert_eq!((data.value, data.override_range), (50.0, None));
        assert_eq!(fx_extra(&data.extra, "current_level"), Some("1"));
        assert_eq!(fx_extra(&data.extra, "delegated_color"), Some(WHITE));
    }

    #[test]
    fn random_values_move_at_least_a_fifth_of_the_range() {
        let mut status = PreviewStatus::default();
        status.randomize(&config(Category::ProgressBar, 0), &mut sequence(&[0.5, 0.6, 0.9]));
        assert_eq!(status.value, 90);
        status.randomize(&config(Category::ProgressBar, 0), &mut sequence(&[0.95, 0.1]));
        assert_eq!(status.value, 10);
    }

    #[test]
    fn stacked_hearts_bound_the_preview_by_their_width() {
        let mut stacked = config(Category::HealthPoints, 1);
        assert_eq!(PreviewStatus::default().data(&stacked).override_range, Some((0.0, 9.0)));
        stacked.width_id = Width::Large.id();
        assert_eq!(PreviewStatus::default().data(&stacked).override_range, Some((0.0, 15.0)));
        stacked.default_max_value = 4;
        assert_eq!(PreviewStatus::default().data(&stacked).override_range, Some((0.0, 4.0)));
        assert_eq!(PreviewStatus::default().data(&config(Category::HealthPoints, 0)).override_range, None);
    }

    #[test]
    fn levelling_moves_to_the_next_level_or_jumps_to_the_last() {
        let levelling = config(Category::LevellingProgress, 0);
        let mut status = PreviewStatus::default();
        status.randomize(&levelling, &mut sequence(&[0.5, 0.1, 0.9]));
        assert_eq!(status.range, Some((100, 200)));
        assert_eq!(fx_extra(&status.data(&levelling).extra, "current_level"), Some("2"));
        let mut status = PreviewStatus::default();
        status.randomize(&levelling, &mut sequence(&[0.98]));
        assert_eq!((status.value, status.range), (2450, Some((2450, 2450))));
        assert_eq!(fx_extra(&status.data(&levelling).extra, "is_maxed"), Some("true"));
    }

    #[test]
    fn team_colours_replace_the_white_default() {
        let mut team = config(Category::ProgressBar, 0);
        team.color_id = ColorType::DynamicTeamColor.id();
        let mut status = PreviewStatus::default();
        assert_eq!(fx_extra(&status.data(&team).extra, "delegated_color"), Some(TEAM_COLORS[0]));
        status.randomize(&team, &mut sequence(&[0.99, 0.0]));
        assert_eq!(fx_extra(&status.data(&team).extra, "delegated_color"), Some(TEAM_COLORS[3]));
    }
}
