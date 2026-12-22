use platform::clock::{Duration, Instant};

const RECONFIGURE_AFTER: Duration = Duration::from_secs(2);
const RECREATE_AFTER: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Covered,
    Stalled,
    Outdated,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remedy {
    Wait,
    Reconfigure,
    Recreate,
}

#[derive(Debug, Default)]
pub struct SurfaceHealth {
    since: Option<Instant>,
    reconfigured: bool,
    failures: u32,
}

impl SurfaceHealth {
    pub fn presented(&mut self) {
        *self = Self::default();
    }

    pub fn is_repeated(&self) -> bool {
        self.failures > 1
    }

    pub fn remedy(&mut self, trouble: Trouble, now: Instant) -> Remedy {
        self.failures += 1;
        let lasting = now.saturating_duration_since(*self.since.get_or_insert(now));
        match trouble {
            Trouble::Covered => {
                self.presented();
                Remedy::Wait
            }
            Trouble::Outdated if lasting < RECREATE_AFTER => Remedy::Reconfigure,
            Trouble::Stalled if lasting < RECONFIGURE_AFTER || (self.reconfigured && lasting < RECREATE_AFTER) => Remedy::Wait,
            Trouble::Stalled if !self.reconfigured => {
                self.reconfigured = true;
                Remedy::Reconfigure
            }
            Trouble::Lost if self.is_repeated() && lasting < RECONFIGURE_AFTER => Remedy::Wait,
            Trouble::Stalled | Trouble::Outdated | Trouble::Lost => {
                (self.since, self.reconfigured) = (Some(now), false);
                Remedy::Recreate
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remedies(trouble: Trouble, seconds: &[u64]) -> Vec<Remedy> {
        let (mut health, start) = (SurfaceHealth::default(), Instant::now());
        seconds.iter().map(|&s| health.remedy(trouble, start + Duration::from_secs(s))).collect()
    }

    #[test]
    fn a_visible_window_without_images_gets_a_new_surface_in_the_end() {
        use Remedy::{Reconfigure, Recreate, Wait};
        assert_eq!(remedies(Trouble::Stalled, &[0, 1, 2, 3, 6, 7, 8]), [Wait, Wait, Reconfigure, Wait, Recreate, Wait, Reconfigure]);
    }

    #[test]
    fn a_lost_surface_is_created_again_but_not_every_frame() {
        use Remedy::{Recreate, Wait};
        assert_eq!(remedies(Trouble::Lost, &[0, 0, 1, 2]), [Recreate, Wait, Wait, Recreate]);
    }

    #[test]
    fn a_covered_window_only_waits_and_an_outdated_one_is_configured_at_once() {
        assert_eq!(remedies(Trouble::Covered, &[0, 60]), [Remedy::Wait; 2]);
        assert_eq!(remedies(Trouble::Outdated, &[0, 1]), [Remedy::Reconfigure; 2]);
    }
}
