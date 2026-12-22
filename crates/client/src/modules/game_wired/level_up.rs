use super::variable_fx::color::parse_number;

const PRECISION_SHIFT: f64 = 1e-9;

fn to_int32(value: f64) -> i32 {
    if value.is_finite() { value.trunc().rem_euclid(4_294_967_296.0) as u32 as i32 } else { 0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinearLevels {
    pub step: i32,
    pub max_level: i32,
}

impl LinearLevels {
    pub fn xp_for_level(self, level: i32) -> i64 {
        if level <= 1 { 0 } else { i64::from(self.step) * i64::from(level - 1) }
    }

    pub fn current_level(self, xp: i64) -> i32 {
        let bounded = xp.clamp(0, i64::from(self.max_level) * i64::from(self.step));
        self.max_level.min(1 + (bounded / i64::from(self.step)) as i32)
    }

    pub fn is_maxed(self, xp: i64) -> bool {
        self.current_level(xp) >= self.max_level
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LevelSystem {
    Linear(LinearLevels),
    Exponential { first_level_xp: i32, increase_percent: i32, max_level: i32 },
    Interpolated(Vec<(f64, f64)>),
}

impl LevelSystem {
    pub fn parse(text: &str) -> Option<Self> {
        let mut points: Vec<(f64, f64)> = Vec::new();
        let (mut last_level, mut last_xp) = (1.0, 0.0);
        for line in text.split('\n') {
            let mut parts = line.split('=');
            let (Some(level), Some(xp)) = (parts.next(), parts.next()) else { continue };
            let (Some(level), Some(xp)) = (parse_number(Some(level)), parse_number(Some(xp))) else { continue };
            if level <= last_level || xp <= last_xp {
                return None;
            }
            points.push((level, xp));
            (last_level, last_xp) = (level, xp);
        }
        Some(Self::Interpolated(points))
    }

    pub fn max_level(&self) -> i32 {
        match self {
            Self::Linear(linear) => linear.max_level,
            Self::Exponential { max_level, .. } => *max_level,
            Self::Interpolated(points) => points.last().map_or(1, |&(level, _)| to_int32(level)),
        }
    }

    pub fn xp_for_level(&self, level: i32) -> f64 {
        match self {
            Self::Linear(linear) => linear.xp_for_level(level) as f64,
            Self::Exponential { first_level_xp, increase_percent, max_level } => {
                if level < 1 {
                    return 0.0;
                }
                let strength = f64::from(*increase_percent) / 100.0;
                let growth = (1.0 + strength).powi(level.min(*max_level) - 1) - 1.0 + PRECISION_SHIFT;
                f64::from(to_int32(f64::from(*first_level_xp) * (growth / strength)))
            }
            Self::Interpolated(points) => {
                let level = f64::from(level);
                if level <= 1.0 {
                    return 0.0;
                }
                let (mut from_level, mut from_xp) = (1.0, 0.0);
                for &(to_level, to_xp) in points {
                    if to_level == level {
                        return to_xp;
                    }
                    if to_level > level {
                        let per_level = (to_xp - from_xp) / (to_level - from_level);
                        return from_xp + f64::from(to_int32(per_level * (level - from_level)));
                    }
                    (from_level, from_xp) = (to_level, to_xp);
                }
                from_xp
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_levels_start_at_one_and_stop_at_the_maximum() {
        let levels = LinearLevels { step: 100, max_level: 25 };
        assert_eq!((levels.xp_for_level(1), levels.xp_for_level(3)), (0, 200));
        assert_eq!((levels.current_level(-50), levels.current_level(50), levels.current_level(250)), (1, 1, 3));
        assert_eq!(levels.current_level(90_000), 25);
        assert!(levels.is_maxed(2400) && !levels.is_maxed(2399));
    }

    #[test]
    fn exponential_levels_grow_by_the_factor() {
        let system = LevelSystem::Exponential { first_level_xp: 100, increase_percent: 20, max_level: 50 };
        let xps: Vec<f64> = [1, 2, 3, 5].iter().map(|&l| system.xp_for_level(l)).collect();
        assert_eq!(xps, vec![0.0, 100.0, 220.0, 536.0]);
        assert_eq!(system.xp_for_level(60), system.xp_for_level(50));
    }

    #[test]
    fn manual_levels_interpolate_between_their_points() {
        let system = LevelSystem::parse("5=100\n10=500").unwrap();
        assert_eq!(system.max_level(), 10);
        let xps: Vec<f64> = [1, 2, 5, 6, 10].iter().map(|&l| system.xp_for_level(l)).collect();
        assert_eq!(xps, vec![0.0, 25.0, 100.0, 180.0, 500.0]);
        assert_eq!(LevelSystem::parse("").unwrap().max_level(), 1);
        assert_eq!(LevelSystem::parse("5=100\n4=200"), None);
        assert_eq!(LevelSystem::parse("5=\n"), None);
        assert_eq!(LevelSystem::parse("nothing\n3=30=9").unwrap().max_level(), 3);
    }
}
