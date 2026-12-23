use crate::exchange::Vitals;

impl Vitals {
    #[cfg(windows)]
    pub fn now() -> Option<Self> {
        super::windows::vitals()
    }

    #[cfg(not(windows))]
    pub fn now() -> Option<Self> {
        None
    }
}
