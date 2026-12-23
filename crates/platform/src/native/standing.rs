use crate::exchange::Standing;

impl Standing {
    #[cfg(windows)]
    pub fn take(self) {
        super::windows::stand(self);
    }

    #[cfg(not(windows))]
    pub fn take(self) {}
}
