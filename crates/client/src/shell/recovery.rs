use platform::clock::{Duration, Instant};

const RECONFIGURE_AFTER: Duration = Duration::from_secs(2);
const RECREATE_AFTER: Duration = Duration::from_secs(6);
pub const REOPEN_AFTER: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Covered,
    Stalled,
    Outdated,
    Lost,
    Device,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remedy {
    Wait,
    Reconfigure,
    Recreate,
    Reopen,
}

#[derive(Debug, Default)]
pub struct SurfaceHealth {
    since: Option<Instant>,
    reconfigured: bool,
    failures: u32,
    reopened: Option<Instant>,
}

impl SurfaceHealth {
    pub fn presented(&mut self) {
        *self = Self { reopened: self.reopened, ..Self::default() };
    }

    pub fn reopen_later(&mut self, now: Instant) {
        self.reopened = Some(now);
    }

    pub fn is_repeated(&self) -> bool {
        self.failures > 1
    }

    pub fn remedy(&mut self, trouble: Trouble, now: Instant) -> Remedy {
        self.failures += 1;
        let lasting = now.saturating_duration_since(*self.since.get_or_insert(now));
        match trouble {
            Trouble::Device if self.reopened.is_some_and(|at| now.saturating_duration_since(at) < REOPEN_AFTER) => Remedy::Wait,
            Trouble::Device => {
                self.reopened = Some(now);
                Remedy::Reopen
            }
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
    fn a_lost_device_is_opened_again_with_a_pause_between_attempts() {
        use Remedy::{Reopen, Wait};
        assert_eq!(remedies(Trouble::Device, &[0, 1, 2, 3, 4, 6]), [Reopen, Wait, Wait, Reopen, Wait, Reopen]);
    }

    #[test]
    fn a_device_that_is_lost_after_every_picture_does_not_open_without_pause() {
        let (mut health, start) = (SurfaceHealth::default(), Instant::now());
        assert_eq!(health.remedy(Trouble::Device, start), Remedy::Reopen);
        health.presented();
        assert_eq!(health.remedy(Trouble::Device, start + Duration::from_secs(1)), Remedy::Wait);
        health.reopen_later(start + Duration::from_secs(2));
        assert_eq!(health.remedy(Trouble::Device, start + Duration::from_secs(4)), Remedy::Wait);
        assert_eq!(health.remedy(Trouble::Device, start + Duration::from_secs(5)), Remedy::Reopen);
    }

    #[test]
    fn a_covered_window_only_waits_and_an_outdated_one_is_configured_at_once() {
        assert_eq!(remedies(Trouble::Covered, &[0, 60]), [Remedy::Wait; 2]);
        assert_eq!(remedies(Trouble::Outdated, &[0, 1]), [Remedy::Reconfigure; 2]);
    }
}
